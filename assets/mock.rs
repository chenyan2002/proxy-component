// The mocks of a replay (docs/p3-thin-abi.md, "Replay"), included in `mod mock` of the imports
// proxy of a replay whose world has streams or futures, after `copy.rs`. A mock is the host's end
// of a stream or future the guest shares with the host: of one the guest gets, it makes the pair
// and keeps the writable end; of one the guest sends, it keeps the readable end. The exports
// proxy's ends are the imports proxy's too, through `proxy:conversion`, so that the runtime can
// drive them all: the trace's `host-*` lines do, through `abi_proxy::MockEnd`.
//
// As a relay does, a mock uses the raw vtable operations, and binds in Γ the stream or future,
// under the trace's label, with the guest's end in the guest.

#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[waitable-set-poll]"]
    fn set_poll(set: u32, event: *mut [u32; 2]) -> u32;
}

/// A payload a mock moves: it makes the trace's items, and relates the guest's.
pub(crate) trait Item: ValueTyped + Relate + Send + Sized + 'static {}

impl<T: ValueTyped + Relate + Send + 'static> Item for T {}

/// The items of the trace's WAVE list `items`.
fn parse<T: Item>(items: &str) -> Vec<T> {
    let list = __parse(&<Vec<T>>::value_type(), items);
    list.unwrap_list().map(|v| T::elab(&v, None)).collect()
}

/// The WAVE list of the items the guest wrote, as a record's relay writes it.
fn written<T: Item>(items: &[T]) -> String {
    wave::<T>(&values(items, Sender::Guest))
}

/// Synchronous cancel-read or cancel-write from a stream or future vtable.
type Cancel = unsafe extern "C" fn(u32) -> u32;

/// The host's end `handle` of the stream or future `label`, and its operation the trace
/// started last.
struct End {
    /// The label, without `#`.
    label: String,
    /// Whether the guest writes, so that the mock reads.
    guest_writes: bool,
    handle: u32,
    /// A waitable set of `handle` alone, to poll for its operation's completion.
    set: u32,
    /// The status of the operation started last, until `done` takes it: BLOCKED until its
    /// event comes.
    status: Option<u32>,
}

impl End {
    /// Binds the stream or future `label` of `kind` in Γ, with the guest's end in the guest.
    fn new(label: &str, kind: &Kind, guest_writes: bool, handle: u32) -> Self {
        let label = __expect(__gamma::open(kind, Some(label), None));
        __expect(__gamma::attach_end(&label, kind, guest_end(guest_writes)));
        let set = unsafe { set_new() };
        unsafe { join(handle, set) };
        End {
            label,
            guest_writes,
            handle,
            set,
            status: None,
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
    /// Take a ready copy result or a notification that the peer dropped.
    fn poll_event(&self) -> Option<u32> {
        let mut event = [0; 2];
        (unsafe { set_poll(self.set, &mut event) } != 0).then_some(event[1])
    }
    /// Keep a ready result until the trace checks it at HostDone.
    fn poll(&mut self) {
        if self.status == Some(BLOCKED)
            && let Some(status) = self.poll_event()
        {
            self.status = Some(status);
        }
    }
    /// The status of the operation started last, once it completed.
    fn done(&mut self, cancel: bool, cancel_read: Cancel, cancel_write: Cancel) -> Option<u32> {
        self.poll();
        let status = match self.status? {
            BLOCKED if cancel => {
                let cancel = if self.guest_writes {
                    cancel_read
                } else {
                    cancel_write
                };
                // Synchronous cancellation requires an unjoined waitable. Rejoin for retries.
                unsafe {
                    join(self.handle, 0);
                    let status = cancel(self.handle);
                    join(self.handle, self.set);
                    status
                }
            }
            BLOCKED => return None,
            status => status,
        };
        self.status = None;
        if status & 0xf == DROPPED {
            dropped(&self.label, guest_end(self.guest_writes));
        }
        Some(status)
    }
    /// The host dropped its end, whose handle the caller dropped.
    fn dropped(self) {
        dropped(&self.label, host_end(self.guest_writes));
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
