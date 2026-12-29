//! A record's part of the runtime in the imports proxy.
use super::{Host, Instance, Recorder, bindings::proxy::recorder::record as wr, expect};
use crate::abi::copy_result;
use crate::{Error, Record, Runtime, Times, Writer};
use std::cell::{Cell, RefCell};
use trace::{Event, HostDone, HostRead, HostWrite, Line};

/// The trace of the recorder component, each line with its time by `now`, and the recorder's
/// [`Work`] since the line before.
pub(super) struct Trace {
    now: fn() -> u64,
}

impl Writer for Trace {
    fn write(&mut self, mut line: Line) {
        let at = (self.now)();
        // The writing itself counts for the next line.
        let work = WORK.replace(Work {
            since: Some(at),
            spent: 0,
        });
        line.at = Some(at);
        line.overhead = Some(work.spent + work.since.map_or(0, |since| at - since));
        wr::write(&line)
    }
}

/// The time the recorder has worked since the last line, rather than the guest or the host:
/// what the proxies do around the calls they forward, and what the hooks do.
#[derive(Clone, Copy)]
struct Work {
    /// When the work that goes on began.
    since: Option<u64>,
    /// How long the work before it took, in nanoseconds.
    spent: u64,
}

thread_local! {
    static RUNTIME: Instance<Record<Trace>> = const { RefCell::new(None) };
    static WORK: Cell<Work> = const {
        Cell::new(Work {
            since: None,
            spent: 0,
        })
    };
}

/// The recorder's work begins: a call it forwards has reached it, or returned to it. Returns the
/// time. No other task may run until [`end_work`].
pub fn begin_work<H: Host>() -> u64 {
    let now = H::now();
    let work = WORK.get();
    WORK.set(Work {
        since: work.since.or(Some(now)),
        ..work
    });
    now
}

/// The recorder's work ends: it calls the host or the guest next, or returns to it. Returns the
/// time.
pub fn end_work<H: Host>() -> u64 {
    let now = H::now();
    let Work { since, spent } = WORK.get();
    WORK.set(Work {
        since: None,
        spent: spent + since.map_or(0, |since| now - since),
    });
    now
}

/// Runs `f`, which is the recorder's work, on its own or as a part of more.
pub fn working<H: Host, R>(f: impl FnOnce() -> R) -> R {
    if WORK.get().since.is_some() {
        return f();
    }
    begin_work::<H>();
    let r = f();
    end_work::<H>();
    r
}

/// Runs `f` on the instance's runtime.
pub(super) fn with<H: Host, R>(
    f: impl FnOnce(&mut Runtime<Recorder, Record<Trace>>) -> Result<R, Error>,
) -> R {
    working::<H, _>(|| {
        expect::<H, _>(RUNTIME.with_borrow_mut(|rt| {
            f(rt.get_or_insert_with(|| super::new::<H, _>(Record::new(Trace { now: H::now }))))
        }))
    })
}

// The forwarding code of the imports proxy.

/// The guest calls `method` with `args`, which the proxy forwards to the host. Returns
/// the subtask's label, for [`ret`].
pub fn call<H: Host>(method: &str, args: Vec<String>) -> String {
    with::<H, _>(|rt| rt.call(method.to_string(), args))
}

/// The host returned `ret` for `subtask`. It was called at `called_at` and returned at
/// `returned_at`, as [`end_work`] and [`begin_work`] gave them.
pub fn ret<H: Host>(subtask: &str, ret: Option<String>, called_at: u64, returned_at: u64) {
    let times = Times {
        called_at,
        returned_at,
    };
    with::<H, _>(|rt| rt.ret(subtask, ret, Some(times)))
}

/// The guest drops a host resource: the own handle value.
pub fn guest_drop<H: Host>(handle: &str) {
    with::<H, _>(|rt| rt.guest_drop(handle.to_string()))
}

// `export-record`, for the exports proxy.

/// Opens the task of the export call the exports proxy is about to make. Returns its
/// label, for [`export`] and [`export_ret`]. The recorder works until [`export`].
pub fn open_export<H: Host>() -> String {
    begin_work::<H>();
    with::<H, _>(|rt| rt.open_export())
}

/// The exports proxy calls `method` with `args` in `task`.
pub fn export<H: Host>(task: &str, method: &str, args: Vec<String>) {
    with::<H, _>(|rt| rt.export(task, method.to_string(), args));
    end_work::<H>();
}

/// An export returned to the exports proxy. The recorder works until [`export_ret`].
pub fn begin_ret<H: Host>() {
    begin_work::<H>();
}

/// The export of `task` returned `ret` to the exports proxy.
pub fn export_ret<H: Host>(task: &str, ret: Option<String>) {
    with::<H, _>(|rt| rt.export_ret(task, ret));
    end_work::<H>();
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
pub fn host_end_drop<H: Host>(end: String, readable: bool) {
    let event = if readable {
        Event::HostReadableDrop
    } else {
        Event::HostWritableDrop
    };
    host_copy::<H>(end, event)
}

fn host_copy<H: Host>(end: String, event: Event) {
    with::<H, _>(|rt| {
        rt.host_copy(end, event);
        Ok(())
    })
}
