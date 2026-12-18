//! The proxy runtime of the thin P3 ABI layer (see `docs/p3-thin-abi.md`, "The proxy side").
//! A [`Runtime`] records a run as a trace, or replays a trace. Two sources report to it:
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
//! [`Runtime::next_export`]; otherwise the guest's next turn is already ready, and nothing is
//! published. An `ExportRet` is the exports proxy's, which sees a return when it is next
//! scheduled, so it is checked against the task's next line whenever it comes.
//!
//! This first slice handles async calls, waits, polls, yields and callbacks, and the ends of the
//! streams and futures the guest makes and drops. Transfers on streams and futures, spawned
//! threads and cancellation are rejected with [`Error`].
//!
//! Γ and the trace are the [`Context`]'s: the recorder component's in a composition (see
//! [`component`]), which also holds a replay's cursor, or an in-process one in the tests. The
//! runtime keeps only what must run in the imports proxy's instance: a hook's yield runs only that
//! instance's work (spike S1), so the hook that publishes a parked call has to share an instance
//! with the forwarding code that parked it.
//!
//! [`component`] runs a `Runtime` inside the generated imports proxy.
pub mod component;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

use futures_channel::oneshot;
use gamma::{EndKind, Kind, Location, Slot};
use label::{Label, Subtask, Task, Thread};
use trace::{Call as CallLine, Deliver, Event, ExportCall, ExportRet, Line, Ret, Step};

/// What a hook site does, from the rewriter's site list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// An async lift's entry.
    Lift,
    /// An async lift's callback.
    Callback,
    /// An async lowering.
    Lower,
    /// A synchronous lowering of an async function.
    LowerSync,
    Wait,
    Poll,
    /// `thread.yield` and the other built-ins that yield and come back.
    Yield,
    SubtaskDrop,
    /// `stream.new` or `future.new`: the guest makes one, of `Kind::Stream` or `Kind::Future`,
    /// with both ends in its table.
    New(Kind),
    /// The guest drops an end of a stream or future.
    DropEnd(Kind, EndKind),
    /// Any other built-in, by name: not supported yet.
    Other(String),
}

impl Op {
    /// The op of a site, by its `HookSite::op` name.
    pub fn of(name: &str) -> Op {
        match name {
            "lift" => Op::Lift,
            "callback" => Op::Callback,
            "lower" => Op::Lower,
            "lower-sync" => Op::LowerSync,
            "waitable-set.wait" => Op::Wait,
            "waitable-set.poll" => Op::Poll,
            "thread.yield" | "thread.yield-then-resume" | "thread.yield-then-promote" => Op::Yield,
            "subtask.drop" => Op::SubtaskDrop,
            "stream.new" => Op::New(Kind::Stream),
            "future.new" => Op::New(Kind::Future),
            "stream.drop-readable" => Op::DropEnd(Kind::Stream, EndKind::Readable),
            "stream.drop-writable" => Op::DropEnd(Kind::Stream, EndKind::Writable),
            "future.drop-readable" => Op::DropEnd(Kind::Future, EndKind::Readable),
            "future.drop-writable" => Op::DropEnd(Kind::Future, EndKind::Writable),
            other => Op::Other(other.to_string()),
        }
    }
}

/// A hook site: what it does, the guest instance whose code calls it, and the root exports or
/// import it reaches. `functions` is empty for a call between two instances of the guest, which
/// no WIT proxy sees.
#[derive(Clone, Debug)]
pub struct Site {
    pub op: Op,
    pub instance: u32,
    pub functions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

macro_rules! fail {
    ($($arg:tt)*) => { return Err(Error(format!($($arg)*))) };
}

/// Callback codes, in the low 4 bits of a lift's or callback's result.
const EXIT: u64 = 0;
const YIELD: u64 = 1;
const WAIT: u64 = 2;
/// Event codes.
const EVENT_NONE: u32 = 0;
const EVENT_SUBTASK: u32 = 1;
/// Subtask states, in the low 4 bits of an async lowering's result and in a subtask event.
const STARTED: u32 = 1;
const RETURNED: u32 = 2;

/// Where a line runs: its task and thread labels, without `#`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct At {
    task: Option<Task>,
    thread: Option<Thread>,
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
    /// In a record, how long the host took, in nanoseconds.
    time: Option<u64>,
}

/// An answer of the trace: at once, or once the replay reaches it.
pub enum Reply<T> {
    Now(T),
    Later(oneshot::Receiver<T>),
}

impl<T> Reply<T> {
    pub async fn get(self) -> Result<T, Error> {
        match self {
            Reply::Now(value) => Ok(value),
            Reply::Later(rx) => rx
                .await
                .map_err(|_| Error("the replay stopped before the trace answered".into())),
        }
    }
}

/// An export the trace calls next, for the exports proxy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    /// The task's label, without `#`.
    pub task: String,
    pub method: String,
    pub args: Vec<String>,
}

/// What the exports proxy does next in a replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportEvent {
    /// The host calls an export.
    Call(Export),
    /// The host drops a guest resource it holds: the own handle value, e.g. `#counter-2`.
    Drop(String),
}

/// Γ and the trace: the recorder component's in a composition, or an in-process one in the
/// tests.
pub trait Context {
    // Γ's objects (see `gamma::Gamma`).
    fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error>;
    fn attach(&mut self, label: &str, kind: Kind, location: Location) -> Result<(), Error>;
    fn close(&mut self, label: &str, kind: Kind) -> Result<(), Error>;
    fn label_of(&self, kind: Kind, location: Location) -> Option<String>;
    /// Ends the lends to `task`.
    fn end_scope(&mut self, task: &str);
    fn running(&self, slot: Slot) -> Option<(String, Option<String>)>;
    /// Whether a task is live.
    fn has_task(&self) -> bool;
    /// Puts `end` of the stream or future `label` in the guest at `slot`.
    fn attach_end(
        &mut self,
        label: &str,
        kind: Kind,
        end: EndKind,
        slot: Slot,
    ) -> Result<(), Error>;
    /// Takes the end at `slot` out of the guest: its label and which end it is.
    fn detach_end(&mut self, slot: Slot) -> Result<(String, EndKind), Error>;
    /// Drops `end` of `label`, which is out of the guest. Whether it was the last.
    fn drop_end(&mut self, label: &str, end: EndKind) -> Result<bool, Error>;

    // The trace (see `trace::Cursor`).
    /// Record: writes `line`. Replay: checks it against the trace, and consumes the trace's.
    fn push(&mut self, line: Line) -> Result<(), Error>;
    /// Replay: the guest's next line.
    fn next(&self) -> Option<Line>;
    /// Replay: the next line of `task`, e.g. `#task-1`.
    fn next_of(&self, task: &str) -> Option<Line>;
    /// Replay: Rule 2's step at the end of a turn.
    fn step(&self, idle: bool) -> Result<Step, Error>;
    /// Replay: the run ended.
    fn finish(&self) -> Result<(), Error>;
}

/// The labels of Γ's objects, one type per kind, so that the runtime can't pass a label of one
/// kind as another's, nor make one up. Only Γ's answers make them: `open`, `running` and
/// `label_of`. The labels a proxy or the trace gives as strings are looked up among those the
/// runtime holds (each type borrows as its `str`, without `#`). Γ's resource labels stay
/// strings: they are in WAVE values.
mod label {
    use super::{Context, Error, Kind, Location, Slot};
    use std::borrow::Borrow;
    use std::fmt;

    pub trait Label: Sized {
        const KIND: Kind;
        /// Only this module has a [`Made`], to make a label of what Γ gave.
        fn new(label: String, made: Made) -> Self;
        fn as_str(&self) -> &str;
    }

    /// That Γ gave a label.
    pub struct Made(());

    macro_rules! labels {
        ($($(#[$doc:meta])* $name:ident = $kind:expr,)*) => {$(
            $(#[$doc])*
            #[derive(Clone, Debug, PartialEq, Eq, Hash)]
            pub struct $name(String);
            impl Label for $name {
                const KIND: Kind = $kind;
                fn new(label: String, _: Made) -> Self {
                    $name(label)
                }
                fn as_str(&self) -> &str {
                    &self.0
                }
            }
            impl Borrow<str> for $name {
                fn borrow(&self) -> &str {
                    &self.0
                }
            }
            /// The trace's form, e.g. `#task-1`.
            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "#{}", self.0)
                }
            }
        )*};
    }
    labels! {
        /// An export call, or a call by another instance of the guest.
        Task = Kind::Task,
        /// A call the guest makes.
        Subtask = Kind::Subtask,
        /// A thread of a task.
        Thread = Kind::Thread,
    }

    /// Opens an object of `L` running in `task`, under the trace's label in a replay.
    pub fn open<L: Label>(
        ctx: &mut impl Context,
        label: Option<&str>,
        task: Option<&Task>,
    ) -> Result<L, Error> {
        let label = ctx.open(L::KIND, label, task.map(|t| t.as_str()))?;
        Ok(make(label))
    }

    pub fn attach<L: Label>(
        ctx: &mut impl Context,
        label: &L,
        location: Location,
    ) -> Result<(), Error> {
        ctx.attach(label.as_str(), L::KIND, location)
    }

    pub fn close<L: Label>(ctx: &mut impl Context, label: &L) -> Result<(), Error> {
        ctx.close(label.as_str(), L::KIND)
    }

    pub fn label_of<L: Label>(ctx: &impl Context, location: Location) -> Option<L> {
        ctx.label_of(L::KIND, location).map(make)
    }

    /// The task and thread the guest's thread `slot` runs.
    pub fn running(ctx: &impl Context, slot: Slot) -> Option<(Task, Option<Thread>)> {
        let (task, thread) = ctx.running(slot)?;
        Some((Task(task), thread.map(Thread)))
    }

    /// A label Γ gave for `L`.
    fn make<L: Label>(label: String) -> L {
        L::new(label, Made(()))
    }
}

/// What a replay waits on the trace for.
#[derive(Default)]
struct Waiting {
    /// The calls the trace has not answered yet.
    parked: HashMap<Subtask, oneshot::Sender<Option<String>>>,
    /// The exports proxy, waiting for its next export.
    driver: Option<oneshot::Sender<Option<ExportEvent>>>,
}

fn unhash(label: &str) -> &str {
    label.strip_prefix('#').unwrap_or(label)
}

/// Records a run as a trace, or replays one.
pub struct Runtime<C: Context> {
    sites: Vec<Site>,
    ctx: C,
    replay: bool,
    waiting: Waiting,
    /// The tasks a record's exports proxy has opened, until it calls their exports.
    opened: HashSet<Task>,
    /// The tasks of the export calls, until they return to the exports proxy.
    exported: HashSet<Task>,
    /// The tasks the exports proxy has called and their methods, until the guest enters them.
    entering: VecDeque<(Task, String)>,
    /// The thread of the current turn, between a turn start and a turn end.
    current: Option<Slot>,
    /// The open calls.
    calls: HashMap<Subtask, Call>,
    /// The thread entering a synchronous lowering, until its call is opened.
    sync_caller: Option<Slot>,
    /// Parked calls completed by the replay whose forwarding code has not run since.
    waking: usize,
}

impl<C: Context> Runtime<C> {
    /// The context the runtime keeps Γ and the trace in.
    pub fn ctx(&self) -> &C {
        &self.ctx
    }

    pub fn ctx_mut(&mut self) -> &mut C {
        &mut self.ctx
    }

    /// Records (`replay` is false) or replays on `ctx`'s Γ and trace.
    pub fn new(sites: Vec<Site>, replay: bool, ctx: C) -> Self {
        Runtime {
            sites,
            ctx,
            replay,
            waiting: Waiting::default(),
            opened: HashSet::new(),
            exported: HashSet::new(),
            entering: VecDeque::new(),
            current: None,
            calls: HashMap::new(),
            sync_caller: None,
            waking: 0,
        }
    }

    fn replaying(&mut self) -> &mut Waiting {
        assert!(self.replay, "only a replay answers from the trace");
        &mut self.waiting
    }

    /// Ends a replay: the run must have reached the end of the trace.
    pub fn finish(&self) -> Result<(), Error> {
        self.ctx.finish()
    }

    /// Records a line, or checks it against the trace.
    fn push(&mut self, at: &At, event: Event) -> Result<(), Error> {
        let line = Line {
            task: at.task.as_ref().map(Task::to_string),
            thread: at.thread.as_ref().map(Thread::to_string),
            event,
        };
        self.ctx.push(line)
    }

    /// In a replay, the subtask label of the trace's next line, if it is a call: Γ takes the
    /// trace's labels. A call the trace doesn't have next gets a fresh one, and fails its check.
    fn next_subtask(&self) -> Option<String> {
        if !self.replay {
            return None;
        }
        match self.ctx.next().map(|l| l.event) {
            Some(Event::Call(call)) => Some(unhash(&call.subtask).to_string()),
            _ => None,
        }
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

    /// Where the current turn runs, or else the synchronous export that runs now, whose lift
    /// has no hooks. `None` outside of any task. A record's exports proxy calls each export as
    /// it reports it, so that is the one it reported last. A replay's may take the next export
    /// before it runs the one before, so that is the one it took first.
    fn here(&self) -> Result<At, Error> {
        let entering = match self.replay {
            false => self.entering.back(),
            true => self.entering.front(),
        };
        match self.current {
            Some(slot) => self.at(slot),
            None => Ok(At {
                task: entering.map(|(task, _)| task.clone()),
                thread: None,
            }),
        }
    }

    /// Opens a call by the current turn.
    fn open_call(
        &mut self,
        method: Option<String>,
        args: Vec<String>,
        external: bool,
    ) -> Result<Subtask, Error> {
        let at = self.here()?;
        let label = self.next_subtask();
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
            time: None,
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
            time: call.time,
        });
        self.push(&call.at, event)?;
        label::close(&mut self.ctx, subtask)?;
        Ok(())
    }

    /// Whether nothing is left to run but new exports: no task is live or about to enter, and
    /// no call waits for the trace.
    fn idle(&self) -> bool {
        self.entering.is_empty() && !self.ctx.has_task() && self.waiting.parked.is_empty()
    }

    /// Rule 2, at the end of a turn: completes the operation of the trace's next line, if the
    /// host is to complete it, or gives the exports proxy its next export. Nothing in a record.
    ///
    /// When the trace has no more guest lines, or the guest is idle and the next one is no
    /// export, the exports proxy gets `None`: no run reaches the rest, which `finish` reports.
    fn publish(&mut self) -> Result<(), Error> {
        if !self.replay {
            return Ok(());
        }
        match self.ctx.step(self.idle())? {
            Step::End => {
                if let Some(driver) = self.waiting.driver.take() {
                    let _ = driver.send(None);
                }
            }
            Step::Host(line) => {
                if let Some(driver) = self.waiting.driver.take() {
                    let event = self.host_event(line)?;
                    let _ = driver.send(Some(event));
                }
            }
            Step::Resolve(Deliver { source, ret }) => self.resolve(&source, ret),
            Step::None => {}
        }
        Ok(())
    }

    /// Completes the parked call `source` with `ret`, if it is one.
    fn resolve(&mut self, source: &str, ret: Option<String>) {
        let label = unhash(source);
        if let Some(tx) = self.replaying().parked.remove(label) {
            self.calls.get_mut(label).unwrap().result = Some(ret.clone());
            self.waking += 1;
            let _ = tx.send(ret);
        }
    }

    /// The parked calls the replay completed whose forwarding code has not run since, to
    /// return their results. A hook that published one lets them run before it returns
    /// (spike S1), so that the guest's next poll sees the result.
    pub fn waking(&self) -> usize {
        self.waking
    }

    /// The forwarding code of a parked call got its result.
    pub fn woke(&mut self) -> Result<(), Error> {
        if self.waking == 0 {
            fail!("a parked call woke that the replay did not complete");
        }
        self.waking -= 1;
        Ok(())
    }

    /// The export call of `task`, which is open, with `method` and `args`: the guest enters it
    /// next.
    fn enter(&mut self, task: Task, method: String, args: Vec<String>) -> Result<Export, Error> {
        let export = Export {
            task: task.as_str().to_string(),
            method: method.clone(),
            args: args.clone(),
        };
        let at = At {
            task: Some(task.clone()),
            thread: None,
        };
        let call = ExportCall {
            method: method.clone(),
            args,
        };
        self.push(&at, Event::Export(call))?;
        self.exported.insert(task.clone());
        self.entering.push_back((task, method));
        Ok(export)
    }

    // The forwarding code.

    /// Record: opens the task of the export call the exports proxy is about to make, before it
    /// relates the call's arguments, so that the host's lends in them are to the task. Returns
    /// its label, for [`Runtime::export`] and [`Runtime::export_ret`].
    pub fn open_export(&mut self) -> Result<String, Error> {
        let task: Task = label::open(&mut self.ctx, None, None)?;
        let label = task.as_str().to_string();
        self.opened.insert(task);
        Ok(label)
    }

    /// Record: the exports proxy calls `method` with `args` in `task`, which
    /// [`Runtime::open_export`] opened.
    pub fn export(&mut self, task: &str, method: String, args: Vec<String>) -> Result<(), Error> {
        let Some(task) = self.opened.take(task) else {
            fail!("the proxy called {method} in #{task}, which it did not open");
        };
        self.enter(task, method, args).map(drop)
    }

    /// In a replay, what the exports proxy is to do next, once the trace reaches it: call an
    /// export, or drop a guest resource. `None` once the trace has no more guest lines, or no
    /// run could reach them (see [`Runtime::finish`]).
    pub fn next_export(&mut self) -> Result<Reply<Option<ExportEvent>>, Error> {
        assert!(self.replay, "only a replay answers from the trace");
        assert!(self.waiting.driver.is_none(), "one next_export at a time");
        match self.ctx.step(self.idle())? {
            Step::End => Ok(Reply::Now(None)),
            Step::Host(line) => Ok(Reply::Now(Some(self.host_event(line)?))),
            Step::Resolve(_) | Step::None => {
                let (tx, rx) = oneshot::channel();
                self.waiting.driver = Some(tx);
                Ok(Reply::Later(rx))
            }
        }
    }

    /// Takes the trace's next line, an export call or a host drop, for the exports proxy.
    fn host_event(&mut self, line: Line) -> Result<ExportEvent, Error> {
        match line.event {
            Event::Export(ExportCall { method, args }) => {
                let task = label::open(&mut self.ctx, line.task.as_deref().map(unhash), None)?;
                Ok(ExportEvent::Call(self.enter(task, method, args)?))
            }
            Event::HostDrop(handle) => {
                self.push(&At::default(), Event::HostDrop(handle.clone()))?;
                Ok(ExportEvent::Drop(handle))
            }
            _ => unreachable!(),
        }
    }

    /// The export of `task`, an export call that has not returned, returned `ret` to the exports
    /// proxy. The task may still run, until it exits.
    pub fn export_ret(
        &mut self,
        task: &str,
        ret: Option<String>,
        time: Option<u64>,
    ) -> Result<(), Error> {
        let Some(task) = self.exported.take(task) else {
            fail!("#{task} returned to the proxy, but it is no export call");
        };
        let at = At {
            task: Some(task.clone()),
            thread: None,
        };
        self.push(&at, Event::ExportRet(ExportRet { ret, time }))?;
        // The guest has dropped the borrows the host lent it, as `task.return` requires (S8).
        self.ctx.end_scope(task.as_str());
        // A synchronous export has no hooks: it ends here.
        if let Some(i) = self.entering.iter().position(|(t, _)| *t == task) {
            let (task, _) = self.entering.remove(i).unwrap();
            label::close(&mut self.ctx, &task)?;
        }
        self.publish()
    }

    /// In a replay, the export of `task` returned to the exports proxy: the trace's result, for
    /// the exports proxy to check the guest's against.
    pub fn replay_export_ret(&mut self, task: &str) -> Result<Option<String>, Error> {
        assert!(self.replay, "only a replay answers from the trace");
        let ret = match self.ctx.next_of(&format!("#{task}")) {
            Some(Line {
                event: Event::ExportRet(ExportRet { ret, .. }),
                ..
            }) => ret,
            Some(line) => fail!("#{task} returned, but the trace has {}", trace::json(&line)),
            None => fail!("#{task} returned, but the trace has no more of it"),
        };
        self.export_ret(task, ret.clone(), None)?;
        Ok(ret)
    }

    /// The host drops a guest resource it holds, outside of any task: the own handle value.
    pub fn host_drop(&mut self, handle: String) -> Result<(), Error> {
        self.push(&At::default(), Event::HostDrop(handle))
    }

    /// The guest drops a host resource it holds: the own handle value. A replay checks that the
    /// trace's next line is a drop in the same task, and returns the trace's handle value, for
    /// the imports proxy to check the guest's against.
    pub fn guest_drop(&mut self, handle: Option<String>) -> Result<String, Error> {
        let at = self.here()?;
        let handle = match (self.replay, handle) {
            (false, Some(handle)) => handle,
            (false, None) => panic!("a record names the dropped handle"),
            (true, _) => match self.ctx.next() {
                Some(Line {
                    event: Event::GuestDrop(handle),
                    ..
                }) => handle,
                Some(line) => fail!(
                    "the guest dropped a resource, but the trace has {}",
                    trace::json(&line)
                ),
                None => fail!("the guest dropped a resource, but the trace has ended"),
            },
        };
        self.push(&at, Event::GuestDrop(handle.clone()))?;
        Ok(handle)
    }

    /// The imports proxy gets a call of `method`, to forward to the host. Returns the subtask's
    /// label, for [`Runtime::ret`].
    pub fn call(&mut self, method: String, args: Vec<String>) -> Result<String, Error> {
        assert!(!self.replay, "a replay calls no host");
        let subtask = self.open_call(Some(method), args, true)?;
        Ok(subtask.as_str().to_string())
    }

    /// In a replay, the imports proxy gets a call of `method`, which the trace answers: at once
    /// if its `Ret` is next, and once the replay reaches its delivery otherwise.
    ///
    /// Returns the trace's arguments, for the imports proxy to check the guest's against.
    pub fn replay_call(
        &mut self,
        method: String,
    ) -> Result<(Vec<String>, Reply<Option<String>>), Error> {
        assert!(self.replay, "only a replay answers from the trace");
        let args = match self.ctx.next() {
            Some(Line {
                event:
                    Event::Call(CallLine {
                        method: Some(m),
                        args,
                        ..
                    }),
                ..
            }) if m == method => args,
            Some(line) => fail!(
                "the guest called {method}, but the trace has {}",
                trace::json(&line)
            ),
            None => fail!("the guest called {method}, but the trace has ended"),
        };
        let subtask = self.open_call(Some(method), args.clone(), true)?;
        let reply = self.reply(subtask)?;
        Ok((args, reply))
    }

    /// The trace's answer to the call `subtask` it just opened.
    fn reply(&mut self, subtask: Subtask) -> Result<Reply<Option<String>>, Error> {
        let now = match self.ctx.next().map(|l| l.event) {
            Some(Event::Ret(Ret {
                subtask: s, ret, ..
            })) if s == subtask.to_string() => Some(ret),
            _ => None,
        };
        let state = self.calls[&subtask].state;
        if let Some(ret) = now {
            self.calls.get_mut(&subtask).unwrap().result = Some(ret.clone());
            if state == State::InCall {
                self.returned(&subtask)?;
            }
            return Ok(Reply::Now(ret));
        }
        let (tx, rx) = oneshot::channel();
        self.replaying().parked.insert(subtask, tx);
        // The caller blocks, so its turn ends.
        if state == State::Blocked {
            self.publish()?;
        }
        Ok(Reply::Later(rx))
    }

    /// The host returns `ret` for `subtask`. If the guest is still in the call, it gets the
    /// result at its call site; otherwise when it observes the subtask, or its synchronous
    /// lowering returns.
    pub fn ret(
        &mut self,
        subtask: &str,
        ret: Option<String>,
        time: Option<u64>,
    ) -> Result<(), Error> {
        assert!(!self.replay, "a replay calls no host");
        let Some((subtask, call)) = self.calls.iter_mut().find(|(s, _)| s.as_str() == subtask)
        else {
            fail!("#{subtask} returned, but it is not an open call");
        };
        call.result = Some(ret);
        call.time = time;
        if call.state == State::InCall {
            let subtask = subtask.clone();
            self.returned(&subtask)?;
        }
        Ok(())
    }

    // The hooks.

    fn site(&self, site: u32, thread: u32) -> Result<(Site, Slot), Error> {
        let Some(s) = self.sites.get(site as usize) else {
            fail!("no hook site {site}");
        };
        let slot = Slot::new(s.instance, thread);
        Ok((s.clone(), slot))
    }

    pub fn before(&mut self, site: u32, thread: u32, a: u32, b: u32, c: u32) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        match site.op {
            Op::Lift => {
                let task = if site.functions.is_empty() {
                    // Called by another instance of the guest, in the caller's turn.
                    self.open_call(None, vec![], false)?;
                    label::open(&mut self.ctx, None, None)?
                } else {
                    let Some((task, method)) = self.entering.pop_front() else {
                        fail!(
                            "the guest entered {:?}, which no proxy called",
                            site.functions
                        );
                    };
                    if !site.functions.contains(&method) {
                        fail!(
                            "the guest entered {:?}, but the proxy called {method}",
                            site.functions
                        );
                    }
                    task
                };
                label::attach(&mut self.ctx, &task, Location::Thread(slot))?;
                self.current = Some(slot);
            }
            Op::Callback => {
                self.current = Some(slot);
                self.observe(slot, a, b, c)?;
            }
            Op::LowerSync => {
                self.current = Some(slot);
                self.sync_caller = Some(slot);
            }
            Op::Wait => {
                let at = self.at(slot)?;
                self.push(&at, Event::Wait)?;
                self.current = None;
                self.publish()?;
            }
            Op::Yield => {
                let at = self.at(slot)?;
                self.push(&at, Event::Yield)?;
                self.current = None;
                self.publish()?;
            }
            Op::Poll => self.publish()?,
            Op::SubtaskDrop => {}
            // The handle is free once the drop returns, so Γ lets go of it first. A drop of the
            // wrong end traps in the guest right after.
            Op::DropEnd(_, end) => {
                let (label, dropped) = self.ctx.detach_end(Slot::new(slot.instance, a))?;
                if dropped != end {
                    let name = |e| match e {
                        EndKind::Readable => "readable",
                        EndKind::Writable => "writable",
                    };
                    fail!(
                        "the guest dropped #{label}'s {} end as a {} end",
                        name(dropped),
                        name(end)
                    );
                }
                self.ctx.drop_end(&label, end)?;
            }
            Op::Lower => fail!("an async lowering has no before hook"),
            Op::New(_) => fail!("{:?} has no before hook", site.op),
            Op::Other(name) => fail!("{name} is not supported yet"),
        }
        Ok(())
    }

    pub fn after(
        &mut self,
        site: u32,
        thread: u32,
        _a: u32,
        _b: u32,
        _c: u32,
        result: u64,
    ) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        match site.op {
            Op::Lift | Op::Callback => {
                let at = self.at(slot)?;
                match result & 0xf {
                    EXIT => {
                        label::close(&mut self.ctx, at.task.as_ref().unwrap())?;
                    }
                    YIELD => self.push(&at, Event::Yield)?,
                    WAIT => self.push(&at, Event::Wait)?,
                    code => fail!("callback code {code} is not supported yet"),
                }
                self.current = None;
                self.publish()?;
            }
            Op::Lower => {
                self.current = Some(slot);
                self.lowered(&site, slot, result)?;
            }
            Op::LowerSync => {
                self.current = Some(slot);
                self.sync_caller = None;
                let Some(subtask) = self.call_of(slot, State::Blocked) else {
                    fail!("the guest called {:?}, which no proxy saw", site.functions);
                };
                self.returned(&subtask)?;
            }
            Op::Yield => {
                let at = self.at(slot)?;
                self.push(&at, Event::Resume)?;
                self.current = Some(slot);
            }
            // Both ends of a stream or future the guest makes are in its table: the readable
            // end's handle, then the writable end's.
            Op::New(kind) => {
                let label = self.ctx.open(kind.clone(), None, None)?;
                for (end, handle) in [
                    (EndKind::Readable, result as u32),
                    (EndKind::Writable, (result >> 32) as u32),
                ] {
                    let at = Slot::new(slot.instance, handle);
                    self.ctx.attach_end(&label, kind.clone(), end, at)?;
                }
            }
            Op::Wait | Op::Poll | Op::SubtaskDrop | Op::DropEnd(..) => {
                fail!("{:?} has no after hook", site.op)
            }
            Op::Other(name) => fail!("{name} is not supported yet"),
        }
        Ok(())
    }

    /// An async lowering by `caller` returned `result` to the guest: its state and subtask
    /// handle.
    fn lowered(&mut self, site: &Site, caller: Slot, result: u64) -> Result<(), Error> {
        let (state, handle) = ((result & 0xf) as u32, (result >> 4) as u32);
        let external = !site.functions.is_empty();
        let subtask = match self.call_of(caller, State::InCall) {
            Some(subtask) => subtask,
            // The host returned at once, and `ret` gave the guest its result.
            None if external && state == RETURNED => return Ok(()),
            None if external => fail!("the guest called {:?}, which no proxy saw", site.functions),
            // A callee whose lift has no hooks.
            None => self.open_call(None, vec![], false)?,
        };
        match state {
            RETURNED => self.returned(&subtask),
            STARTED => {
                self.calls.get_mut(&subtask).unwrap().state = State::Started;
                let handle = Location::GuestHandle(Slot::new(caller.instance, handle));
                label::attach(&mut self.ctx, &subtask, handle)?;
                Ok(())
            }
            _ => fail!("subtask state {state} is not supported yet"),
        }
    }

    /// After a wait or a poll: the event the guest got.
    pub fn event(
        &mut self,
        site: u32,
        thread: u32,
        _set: u32,
        code: u32,
        payload: (u32, u32),
    ) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        match site.op {
            Op::Wait => {
                self.current = Some(slot);
                if code == EVENT_NONE {
                    fail!("a wait returned no event");
                }
                self.observe(slot, code, payload.0, payload.1)
            }
            Op::Poll => {
                let at = self.at(slot)?;
                let source = match code {
                    EVENT_NONE => None,
                    _ => Some(self.source(slot, code, payload.0)?.to_string()),
                };
                self.push(&at, Event::Poll(source))?;
                if code == EVENT_NONE {
                    return Ok(());
                }
                self.observe(slot, code, payload.0, payload.1)
            }
            _ => fail!("{:?} has no event hook", site.op),
        }
    }

    /// The label of the object an event is about.
    fn source(&self, slot: Slot, code: u32, index: u32) -> Result<Subtask, Error> {
        if code != EVENT_SUBTASK {
            fail!("event code {code} is not supported yet");
        }
        match label::label_of(
            &self.ctx,
            Location::GuestHandle(Slot::new(slot.instance, index)),
        ) {
            Some(label) => Ok(label),
            None => fail!(
                "the guest got an event of handle {index} in instance {}, which is no subtask the trace knows",
                slot.instance
            ),
        }
    }

    /// The guest's thread `slot` got event `code` with payload `p1`, `p2`, by a wait, a poll or
    /// a callback: a callback with no event resumes, and a subtask's return is delivered.
    fn observe(&mut self, slot: Slot, code: u32, p1: u32, p2: u32) -> Result<(), Error> {
        let at = self.at(slot)?;
        if code == EVENT_NONE {
            self.push(&at, Event::Resume)?;
            return Ok(());
        }
        let subtask = self.source(slot, code, p1)?;
        if p2 != RETURNED {
            fail!("subtask state {p2} is not supported yet");
        }
        let call = self.calls.remove(&subtask).unwrap();
        let ret = match (call.external, call.result) {
            (true, Some(ret)) => ret,
            (true, None) => fail!("{subtask} was delivered before the host gave its result"),
            // No proxy sees a call between two instances of the guest.
            (false, _) => None,
        };
        self.push(
            &at,
            Event::Deliver(Deliver {
                source: subtask.to_string(),
                ret,
            }),
        )?;
        label::close(&mut self.ctx, &subtask)?;
        Ok(())
    }
}
