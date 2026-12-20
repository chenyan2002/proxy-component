// The labels of the ends that cross a record's proxy, included as the start of `mod relay` in
// either proxy of a record whose world has streams or futures (see `relay.rs`, which follows it in
// the imports proxy alone).
use super::*;
use __gamma::{EndKind, Kind};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// The labels of the ends that cross now, by this proxy's handle: put by whichever of
    /// `Relate` and `ToProxy` sees an end first, and taken by the other. The forwarding code
    /// relates an argument after converting it, and a result before.
    static ENDS: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());
}

/// Binds the stream or future of `kind` that an end `sender` sends opens: the guest's end of
/// it is the writable one when the guest sends the readable one, and the readable one when it
/// gets it.
pub(crate) fn open(kind: &Kind, sender: Sender) -> String {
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

/// For `ToProxy`: the label `Relate` gave the end at `from`, if it related the end first.
pub(crate) fn take_label(from: u32) -> Option<String> {
    ENDS.with_borrow_mut(|e| e.remove(&from))
}

/// For `ToProxy`: the label of the end at `handle` that it passes on, for `Relate`.
pub(crate) fn put_label(handle: u32, label: String) {
    ENDS.with_borrow_mut(|e| e.insert(handle, label));
}
