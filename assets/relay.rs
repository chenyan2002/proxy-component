// The relays of a record (docs/p3-thin-abi.md, "Recording"), included as `mod relay` in a
// generated proxy whose world has streams or futures. Every stream or future end that crosses
// the proxy gets one: the proxy makes a new pair, passes its readable end on in place of the one
// it got, and a cooperative thread moves the items from the end it got to the new pair's
// writable end. The relay writes the lines of the guest's side: each write it starts to the
// guest's end, each read it starts from it, what completed, and its drop.
//
// Γ binds the stream or future the guest is a party to, the relay's end and the guest's. Until
// the guest can name an end's pair ("Pair identity"), Γ doesn't know the guest's handle: the
// relay retires the guest's end when it sees it dropped.
//
// The relay's work, moving items, writing the host's lines and binding Γ, is needed whatever
// the bindings offer. It lives in a source file that codegen includes, not in a crate, because it
// is generic over each proxy's own generated traits (`ToProxy`, `Relate`) and payload vtables,
// and the exports proxy links no runtime crate.
//
// What wit-bindgen 0.63's missing thread API costs is the rest: the thread and waitable-set
// built-ins declared from `$root` below, the raw vtable operations instead of wit-bindgen's
// `read` and `write`, which need a task to await in, and the split of each relay into steps on
// the heap. All threads of the proxy share one shadow stack, so a relay thread blocks only in
// `start`, with nothing of its own on the shadow stack: each step returns before the thread
// waits (spike S10). Once wit-bindgen has a thread API, relays are to use it, and these go.
use super::*;
use __gamma::{EndKind, Kind};
use std::alloc::Layout;
use std::cell::RefCell;
use std::collections::HashMap;

// Declared by hand until wit-bindgen has a thread API, and its waitable sets are public.
#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[thread-new-indirect-v0]"]
    fn thread_new(start: u32, arg: u32) -> u32;
    #[link_name = "[thread-resume-later]"]
    fn resume_later(thread: u32);
    #[link_name = "[waitable-set-new]"]
    fn set_new() -> u32;
    #[link_name = "[waitable-set-drop]"]
    fn set_drop(set: u32);
    #[link_name = "[waitable-join]"]
    fn join(waitable: u32, set: u32);
    #[link_name = "[waitable-set-wait]"]
    fn set_wait(set: u32, event: *mut [u32; 2]) -> u32;
}

/// A copy that blocked; otherwise the result is `count << 4 | result`.
const BLOCKED: u32 = u32::MAX;
const DROPPED: u32 = 1;
/// How many items a relay reads at once.
const CAPACITY: usize = 64;

/// A line of a relay, for the proxy to write (`__relay_note`).
pub(crate) enum Note {
    /// It starts writing `items`, a WAVE list, to the guest's end.
    Write { end: String, items: String },
    /// It starts reading up to `capacity` items from the guest's end.
    Read { end: String, capacity: u32 },
    /// Its operation on the guest's end completed: the count it wrote, or the items it read.
    Done {
        end: String,
        count: u32,
        items: Option<String>,
        result: u32,
    },
    /// It drops its end.
    Drop { end: String },
}

thread_local! {
    /// The labels of the ends that cross now, by this proxy's handle: put by whichever of
    /// `Relate` and `ToProxy` sees an end first, and taken by the other. The forwarding code
    /// relates an argument after converting it, and a result before.
    static ENDS: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());
}

/// Binds the stream or future of `kind` that an end `sender` sends opens: the guest's end of
/// it is the writable one when the guest sends the readable one, and the readable one when it
/// gets it.
fn open(kind: &Kind, sender: Sender) -> String {
    let label = __expect(__gamma::open(kind, None, None));
    let guest = match sender {
        Sender::Guest => EndKind::Writable,
        Sender::Host => EndKind::Readable,
    };
    __expect(__gamma::attach_end(&label, kind, guest));
    label
}

/// The label of the end at this proxy's handle `handle` that `sender` sends, for `Relate`.
pub(crate) fn relate_end(kind: Kind, handle: u32, sender: Sender) -> Value {
    let label = ENDS
        .with_borrow_mut(|e| e.remove(&handle))
        .unwrap_or_else(|| {
            let label = open(&kind, sender);
            ENDS.with_borrow_mut(|e| e.insert(handle, label.clone()));
            label
        });
    Value::make_handle(label.into())
}

/// For `ToProxy`: the label of the end at `from`, and whether `Relate` gave it already.
fn label_of(kind: &Kind, from: u32, sender: Sender) -> (String, bool) {
    match ENDS.with_borrow_mut(|e| e.remove(&from)) {
        Some(label) => (label, true),
        None => (open(kind, sender), false),
    }
}

/// Memory for `n` values of `layout`, aligned for any canonical ABI type.
struct Buffer(Vec<u64>);

impl Buffer {
    fn new(layout: Layout, n: usize) -> Self {
        assert!(layout.align() <= 8);
        Buffer(vec![0; (layout.size() * n).div_ceil(8).max(1)])
    }
    fn at(&mut self, layout: Layout, i: usize) -> *mut u8 {
        unsafe { (self.0.as_mut_ptr() as *mut u8).add(layout.size() * i) }
    }
}

/// The WAVE list of `items`.
fn list(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

/// The WAVE of each item, relating it as `sender` sends it.
fn waves<T: Relate>(items: &[T], sender: Sender) -> Vec<String> {
    items
        .iter()
        .map(|x| wasm_wave::to_string(&Relate::synth(x, sender)).unwrap())
        .collect()
}

/// What a relay does, one step at a time.
trait Job {
    /// Starts operations until one blocks or the relay is done. `done` is the result of the
    /// operation that blocked before. Returns the end to wait on, or `None` once done.
    fn step(&mut self, done: Option<u32>) -> Option<u32>;
    /// Drops the relay's ends.
    fn finish(&mut self);
}

struct Relay {
    set: u32,
    event: [u32; 2],
    waiting: bool,
    job: Box<dyn Job>,
}

/// Runs `job` in a cooperative thread of its own, which starts once the caller suspends.
fn spawn(job: Box<dyn Job>) {
    let relay = Box::new(Relay {
        set: unsafe { set_new() },
        event: [0; 2],
        waiting: false,
        job,
    });
    let start: extern "C" fn(u32) = start;
    let arg = Box::into_raw(relay) as u32;
    unsafe { resume_later(thread_new(start as usize as u32, arg)) };
}

/// The thread's body: steps until the relay is done, blocking in between.
extern "C" fn start(arg: u32) {
    let relay = arg as *mut Relay;
    while unsafe { step(relay) } {
        unsafe { set_wait((*relay).set, &raw mut (*relay).event) };
    }
    unsafe { finish(relay) };
}

#[inline(never)]
unsafe fn step(relay: *mut Relay) -> bool {
    let r = unsafe { &mut *relay };
    let done = std::mem::take(&mut r.waiting).then_some(r.event[1]);
    match r.job.step(done) {
        Some(end) => {
            unsafe { join(end, r.set) };
            r.waiting = true;
            true
        }
        None => false,
    }
}

#[inline(never)]
unsafe fn finish(relay: *mut Relay) {
    let mut r = unsafe { Box::from_raw(relay) };
    r.job.finish();
    unsafe { set_drop(r.set) };
}

/// The guest's side of a relay: the label of the stream or future the guest is a party to,
/// and whether the guest writes it, so that the relay reads from the guest.
struct Side {
    label: String,
    kind: Kind,
    from_guest: bool,
}

impl Side {
    fn end(&self) -> String {
        format!("#{}", self.label)
    }
    fn note(&self, note: impl FnOnce(String) -> Note) {
        __relay_note(note(self.end()));
    }
    /// The sender of the items the relay moves.
    fn sender(&self) -> Sender {
        if self.from_guest {
            Sender::Guest
        } else {
            Sender::Host
        }
    }
    /// The guest dropped its end: the writable one if it writes.
    fn guest_dropped(&self) {
        let end = if self.from_guest {
            EndKind::Writable
        } else {
            EndKind::Readable
        };
        __expect(__gamma::drop_end(&self.label, end).map(drop));
    }
    /// The relay drops its end of the guest's stream or future.
    fn relay_drops(&self) {
        self.note(|end| Note::Drop { end });
        let end = if self.from_guest {
            EndKind::Readable
        } else {
            EndKind::Writable
        };
        __expect(__gamma::drop_end(&self.label, end).map(drop));
    }
}
