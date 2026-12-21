// The mocks of a replay (docs/p3-thin-abi.md, "Replay"), included as `mod mock` in the imports
// proxy of a replay whose world has streams or futures. A mock is the host's end of a stream or
// future the guest shares with the host: of one the guest gets, it makes the pair and keeps the
// writable end; of one the guest sends, it keeps the readable end. The exports proxy's ends are
// the imports proxy's too, through `proxy:conversion`, so that the runtime can drive them all:
// the trace's `host-*` lines do, through `abi_proxy::MockEnd`.
//
// As a relay does, a mock uses the raw vtable operations, and binds in Γ the stream or future,
// under the trace's label, with the guest's end in the guest.
use super::*;
use __gamma::{EndKind, Kind};
use std::alloc::Layout;

#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[waitable-set-new]"]
    fn set_new() -> u32;
    #[link_name = "[waitable-set-drop]"]
    fn set_drop(set: u32);
    #[link_name = "[waitable-join]"]
    fn join(waitable: u32, set: u32);
    #[link_name = "[waitable-set-poll]"]
    fn set_poll(set: u32, event: *mut [u32; 2]) -> u32;
}

/// A copy that blocked; otherwise the status is `count << 4 | result`.
const BLOCKED: u32 = u32::MAX;
const DROPPED: u32 = 1;

/// A payload a mock moves: it makes the trace's items, and relates the guest's.
pub(crate) trait Item: ValueTyped + Relate + Send + Sized + 'static {}

impl<T: ValueTyped + Relate + Send + 'static> Item for T {}

/// The trace's WAVE list `items`.
fn list<T: Item>(items: &str) -> Vec<T> {
    let list = __parse(&<Vec<T>>::value_type(), items);
    list.unwrap_list().map(|v| T::elab(&v)).collect()
}

/// The WAVE list of the items the guest wrote, as a `list<T>`: one of `u8`s that is mostly text
/// is a byte string, e.g. `b"hi\n"`, as a record's relay writes it.
fn waves<T: Item>(items: &[T]) -> String {
    let items = items.iter().map(|x| Relate::synth(x, Sender::Guest));
    let list = Value::make_list(&<Vec<T>>::value_type(), items).unwrap();
    wasm_wave::to_string(&list).unwrap()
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

/// The host's end `handle` of the stream or future `label`, and its operation the trace
/// started last.
struct End {
    /// The label, without `#`.
    label: String,
    /// Whether the host writes: the guest has the readable end.
    writes: bool,
    handle: u32,
    /// A waitable set of `handle` alone, to poll for its operation's completion.
    set: u32,
    /// The status of the operation started last, until `done` takes it: BLOCKED until its
    /// event comes.
    status: Option<u32>,
}

impl End {
    /// Binds the stream or future `label` of `kind` in Γ, with the guest's end in the guest.
    fn new(label: &str, kind: &Kind, writes: bool, handle: u32) -> Self {
        let label = __expect(__gamma::open(kind, Some(label), None));
        __expect(__gamma::attach_end(&label, kind, Self::guest_end(writes)));
        let set = unsafe { set_new() };
        unsafe { join(handle, set) };
        End {
            label,
            writes,
            handle,
            set,
            status: None,
        }
    }
    fn guest_end(writes: bool) -> EndKind {
        match writes {
            true => EndKind::Readable,
            false => EndKind::Writable,
        }
    }
    /// The trace's name of the end, e.g. `#stream-1`.
    fn name(&self) -> String {
        format!("#{}", self.label)
    }
    /// An operation started with `status`.
    fn started(&mut self, status: u32) {
        if self.status.is_some() {
            __fail(format!(
                "the trace starts an operation on {} before the last one is done",
                self.name()
            ));
        }
        self.status = Some(status);
    }
    /// The status of the operation started last, once it completed.
    fn done(&mut self) -> Option<u32> {
        let status = match self.status? {
            BLOCKED => {
                let mut event = [0; 2];
                if unsafe { set_poll(self.set, &mut event) } == 0 {
                    return None;
                }
                event[1]
            }
            status => status,
        };
        self.status = None;
        if status & 0xf == DROPPED {
            let end = Self::guest_end(self.writes);
            __expect(__gamma::drop_end(&self.label, end).map(drop));
        }
        Some(status)
    }
    /// The host dropped its end, whose handle the caller dropped.
    fn dropped(self) {
        let end = Self::guest_end(!self.writes);
        __expect(__gamma::drop_end(&self.label, end).map(drop));
        unsafe { set_drop(self.set) };
    }
}

/// The runtime drives `m`, the mock of the end `name`.
fn register(name: String, m: impl abi_proxy::MockEnd + 'static) {
    abi_proxy::component::mock::<Io>(name, Box::new(m));
}

/// The label of an end the guest sends, from the trace's value `e`, for `Relate`.
pub(crate) fn label(e: Option<&Value>) -> String {
    match e {
        Some(e) => e.unwrap_handle().into_owned(),
        None => __fail("a replay relates only the ends the trace has".to_string()),
    }
}
