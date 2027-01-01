//! The runtime inside the generated imports proxy (see `docs/p3-thin-abi.md`, "Architecture").
//! The proxy's hook exports (`proxy:abi/hooks`), its exports for the exports proxy
//! (`proxy:recorder/export-record` or `export-replay`) and its forwarding code call the
//! functions here, which run the one [`Runtime`] of the instance: a record's are in `record`, and
//! a replay's in `replay`. What only the proxy's bindings can do, it gives through [`Host`].
//!
//! Γ and the trace are the recorder component's, which the runtime imports
//! (`proxy:recorder/runtime`): one Γ for the runtime and both proxies, and in a replay the
//! trace's cursor. Only the scheduling is here, because only the imports proxy's instance can
//! complete the guest's parked calls within a hook (spike S1).
//!
//! Every function traps with the runtime's message when the run and the trace differ.
use std::cell::RefCell;

use crate::{Context, Error, Mode, Op, Runtime, Site};
use bindings::proxy::util::gamma as wg;
use gamma::{EndKind, Kind, Location, Slot};

mod record;
mod replay;
pub use record::*;
pub use replay::*;

mod bindings {
    wit_bindgen::generate!({
        // Links to assets/, and copies in a generated project (see `RUNTIME_CRATES` in
        // src/project.rs).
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
/// The recorder component's Γ, through its imports.
struct Recorder;

impl Context for Recorder {
    fn take_effects(&mut self) -> Vec<trace::Effect> {
        bindings::proxy::recorder::record::take_effects()
    }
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
    /// A monotonic clock, in nanoseconds: a record's lines have their times by it.
    fn now() -> u64;
    /// Ends the run with `code`: a replayed `wasi:cli/exit`.
    fn exit(code: i32) -> !;
}

/// The one runtime of the instance, in the mode `M`, made at the first use.
type Instance<M> = RefCell<Option<Runtime<Recorder, M>>>;

fn new<H: Host, M: Mode<Recorder>>(mode: M) -> Runtime<Recorder, M> {
    // The proxy has no stderr: report a panic, e.g. of a bug here, as a failure.
    std::panic::set_hook(Box::new(|info| H::fail(&info.to_string())));
    let sites = H::SITES.iter().map(|(op, instance, functions)| Site {
        op: Op::of(op),
        instance: *instance,
        functions: functions.iter().map(|f| f.to_string()).collect(),
    });
    Runtime::new(sites.collect(), Recorder, mode)
}

/// The value of `result`, or a trap with its error.
fn expect<H: Host, R>(result: Result<R, Error>) -> R {
    result.unwrap_or_else(|e| H::fail(&e.to_string()))
}

// The functions of both modes: the hooks, and the end of a host's drop.

pub fn before<H: Host>(site: u32, thread: u32, a: u32, b: u32, c: u32) {
    match H::REPLAY {
        false => record::with::<H, _>(|rt| rt.before(site, thread, a, b, c)),
        true => replay::with_settled::<H, _>(|rt| rt.before(site, thread, a, b, c)),
    }
}

pub fn after<H: Host>(site: u32, thread: u32, a: u32, b: u32, c: u32, result: u64) {
    match H::REPLAY {
        false => record::with::<H, _>(|rt| rt.after(site, thread, a, b, c, result)),
        true => replay::with_settled::<H, _>(|rt| rt.after(site, thread, a, b, c, result)),
    }
}

pub fn event<H: Host>(site: u32, thread: u32, set: u32, code: u32, payload: &[(u32, u32)]) {
    let payload = payload.first().copied().unwrap_or_default();
    match H::REPLAY {
        false => record::with::<H, _>(|rt| rt.event(site, thread, set, code, payload)),
        true => replay::with_settled::<H, _>(|rt| rt.event(site, thread, set, code, payload)),
    }
}

/// The host's drop of a guest resource returned: its destructor has run.
pub fn host_dropped<H: Host>() {
    match H::REPLAY {
        false => record::with::<H, _>(|rt| rt.host_dropped()),
        true => replay::with::<H, _>(|rt| rt.host_dropped()),
    }
}
