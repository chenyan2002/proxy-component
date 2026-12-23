//! A record's part of the runtime in the imports proxy.
use super::{Host, Instance, Recorder, bindings::proxy::recorder::record as wr, expect};
use crate::abi::copy_result;
use crate::{Error, Record, Runtime, Writer};
use std::cell::RefCell;
use trace::{Event, HostDone, HostRead, HostWrite, Line};

/// The trace of the recorder component.
pub(super) struct Trace;

impl Writer for Trace {
    fn write(&mut self, line: Line) {
        wr::write(&line)
    }
}

thread_local! {
    static RUNTIME: Instance<Record<Trace>> = const { RefCell::new(None) };
}

/// Runs `f` on the instance's runtime.
pub(super) fn with<H: Host, R>(
    f: impl FnOnce(&mut Runtime<Recorder, Record<Trace>>) -> Result<R, Error>,
) -> R {
    expect::<H, _>(
        RUNTIME.with_borrow_mut(|rt| {
            f(rt.get_or_insert_with(|| super::new::<H, _>(Record::new(Trace))))
        }),
    )
}

// The forwarding code of the imports proxy.

/// The guest calls `method` with `args`, which the proxy forwards to the host. Returns
/// the subtask's label, for [`ret`].
pub fn call<H: Host>(method: &str, args: Vec<String>) -> String {
    with::<H, _>(|rt| rt.call(method.to_string(), args))
}

/// The host returned `ret` for `subtask`, after `time` nanoseconds.
pub fn ret<H: Host>(subtask: &str, ret: Option<String>, time: u64) {
    with::<H, _>(|rt| rt.ret(subtask, ret, Some(time)))
}

/// The guest drops a host resource: the own handle value.
pub fn guest_drop<H: Host>(handle: &str) {
    with::<H, _>(|rt| rt.guest_drop(handle.to_string()))
}

// `export-record`, for the exports proxy.

/// Opens the task of the export call the exports proxy is about to make. Returns its
/// label, for [`export`] and [`export_ret`].
pub fn open_export<H: Host>() -> String {
    with::<H, _>(|rt| rt.open_export())
}

/// The exports proxy calls `method` with `args` in `task`.
pub fn export<H: Host>(task: &str, method: &str, args: Vec<String>) {
    with::<H, _>(|rt| rt.export(task, method.to_string(), args))
}

/// The export of `task` returned `ret` to the exports proxy, after `time`
/// nanoseconds.
pub fn export_ret<H: Host>(task: &str, ret: Option<String>, time: Option<u64>) {
    with::<H, _>(|rt| rt.export_ret(task, ret, time))
}

/// The exports proxy hands the host the stream or future `label` in an export's
/// result.
pub fn handed<H: Host>(label: &str) {
    with::<H, _>(|rt| {
        rt.handed(label);
        Ok(())
    })
}

/// The host drops a guest resource: the own handle value.
pub fn host_drop<H: Host>(handle: &str) {
    with::<H, _>(|rt| rt.host_drop(handle.to_string()))
}

// The host's side of a stream or future, from the relays (see `docs/p3-thin-abi.md`,
// "Recording"), which play the host's end of every one the guest shares.

/// The host starts writing `items`, a WAVE list, to the guest's end `end`.
pub fn host_write<H: Host>(end: String, items: String) {
    host_copy::<H>(end, Event::HostWrite(HostWrite { items }))
}

/// The host starts reading up to `capacity` items from the guest's end `end`.
pub fn host_read<H: Host>(end: String, capacity: u32) {
    host_copy::<H>(end, Event::HostRead(HostRead { capacity }))
}

/// The host's operation on `end` completed with the copy result `result`.
pub fn host_done<H: Host>(end: String, count: u32, items: Option<String>, result: u32) {
    let result = expect::<H, _>(copy_result(result));
    host_copy::<H>(
        end,
        Event::HostDone(HostDone {
            count,
            items,
            result,
        }),
    )
}

/// The host drops its end `end`.
pub fn host_end_drop<H: Host>(end: String) {
    host_copy::<H>(end, Event::HostDrop(None))
}

fn host_copy<H: Host>(end: String, event: Event) {
    with::<H, _>(|rt| {
        rt.host_copy(end, event);
        Ok(())
    })
}
