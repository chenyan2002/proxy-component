//! A replay's part of the runtime in the imports proxy.
use super::{Host, Instance, Recorder, bindings::proxy::recorder::replay as wp, expect};
use crate::{Error, ExportEvent, MockEnd, Reader, Replay, Reply, Runtime};
use std::cell::RefCell;
use trace::{Line, Side};

/// The trace of the recorder component, and its cursor.
pub(super) struct Trace;

impl Reader for Trace {
    fn check(&mut self, line: Line) -> Result<(), Error> {
        wp::check(&line).map_err(Error)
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
        wp::finish().map_err(Error)
    }
}

thread_local! {
    static RUNTIME: Instance<Replay<Trace>> = const { RefCell::new(None) };
}

/// Runs `f` on the instance's runtime.
pub(super) fn with<H: Host, R>(
    f: impl FnOnce(&mut Runtime<Recorder, Replay<Trace>>) -> Result<R, Error>,
) -> R {
    expect::<H, _>(RUNTIME.with_borrow_mut(|rt| {
        f(rt.get_or_insert_with(|| {
            wp::load();
            super::new::<H, _>(Replay::new(Trace))
        }))
    }))
}

/// The same, for what may end the guest's turn: then lets the parked calls it completed return
/// their results to the guest, so that the guest sees them as soon as this returns (spike S1).
pub(super) fn with_settled<H: Host, R>(
    f: impl FnOnce(&mut Runtime<Recorder, Replay<Trace>>) -> Result<R, Error>,
) -> R {
    let result = with::<H, _>(f);
    for _ in 0..MAX_YIELDS {
        if with::<H, _>(|rt| Ok(rt.waking())) == 0 {
            return result;
        }
        H::yield_now();
    }
    H::fail("a call the replay completed did not return to the guest")
}

/// The most yields for the completed calls to return.
const MAX_YIELDS: usize = 100;

// The forwarding code of the imports proxy.

/// A call of `method` by the guest, which the trace answers.
pub struct ReplayCall<H: Host> {
    method: String,
    /// The trace's arguments, for the proxy to check the guest's against.
    pub args: Vec<String>,
    reply: Reply<Option<String>>,
    host: std::marker::PhantomData<H>,
}

/// The guest calls `method`. The trace has the call next: its arguments are the
/// trace's, and [`ReplayCall::ret`] answers it, at once or once the replay reaches the
/// delivery.
pub fn replay_call<H: Host>(method: &str) -> ReplayCall<H> {
    let (args, reply) = with::<H, _>(|rt| rt.call(method.to_string()));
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
                // `with_settled` returns once `waking` is 0, so the result must reach the guest in this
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

/// The guest drops a host resource. Returns the trace's handle value, for the proxy to
/// check the guest's against.
pub fn replay_guest_drop<H: Host>() -> String {
    with::<H, _>(|rt| rt.guest_drop())
}

/// `mock` is the host's end of the stream or future `end` that crosses now, e.g.
/// `#stream-1`.
pub fn mock<H: Host>(end: String, mock: Box<dyn MockEnd>) {
    with::<H, _>(|rt| rt.mock(end, mock))
}

// `export-replay`, for the exports proxy.

/// What the exports proxy does next, once the replay reaches it.
pub async fn next_export<H: Host>() -> Option<ExportEvent> {
    match with::<H, _>(|rt| rt.next_export()) {
        Reply::Now(export) => export,
        Reply::Later(rx) => match rx.await {
            Ok(export) => export,
            Err(_) => H::fail("the replay stopped before the trace called an export"),
        },
    }
}

/// The export of `task` returned to the exports proxy, which checked its result
/// against the trace's.
pub fn replay_export_ret<H: Host>(task: &str) {
    with_settled::<H, _>(|rt| rt.export_ret(task))
}

/// The run ended. Traps if the trace has a line it never reached.
pub fn finish<H: Host>() {
    with::<H, _>(|rt| rt.finish())
}
