//! The runtime inside the generated imports proxy (see `docs/p3-thin-abi.md`, "Architecture").
//! The proxy's hook exports (`proxy:abi/hooks`), its exports for the exports proxy
//! (`proxy:recorder/export-record` or `export-replay`) and its forwarding code call the
//! functions here, which run the one [`Runtime`] of the
//! instance. What only the proxy's bindings can do, it gives through [`Host`].
//!
//! Γ and the trace are the recorder component's, which the runtime imports
//! (`proxy:recorder/runtime`): one Γ for the runtime and both proxies, and in a replay the
//! trace's cursor. Only the scheduling is here, because only the imports proxy's instance can
//! complete the guest's parked calls within a hook (spike S1).
//!
//! Every function traps with the runtime's message when the run and the trace differ.
use std::cell::RefCell;

use crate::{Context, Error, ExportEvent, Op, Reply, Runtime, Site};
use gamma::{EndKind, Kind, Location, Slot};
use trace::{Event, HostDone, HostRead, HostWrite, Line, Side};

mod bindings {
    wit_bindgen::generate!({
        // Links to assets/, and copies in a generated project (see `RUNTIME_CRATES` in
        // src/instrument.rs).
        path: ["wit/util.wit", "wit/recorder.wit"],
        world: "proxy:recorder/runtime",
        // The trace's lines and Γ's types are the crates'.
        with: {
            "proxy:recorder/types@0.1.0": trace::types,
            "proxy:util/gamma-types": gamma::types,
        },
        generate_all,
    });
}
use bindings::proxy::recorder::{record as wr, replay as wp};
use bindings::proxy::util::gamma as wg;

/// The recorder component's Γ and trace, through its imports: its `record` interface in a
/// record, its `replay` in a replay.
pub struct Recorder {
    replay: bool,
}

impl Context for Recorder {
    fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error> {
        wg::open(&kind, label, task).map_err(Error)
    }
    fn attach(&mut self, label: &str, kind: Kind, location: Location) -> Result<(), Error> {
        wg::attach(label, &kind, location).map_err(Error)
    }
    fn close(&mut self, label: &str, kind: Kind) -> Result<(), Error> {
        wg::close(label, &kind).map_err(Error)
    }
    fn label_of(&self, kind: Kind, location: Location) -> Option<String> {
        wg::label_of(&kind, location)
    }
    fn ends_in_guest(&self, kind: Kind, end: EndKind) -> Vec<String> {
        wg::ends_in_guest(&kind, end)
    }
    fn end_scope(&mut self, task: &str) {
        wg::end_scope(task)
    }
    fn running(&self, s: Slot) -> Option<(String, Option<String>)> {
        wg::running(s)
    }
    fn has_task(&self) -> bool {
        wg::has_task()
    }
    fn push(&mut self, line: Line) -> Result<(), Error> {
        if self.replay {
            wp::check(&line).map_err(Error)
        } else {
            wr::write(&line);
            Ok(())
        }
    }
    fn next(&self) -> Option<Line> {
        wp::next()
    }
    fn next_of(&self, side: &Side) -> Option<Line> {
        wp::next_of(side)
    }
    fn pending(&self) -> Option<Line> {
        wp::pending()
    }
    fn finish(&self) -> Result<(), Error> {
        match self.replay {
            true => wp::finish().map_err(Error),
            false => Ok(()),
        }
    }
}

/// What the generated imports proxy gives the runtime.
pub trait Host {
    /// Whether the proxy replays, rather than records.
    const REPLAY: bool;
    /// The rewritten guest's hook sites, in id order: each site's op, instance and the root
    /// functions it reaches (see `abi_instrument::HookSite`).
    const SITES: &'static [(&'static str, u32, &'static [&'static str])];
    /// Traps with `message`. A panic's message is lost in the proxy, so it reports through an
    /// import.
    fn fail(message: &str) -> !;
    /// `thread.yield`: lets the instance's other tasks run.
    fn yield_now();
    /// A monotonic clock, in nanoseconds, to time calls with.
    fn now() -> u64;
    /// Ends the run with `code`: a replayed `wasi:cli/exit`.
    fn exit(code: i32) -> !;
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime<Recorder>>> = const { RefCell::new(None) };
}

/// The most yields a hook makes for the calls it completed to return.
const MAX_YIELDS: usize = 100;

fn sites<H: Host>() -> Vec<Site> {
    H::SITES
        .iter()
        .map(|(op, instance, functions)| Site {
            op: Op::of(op),
            instance: *instance,
            functions: functions.iter().map(|f| f.to_string()).collect(),
        })
        .collect()
}

/// Runs `f` on the instance's runtime, made at the first use.
fn with<H: Host, R>(f: impl FnOnce(&mut Runtime<Recorder>) -> Result<R, Error>) -> R {
    let result = RUNTIME.with_borrow_mut(|rt| {
        let rt = rt.get_or_insert_with(|| {
            // The proxy has no stderr: report a panic, e.g. of a bug here, as a failure.
            std::panic::set_hook(Box::new(|info| H::fail(&info.to_string())));
            if H::REPLAY {
                wp::load();
            }
            let recorder = Recorder { replay: H::REPLAY };
            Runtime::new(sites::<H>(), H::REPLAY, recorder)
        });
        f(rt)
    });
    result.unwrap_or_else(|e| H::fail(&e.to_string()))
}

/// After a hook: lets the parked calls it completed return their results to the guest, so that
/// the guest sees them as soon as the hook returns (spike S1).
fn settle<H: Host>() {
    for _ in 0..MAX_YIELDS {
        if RUNTIME.with_borrow(|rt| rt.as_ref().map_or(0, |rt| rt.waking())) == 0 {
            return;
        }
        H::yield_now();
    }
    H::fail("a call the replay completed did not return to the guest");
}

// The hooks.

pub fn before<H: Host>(site: u32, thread: u32, a: u32, b: u32, c: u32) {
    with::<H, _>(|rt| rt.before(site, thread, a, b, c));
    settle::<H>();
}

pub fn after<H: Host>(site: u32, thread: u32, a: u32, b: u32, c: u32, result: u64) {
    with::<H, _>(|rt| rt.after(site, thread, a, b, c, result));
    settle::<H>();
}

pub fn event<H: Host>(site: u32, thread: u32, set: u32, code: u32, payload: &[(u32, u32)]) {
    let payload = payload.first().copied().unwrap_or_default();
    with::<H, _>(|rt| rt.event(site, thread, set, code, payload));
    settle::<H>();
}

// The forwarding code of the imports proxy.

/// Record: the guest calls `method` with `args`, which the proxy forwards to the host. Returns
/// the subtask's label, for [`ret`].
pub fn call<H: Host>(method: &str, args: Vec<String>) -> String {
    with::<H, _>(|rt| rt.call(method.to_string(), args))
}

/// Record: the host returned `ret` for `subtask`, after `time` nanoseconds.
pub fn ret<H: Host>(subtask: &str, ret: Option<String>, time: u64) {
    with::<H, _>(|rt| rt.ret(subtask, ret, Some(time)))
}

/// Replay: a call of `method` by the guest, which the trace answers.
pub struct ReplayCall<H: Host> {
    method: String,
    /// The trace's arguments, for the proxy to check the guest's against.
    pub args: Vec<String>,
    reply: Reply<Option<String>>,
    host: std::marker::PhantomData<H>,
}

/// Replay: the guest calls `method`. The trace has the call next: its arguments are the
/// trace's, and [`ReplayCall::ret`] answers it, at once or once the replay reaches the
/// delivery.
pub fn replay_call<H: Host>(method: &str) -> ReplayCall<H> {
    let (args, reply) = with::<H, _>(|rt| rt.replay_call(method.to_string()));
    ReplayCall {
        method: method.to_string(),
        args,
        reply,
        host: std::marker::PhantomData,
    }
}

impl<H: Host> ReplayCall<H> {
    /// `wasi:cli/exit` doesn't return: the run ends with the trace's code.
    fn exit(&self) {
        if self.method.starts_with("wasi:cli/exit") {
            // `exit: func(status: result)`, or `exit-with-code: func(status-code: u8)`.
            let code = match self.args.first() {
                Some(arg) if arg.starts_with("err") => 1,
                Some(arg) => arg.parse::<i32>().unwrap_or(0),
                None => 0,
            };
            H::exit(code)
        }
    }

    /// The trace's result.
    pub async fn ret(self) -> Option<String> {
        self.exit();
        match self.reply {
            Reply::Now(ret) => ret,
            Reply::Later(rx) => {
                let Ok(ret) = rx.await else {
                    H::fail(&format!(
                        "the replay stopped before the trace answered {}",
                        self.method
                    ))
                };
                // `settle` returns once `waking` is 0, so the result must reach the guest in this
                // same resumption: keep no `.await` between `woke` and the return (`task.return`).
                with::<H, _>(|rt| rt.woke());
                ret
            }
        }
    }

    /// The trace's result of a synchronous function, which the trace must have at once.
    pub fn ret_sync(self) -> Option<String> {
        self.exit();
        match self.reply {
            Reply::Now(ret) => ret,
            Reply::Later(_) => H::fail(&format!(
                "the trace doesn't answer {} at once, but it is synchronous",
                self.method
            )),
        }
    }
}

/// Record: the guest drops a host resource: the own handle value.
pub fn guest_drop<H: Host>(handle: &str) {
    with::<H, _>(|rt| rt.guest_drop(Some(handle.to_string())).map(drop))
}

/// Replay: the guest drops a host resource. Returns the trace's handle value, for the proxy to
/// check the guest's against.
pub fn replay_guest_drop<H: Host>() -> String {
    with::<H, _>(|rt| rt.guest_drop(None))
}

// `export-record` and `export-replay`, for the exports proxy.

/// Record: opens the task of the export call the exports proxy is about to make. Returns its
/// label, for [`export`] and [`export_ret`].
pub fn open_export<H: Host>() -> String {
    with::<H, _>(|rt| rt.open_export())
}

/// Record: the exports proxy calls `method` with `args` in `task`.
pub fn export<H: Host>(task: &str, method: &str, args: Vec<String>) {
    with::<H, _>(|rt| rt.export(task, method.to_string(), args))
}

/// Record: the export of `task` returned `ret` to the exports proxy, after `time`
/// nanoseconds.
pub fn export_ret<H: Host>(task: &str, ret: Option<String>, time: Option<u64>) {
    with::<H, _>(|rt| rt.export_ret(task, ret, time));
    settle::<H>();
}

/// Replay: the export of `task` returned to the exports proxy, which checked its result
/// against the trace's.
pub fn replay_export_ret<H: Host>(task: &str) {
    with::<H, _>(|rt| rt.replay_export_ret(task));
    settle::<H>();
}

/// Record: the exports proxy hands the host the stream or future `label` in an export's
/// result.
pub fn handed<H: Host>(label: &str) {
    with::<H, _>(|rt| {
        rt.handed(label);
        Ok(())
    })
}

/// Record: the host drops a guest resource: the own handle value.
pub fn host_drop<H: Host>(handle: &str) {
    with::<H, _>(|rt| rt.host_drop(handle.to_string()))
}

/// The host's drop of a guest resource returned: its destructor has run.
pub fn host_dropped<H: Host>() {
    with::<H, _>(|rt| rt.host_dropped())
}

// The host's side of a stream or future, from the relays (see `docs/p3-thin-abi.md`,
// "Recording"), which play the host's end of every one the guest shares.

/// The host starts writing `items`, a WAVE list, to the guest's end `end`.
pub fn host_write<H: Host>(end: String, items: String) {
    with::<H, _>(|rt| rt.host_copy(end, Event::HostWrite(HostWrite { items })))
}

/// The host starts reading up to `capacity` items from the guest's end `end`.
pub fn host_read<H: Host>(end: String, capacity: u32) {
    with::<H, _>(|rt| rt.host_copy(end, Event::HostRead(HostRead { capacity })))
}

/// The host's operation on `end` completed with the copy result `result`.
pub fn host_done<H: Host>(end: String, count: u32, items: Option<String>, result: u32) {
    with::<H, _>(|rt| {
        let result = crate::copy_result(result)?;
        rt.host_copy(
            end,
            Event::HostDone(HostDone {
                count,
                items,
                result,
            }),
        )
    })
}

/// The host drops its end `end`.
pub fn host_end_drop<H: Host>(end: String) {
    with::<H, _>(|rt| rt.host_copy(end, Event::HostDrop(None)))
}

/// Replay: `mock` is the host's end of the stream or future `end` that crosses now, e.g.
/// `#stream-1`.
pub fn mock<H: Host>(end: String, mock: Box<dyn crate::MockEnd>) {
    with::<H, _>(|rt| rt.mock(end, mock))
}

/// Replay: what the exports proxy does next, once the replay reaches it.
pub async fn next_export<H: Host>() -> Option<ExportEvent> {
    match with::<H, _>(|rt| rt.next_export()) {
        Reply::Now(export) => export,
        Reply::Later(rx) => match rx.await {
            Ok(export) => export,
            Err(_) => H::fail("the replay stopped before the trace called an export"),
        },
    }
}

/// Replay: the run ended. Traps if the trace has a line it never reached.
pub fn finish<H: Host>() {
    with::<H, _>(|rt| rt.finish())
}
