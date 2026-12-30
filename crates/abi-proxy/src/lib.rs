//! The proxy runtime of the thin P3 ABI layer (see `docs/p3-thin-abi.md`, "The proxy side").
//! A [`Runtime`] follows a run of the guest, and either records it as a trace ([`Record`]) or
//! replays a trace on it ([`Replay`]). Two sources report to it:
//!
//! - the **hooks** of the rewritten guest (`proxy:abi/hooks`), by site, with the guest's thread
//!   index and the core values of the built-in;
//! - the **forwarding code** of the WIT proxies: the exports proxy calling an export and getting
//!   its result, the imports proxy getting a call of an import and the host's result.
//!
//! Neither sees the other's numbers. The guest's tasks, subtasks and threads are numbered in
//! the guest's tables, which only the hooks see, so Γ binds their labels to the guest's slots.
//! The forwarding code names a call by the label it gets back, and the two sources meet by
//! order:
//!
//! - A **turn** is guest code between two points where the runtime may switch. Every turn
//!   starts at a hook that names its thread: an entry, a callback, the return of a blocking
//!   built-in. So the forwarding code's `call` is the current turn's.
//! - A **call** is open from the forwarding code's `call` until the caller's lowering returns:
//!   one per calling thread, as a thread is in one call at a time. The lowering's `after` gets
//!   the call of its thread: an async lowering attaches its subtask handle, and a synchronous one
//!   gets its result. A call of another instance of the guest is opened by the callee's entry
//!   instead, which runs in the caller's turn.
//! - An **entry** runs when the exports proxy calls, so it is the task opened first among those
//!   not yet entered.
//!
//! A result the host gives a call that the guest did not wait for at its call site is kept until
//! the guest observes it, by a wait, a poll or a callback. So the trace is in guest observation
//! order, whatever the order the host answered in.
//!
//! **Replay** runs the same bookkeeping, and checks each line it would write against the next
//! line of the trace instead. The trace answers in place of the host: a call gets its result at
//! once if the trace has its `Ret` next, and is parked otherwise. At the end of a turn the runtime
//! looks at the trace's next line (Rule 2). If it is a delivery, it completes that parked call;
//! if it is an `Export`, it gives it to the exports proxy, which waits in
//! `next_export`; otherwise the guest's next turn is already ready, and nothing is
//! published. An `ExportRet` is the exports proxy's, which sees a return when it is next
//! scheduled, so it is checked against the task's next line whenever it comes.
//!
//! The host's side of a stream or future is the trace's `host-*` lines, which a [`MockEnd`] of the
//! host's end does in a replay, as Rule 2 reaches each.
//!
//! Handled are async calls, waits, polls, yields, callbacks, streams, futures, and the cancels of
//! subtasks and copies. The other sites ([`Op::Other`]), e.g. of a guest that spawns threads or
//! suspends one, are rejected with [`Error`].
//!
//! Γ is the [`Context`]'s, and the trace the [`Writer`]'s or [`Reader`]'s: the recorder
//! component's in a composition (see [`component`]), or in-process ones in the tests. The runtime
//! keeps only what must run in the imports proxy's instance: a hook's yield runs only that
//! instance's work (spike S1), so the hook that publishes a parked call has to share an instance
//! with the forwarding code that parked it.
//!
//! The parts:
//! - here, the bookkeeping of the run, which a record and a replay share, and [`Mode`], what
//!   they do differently in it;
//! - `hooks`: what the guest's hooks report, in both;
//! - `record` and `replay`: the state and the forwarding code of each;
//! - `abi`: the canonical ABI's codes, and `label`: Γ's labels of the guest's objects;
//! - [`component`]: a `Runtime` inside the generated imports proxy.
mod abi;
pub mod component;
mod hooks;
mod label;
#[cfg(feature = "in-process")]
mod local;
#[cfg(feature = "in-process")]
pub use local::LocalGamma;
mod record;
mod replay;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

use gamma::{EndKind, Kind, Location, Slot};
use label::{Label, Subtask, Task, Thread};
use trace::{Call as CallLine, Event, ExportCall, ExportRet, Line, Ret, Side};

pub use abi::{Op, Site};
pub use record::{Record, Writer};
pub use replay::{Export, ExportEvent, MockEnd, Reader, Replay, Reply};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

macro_rules! fail {
    ($($arg:tt)*) => { return Err($crate::Error(format!($($arg)*))) };
}
use fail;

/// Γ, for the guest's objects (see `gamma::Gamma`): the recorder component's in a composition,
/// or an in-process one in the tests.
pub trait Context {
    fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error>;
    fn attach(&mut self, label: &str, kind: Kind, location: Location) -> Result<(), Error>;
    fn close(&mut self, label: &str, kind: Kind) -> Result<(), Error>;
    fn label_of(&self, kind: Kind, location: Location) -> Option<String>;
    /// The live streams or futures of `kind` whose `end` is in the guest, in label order.
    fn ends_in_guest(&self, kind: Kind, end: EndKind) -> Vec<String>;
    /// Ends the lends to `task`.
    fn end_scope(&mut self, task: &str);
    fn running(&self, slot: Slot) -> Option<(String, Option<String>)>;
    /// Whether a task is live.
    fn has_task(&self) -> bool;
}

/// What a record and a replay do differently where they follow the run alike: [`Record`]'s or
/// [`Replay`]'s part in the shared bookkeeping.
pub trait Mode<C: Context>: Sized {
    /// Writes `line` to the trace, or checks it against the trace's and consumes that.
    fn push(&mut self, line: Line) -> Result<(), Error>;
    /// The streams (`stream`) or futures whose end the guest writes (`write`), or reads, is in
    /// the guest, e.g. `#stream-1`: a line's `with`.
    fn ends(&self, ctx: &C, stream: bool, write: bool) -> Vec<String>;
    /// The label Γ is to give the call the guest makes now, if not a fresh one.
    fn next_subtask(&self) -> Option<String>;
    /// The guest's thread of `side` called `op`, which may block, or returned to wait for it:
    /// its line is written when it returns.
    fn expect(&self, side: &Side, op: &Op) -> Result<(), Error>;
    /// The task that runs if a synchronous export does, among those the exports proxy has
    /// called and the guest has not entered, in order.
    fn running(entering: &VecDeque<(Task, String)>) -> Option<&Task>;
    /// The call `subtask` of the guest ended without a result.
    fn cancelled(&mut self, subtask: &Subtask);
    /// Publish prerequisites at a turn boundary or immediately before a poll or end drop.
    fn publish_due(rt: &mut Runtime<C, Self>) -> Result<(), Error>;
}

/// Where a line runs: its task and thread labels, without `#`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct At {
    task: Option<Task>,
    thread: Option<Thread>,
}

impl At {
    /// A task's implicit thread.
    fn task(task: Option<Task>) -> At {
        At { task, thread: None }
    }
    /// The side of a guest's line here: its thread, a spawned one's label, or else the task's,
    /// for its implicit thread. `None` outside of any task.
    fn side(&self) -> Option<Side> {
        match (&self.thread, &self.task) {
            (Some(thread), _) => Some(Side::Guest(thread.to_string())),
            (None, Some(task)) => Some(Side::Guest(task.to_string())),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The caller is still in the call, so a result reaches it at the call site.
    InCall,
    /// The async lowering returned STARTED, so a result waits until the guest observes it.
    Started,
    /// The caller blocks in a synchronous lowering, so a result reaches it when that returns.
    Blocked,
}

/// An open call of an import, or of another instance of the guest.
struct Call {
    at: At,
    /// The calling thread, unless the caller has no hooks: a synchronous export.
    caller: Option<Slot>,
    /// Seen by a WIT proxy, so the host gives its result.
    external: bool,
    state: State,
    /// The host's result, once given, until the guest observes it.
    result: Option<Option<String>>,
    /// In a record, when the host was called and when it returned, unless the call is `InCall`,
    /// where the lines of the call and its result tell.
    times: Option<Times>,
}

/// When a call of the host began and ended, in nanoseconds on the clock of the trace.
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub called_at: u64,
    pub returned_at: u64,
}

/// Follows a run of the guest in the mode `M`, a [`Record`] or a [`Replay`].
pub struct Runtime<C: Context, M: Mode<C>> {
    sites: Vec<Site>,
    ctx: C,
    mode: M,
    /// The tasks of the export calls, until they return to the exports proxy.
    exported: HashSet<Task>,
    /// The tasks the exports proxy has called and their methods, until the guest enters them.
    entering: VecDeque<(Task, String)>,
    /// The thread of the current turn, between a turn start and a turn end.
    current: Option<Slot>,
    next_set: u64,
    sets: HashMap<Slot, String>,
    callback_sets: HashMap<Slot, String>,
    /// A delivered subtask can remain joined after Γ retires its call.
    subtask_handles: HashMap<Slot, (Subtask, bool)>,
    /// The task of the host's drop of a guest resource, while its destructor runs.
    dropping: Option<Task>,
    /// The open calls.
    calls: HashMap<Subtask, Call>,
    /// The thread entering a synchronous lowering, until its call is opened.
    sync_caller: Option<Slot>,
    /// The times of the guest's next line, which gives it a call's result.
    times: Option<Times>,
}

impl<C: Context, M: Mode<C>> Runtime<C, M> {
    /// Follows a guest with the hook sites `sites` on `ctx`'s Γ.
    pub fn new(sites: Vec<Site>, ctx: C, mode: M) -> Self {
        Runtime {
            sites,
            ctx,
            mode,
            exported: HashSet::new(),
            entering: VecDeque::new(),
            current: None,
            next_set: 1,
            sets: HashMap::new(),
            callback_sets: HashMap::new(),
            subtask_handles: HashMap::new(),
            dropping: None,
            calls: HashMap::new(),
            sync_caller: None,
            times: None,
        }
    }

    pub fn ctx(&self) -> &C {
        &self.ctx
    }

    /// Access the same context when binding values at the WIT boundary.
    pub fn ctx_mut(&mut self) -> &mut C {
        &mut self.ctx
    }

    pub fn mode_mut(&mut self) -> &mut M {
        &mut self.mode
    }

    /// Puts a guest's line, at `at`, in the trace (see [`Mode::push`]).
    fn push(&mut self, at: &At, event: Event) -> Result<(), Error> {
        self.push_with(at, vec![], event)
    }

    /// The same, of a line that meets the host's ends `with`.
    fn push_with(&mut self, at: &At, with: Vec<String>, event: Event) -> Result<(), Error> {
        self.push_in_set(at, with, event, None)
    }

    fn push_in_set(
        &mut self,
        at: &At,
        with: Vec<String>,
        event: Event,
        set: Option<String>,
    ) -> Result<(), Error> {
        let Some(side) = at.side() else {
            fail!("the guest did {event} in no task");
        };
        let times = self.times.take();
        self.mode.push(Line {
            side,
            with,
            set,
            event,
            at: None,
            overhead: None,
            called_at: times.map(|t| t.called_at),
            returned_at: times.map(|t| t.returned_at),
        })
    }

    /// The task and thread that the guest's thread `slot` runs.
    fn at(&self, slot: Slot) -> Result<At, Error> {
        match label::running(&self.ctx, slot) {
            Some((task, thread)) => Ok(At {
                task: Some(task),
                thread,
            }),
            None => fail!(
                "thread {} of instance {} runs no task the trace knows",
                slot.index,
                slot.instance
            ),
        }
    }

    /// Where the current turn runs, or else the host's drop of a guest resource, whose
    /// destructor runs now, or else the synchronous export that runs now. Neither has hooks.
    /// `None` outside of any task.
    fn here(&self) -> Result<At, Error> {
        if let Some(slot) = self.current {
            return self.at(slot);
        }
        let task = self.dropping.as_ref().or(M::running(&self.entering));
        Ok(At::task(task.cloned()))
    }

    /// Opens a call by the current turn.
    fn open_call(
        &mut self,
        method: Option<String>,
        args: Vec<String>,
        external: bool,
    ) -> Result<Subtask, Error> {
        let at = self.here()?;
        let label = self.mode.next_subtask();
        let subtask: Subtask = label::open(&mut self.ctx, label.as_deref(), at.task.as_ref())?;
        self.push(
            &at,
            Event::Call(CallLine {
                subtask: subtask.to_string(),
                method,
                args,
            }),
        )?;
        let (caller, state) = match self.sync_caller.take() {
            Some(slot) => (Some(slot), State::Blocked),
            None => (self.current, State::InCall),
        };
        let call = Call {
            at,
            caller,
            external,
            state,
            result: None,
            times: None,
        };
        self.calls.insert(subtask.clone(), call);
        Ok(subtask)
    }

    /// The open call of `caller` in `state`.
    fn call_of(&self, caller: Slot, state: State) -> Option<Subtask> {
        self.calls
            .iter()
            .find(|(_, call)| call.caller == Some(caller) && call.state == state)
            .map(|(subtask, _)| subtask.clone())
    }

    /// `subtask`'s result reaches the guest at its call site.
    fn returned(&mut self, subtask: &Subtask) -> Result<(), Error> {
        let call = self.calls.remove(subtask).unwrap();
        if call.external && call.result.is_none() {
            fail!("{subtask} returned to the guest before the host gave a result");
        }
        let event = Event::Ret(Ret {
            subtask: subtask.to_string(),
            ret: call.result.flatten(),
        });
        self.times = call.times;
        self.push(&call.at, event)?;
        label::close(&mut self.ctx, subtask)?;
        Ok(())
    }

    /// The exports proxy calls `method` with `args` in `task`, which is open: the guest enters it
    /// next.
    fn enter(&mut self, task: Task, method: String, args: Vec<String>) -> Result<(), Error> {
        let at = At::task(Some(task.clone()));
        let call = ExportCall {
            method: method.clone(),
            args,
        };
        self.push(&at, Event::Export(call))?;
        self.exported.insert(task.clone());
        self.entering.push_back((task, method));
        Ok(())
    }

    /// The export of `task`, an export call that has not returned, returned `ret` to the exports
    /// proxy. The task may still run, until it exits.
    ///
    /// The line meets the streams and futures `with`, which are in `ret`: the host gets their
    /// ends with it, so its lines on them follow it.
    fn exported(
        &mut self,
        task: &str,
        with: Vec<String>,
        ret: Option<String>,
    ) -> Result<(), Error> {
        let Some(task) = self.exported.take(task) else {
            fail!("#{task} returned to the proxy, but it is no export call");
        };
        self.mode.push(Line {
            with,
            ..Line::host(task.to_string(), Event::ExportRet(ExportRet { ret }))
        })?;
        // The guest has dropped the borrows the host lent it, as `task.return` requires (S8).
        self.ctx.end_scope(task.as_str());
        // A synchronous export has no hooks: it ends here.
        if let Some(i) = self.entering.iter().position(|(t, _)| *t == task) {
            let (task, _) = self.entering.remove(i).unwrap();
            label::close(&mut self.ctx, &task)?;
        }
        Ok(())
    }

    /// The host drops a guest resource it holds, the own handle value. The drop runs the
    /// resource's destructor in a task of its own, of the trace's `label` in a replay, until
    /// [`Runtime::host_dropped`].
    fn drop_in(&mut self, label: Option<&str>, handle: String) -> Result<(), Error> {
        if let Some(task) = &self.dropping {
            fail!("the host dropped {handle} in the drop of {task}");
        }
        let task: Task = label::open(&mut self.ctx, label, None)?;
        let at = At::task(Some(task.clone()));
        self.push(&at, Event::HostDrop(handle))?;
        self.dropping = Some(task);
        Ok(())
    }

    /// The host's drop of a guest resource returned: its destructor ran, and its task ends.
    pub fn host_dropped(&mut self) -> Result<(), Error> {
        let Some(task) = self.dropping.take() else {
            fail!("a drop returned that the host did not start");
        };
        label::close(&mut self.ctx, &task)
    }

    /// The guest drops a host resource it holds, the own handle value.
    fn guest_dropped(&mut self, handle: String) -> Result<(), Error> {
        let at = self.here()?;
        self.push(&at, Event::GuestDrop(handle))
    }
}
