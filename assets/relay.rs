// The relays of a record (docs/p3-thin-abi.md, "Recording"), included in `mod relay` of an imports
// proxy whose world has streams or futures, after `ends.rs` and `copy.rs`. Every stream or future
// end that crosses the proxy gets one: the proxy makes a new pair, passes its readable end on in
// place of the one it got, and a cooperative thread moves the items from the end it got to the
// new pair's writable end. The relay writes the lines of the guest's side: each write it starts
// to the guest's end, each read it starts from it, what completed, and its drop.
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
// The rest is what the thread API that wit-bindgen lacks, still in 0.64, costs: the thread and
// waitable-set built-ins declared from `$root`, the raw vtable operations instead of
// wit-bindgen's `read` and `write`, which need a task to await in, and the split of each relay
// into steps on the heap. All threads of the proxy share one shadow stack, so a relay thread
// blocks only in `start`, with nothing of its own on the shadow stack: each step returns before
// the thread waits (spike S10). Once wit-bindgen has a thread API, relays are to use it, and these go.

// Declared by hand until wit-bindgen has a thread API, and its waitable sets are public.
#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[thread-new-indirect-v0]"]
    fn thread_new(start: u32, arg: u32) -> u32;
    #[link_name = "[thread-resume-later]"]
    fn resume_later(thread: u32);
    #[link_name = "[waitable-set-wait]"]
    fn set_wait(set: u32, event: *mut [u32; 2]) -> u32;
}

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
    Drop { end: String, readable: bool },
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
    from_guest: bool,
}

impl Side {
    fn new(label: &str, sender: Sender) -> Self {
        Side {
            label: label.to_string(),
            from_guest: matches!(sender, Sender::Guest),
        }
    }
    /// Writes the line `note` gives for the end's name, e.g. `#stream-1`.
    fn note(&self, note: impl FnOnce(String) -> Note) {
        __relay_note(note(format!("#{}", self.label)));
    }
    /// The sender of the items the relay moves.
    fn sender(&self) -> Sender {
        if self.from_guest {
            Sender::Guest
        } else {
            Sender::Host
        }
    }
    /// A relay can convert more values than the guest accepts. Keep the
    /// effects of host offers separate per item until the write completes.
    fn values<T: Relate>(&self, items: &[T]) -> Vec<Value> {
        let sender = self.sender();
        if self.from_guest || !T::HAS {
            return values(items, sender);
        }
        let end = format!("#{}", self.label);
        items
            .iter()
            .map(|item| {
                let value = item.synth(sender, None);
                abi_proxy::component::offer_item::<Io>(&end);
                value
            })
            .collect()
    }

    /// The guest dropped its end.
    fn guest_dropped(&self) {
        dropped(&self.label, guest_end(self.from_guest));
    }
    /// The relay drops its end of the guest's stream or future.
    fn relay_drops(&self) {
        self.note(|end| Note::Drop {
            end,
            readable: self.from_guest,
        });
        dropped(&self.label, host_end(self.from_guest));
    }
}
