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
//! The host's side of a stream or future is the trace's `host-*` lines, which a [`MockEnd`] of the
//! host's end does in a replay, as Rule 2 reaches each.
//!
//! This first slice handles async calls, waits, polls, yields, callbacks, streams and futures.
//! Spawned threads and cancellation are rejected with [`Error`].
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
use trace::{
    Call as CallLine, CallbackCode, CancelReturn, CopyResult, CopyReturn, Event, ExportCall,
    ExportRet, GuestCancel, GuestCopy, HostDone, Line, Ready, Ret, Returned, Side, StreamCopy,
    SubtaskCancel, WaitableEvent,
};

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
    /// `subtask.cancel`, async or not.
    SubtaskCancel,
    /// `{stream,future}.{read,write}`, async or not: the guest's own copy on its end.
    Copy {
        write: bool,
        stream: bool,
    },
    /// `{stream,future}.cancel-{read,write}`, async or not.
    Cancel {
        write: bool,
        stream: bool,
    },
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
            "subtask.cancel" => Op::SubtaskCancel,
            "stream.read" | "stream.write" | "future.read" | "future.write" => Op::Copy {
                write: name.ends_with("write"),
                stream: name.starts_with("stream"),
            },
            "stream.cancel-read"
            | "stream.cancel-write"
            | "future.cancel-read"
            | "future.cancel-write" => Op::Cancel {
                write: name.ends_with("write"),
                stream: name.starts_with("stream"),
            },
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
const EVENT_STREAM_READ: u32 = 2;
const EVENT_STREAM_WRITE: u32 = 3;
const EVENT_FUTURE_READ: u32 = 4;
const EVENT_FUTURE_WRITE: u32 = 5;
/// What an async copy or cancel returns when it doesn't complete at once.
const BLOCKED: u64 = 0xffff_ffff;
/// Subtask states, in the low 4 bits of an async lowering's result and in a subtask event.
const STARTED: u32 = 1;
const RETURNED: u32 = 2;
/// The states a cancelled subtask ends in: before its callee started, and before it returned.
const CANCELLED_BEFORE_STARTED: u32 = 3;
const CANCELLED_BEFORE_RETURNED: u32 = 4;

/// Where a line runs: its task and thread labels, without `#`.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// In a replay, the trace's result, for the exports proxy to check the guest's against once
    /// the export returns.
    pub expected_ret: Option<String>,
}

/// What the exports proxy does next in a replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportEvent {
    /// The host calls an export.
    Call(Export),
    /// The host drops a guest resource it holds: the own handle value, e.g. `#counter-2`.
    Drop(String),
}

/// A replay's stand-in for the host's end of a stream or future the guest shares with it: the
/// imports proxy makes one for each end that crosses, and the trace's `host-*` lines drive it.
/// `Send`, as the runtime is a store's data in a host's tests.
pub trait MockEnd: Send {
    /// Starts writing `items`, the trace's WAVE list.
    fn write(&mut self, items: &str);
    /// Starts reading up to `capacity` items.
    fn read(&mut self, capacity: u32);
    /// The operation started last, once it completed: the count it copied, the items it read
    /// as a WAVE list, and the canonical ABI's copy result.
    fn done(&mut self) -> Option<(u32, Option<String>, u32)>;
    /// Drops the end.
    fn drop_end(self: Box<Self>);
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
    /// The live streams or futures of `kind` whose `end` is in the guest, in label order.
    fn ends_in_guest(&self, kind: Kind, end: EndKind) -> Vec<String>;
    /// Ends the lends to `task`.
    fn end_scope(&mut self, task: &str);
    fn running(&self, slot: Slot) -> Option<(String, Option<String>)>;
    /// Whether a task is live.
    fn has_task(&self) -> bool;

    // The trace (see `trace::Cursor`).
    /// Record: writes `line`. Replay: checks it against the trace, and consumes the trace's.
    fn push(&mut self, line: Line) -> Result<(), Error>;
    /// Replay: the guest's next line.
    fn next(&self) -> Option<Line>;
    /// Replay: the next line of `side`: a guest's thread's, or the host's object's.
    fn next_of(&self, side: &Side) -> Option<Line>;
    /// Replay: the host's line the guest's next line follows from that is not done yet (see
    /// `trace::Cursor::pending`).
    fn pending(&self) -> Option<Line>;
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
    /// The task of the host's drop of a guest resource, while its destructor runs.
    dropping: Option<Task>,
    /// The open calls.
    calls: HashMap<Subtask, Call>,
    /// The thread entering a synchronous lowering, until its call is opened.
    sync_caller: Option<Slot>,
    /// Parked calls completed by the replay whose forwarding code has not run since.
    waking: usize,
    /// In a replay, the host's ends of the streams and futures, by their trace name, e.g.
    /// `#stream-1`.
    mocks: HashMap<String, Box<dyn MockEnd>>,
    /// In a record, the streams and futures the exports proxy hands the host in the result it
    /// relates now, until its `ExportRet`, whose `with` they are.
    handed: Vec<String>,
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
            dropping: None,
            calls: HashMap::new(),
            sync_caller: None,
            waking: 0,
            mocks: HashMap::new(),
            handed: Vec::new(),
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
        self.push_with(at, vec![], event)
    }

    /// Records a host's line on `host`, an end or a task, or checks it against the trace.
    fn push_host(&mut self, host: String, event: Event) -> Result<(), Error> {
        self.ctx.push(Line::host(host, event))
    }

    /// Records a guest's line, at `at`, that meets the host's ends `with`, or checks it against
    /// the trace. The line names the thread: a spawned one's label, or else the task's, for its
    /// implicit thread.
    fn push_with(&mut self, at: &At, with: Vec<String>, event: Event) -> Result<(), Error> {
        let Some(side) = guest_side(at) else {
            fail!("the guest did {event} in no task");
        };
        let line = Line { side, with, event };
        self.ctx.push(line)
    }

    /// In a replay, a built-in that may block, whose line is written when it returns: checks
    /// that the next line of the thread at `at` is one, `op`, by `is_op`. Otherwise a trace
    /// that has the thread do something else would never let the built-in return, and the
    /// replay would hang instead of failing. Other threads' lines may come first: they run
    /// while this one blocks.
    fn expect(&self, at: &At, op: &str, is_op: impl Fn(&Event) -> bool) -> Result<(), Error> {
        if !self.replay {
            return Ok(());
        }
        let Some(side) = guest_side(at) else {
            fail!("the guest called {op} in no task");
        };
        match self.ctx.next_of(&side) {
            Some(line) if is_op(&line.event) => Ok(()),
            Some(line) => fail!(
                "the guest called {op}, but the trace has {}",
                trace::json(&line)
            ),
            None => fail!("the guest called {op}, but the trace has no more of its thread"),
        }
    }

    /// The streams (`stream`) or futures whose end the guest writes (`write`), or reads, is in
    /// the guest: those a guest's handle for that end can be, until the guest can name its
    /// pair (see [`end_name`]). Their labels, e.g. `#stream-1`, are a line's `with`.
    ///
    /// Record only. A replay takes `with` from the trace: Γ learns of the guest's drop of an
    /// end at the host's time, which a replay may place elsewhere, so its answer could differ.
    fn ends(&self, stream: bool, write: bool) -> Vec<String> {
        if self.replay {
            return vec![];
        }
        let kind = if stream { Kind::Stream } else { Kind::Future };
        let end = if write {
            EndKind::Writable
        } else {
            EndKind::Readable
        };
        let labels = self.ctx.ends_in_guest(kind, end);
        labels.into_iter().map(|l| format!("#{l}")).collect()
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

    /// Where the current turn runs, or else the host's drop of a guest resource, whose
    /// destructor runs now, or else the synchronous export that runs now. Neither has hooks.
    /// `None` outside of any task. A record's exports proxy calls each export as it reports it,
    /// so that is the one it reported last. A replay's may take the next export before it runs
    /// the one before, so that is the one it took first.
    fn here(&self) -> Result<At, Error> {
        let entering = match self.replay {
            false => self.entering.back(),
            true => self.entering.front(),
        };
        let task = self.dropping.as_ref().or(entering.map(|(task, _)| task));
        match self.current {
            Some(slot) => self.at(slot),
            None => Ok(At {
                task: task.cloned(),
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

    /// Rule 2, at the end of a turn. Nothing in a record. In a replay, the mocks of the host's
    /// ends do the lines the guest's next line follows from, and then the host does what that
    /// line needs: the exports proxy calls an export or drops a resource, or a parked call
    /// completes, by its return or the event that delivers it.
    ///
    /// When the trace has no more guest lines, or the guest is idle and the next one is no
    /// export, the exports proxy gets `None`: no run reaches the rest, which `finish` reports.
    fn publish(&mut self) -> Result<(), Error> {
        if !self.replay {
            return Ok(());
        }
        while let Some(line) = self.ctx.pending() {
            // A host drop waits for this return, which the exports proxy reports.
            if let Event::ExportRet(_) = line.event {
                return Ok(());
            }
            self.host_end(line)?;
        }
        let line = match self.ctx.next() {
            Some(line)
                if !self.idle() || matches!(line.event, Event::Export(_) | Event::HostDrop(_)) =>
            {
                line
            }
            _ => {
                if let Some(driver) = self.waiting.driver.take() {
                    let _ = driver.send(None);
                }
                return Ok(());
            }
        };
        match &line.event {
            Event::Export(_) | Event::HostDrop(_) => {
                if let Some(driver) = self.waiting.driver.take() {
                    let event = self.host_event(line)?;
                    let _ = driver.send(Some(event));
                }
            }
            // A call its caller blocks in.
            Event::Ret(Ret { subtask, ret, .. }) => self.resolve(subtask, ret.clone()),
            // A cancel that came too late: the call returned first.
            Event::SubtaskCancel(SubtaskCancel {
                subtask,
                result: CancelReturn::Returned(Returned { ret, .. }),
            }) => self.resolve(subtask, ret.clone()),
            event => {
                if let Some(Ready {
                    source,
                    event: WaitableEvent::Subtask(Returned { ret, .. }),
                }) = event.ready()
                {
                    self.resolve(source, ret.clone());
                }
            }
        }
        Ok(())
    }

    /// The mock of a host's end, the line's `host`, does the trace's `line`, and checks what
    /// came of it.
    fn host_end(&mut self, line: Line) -> Result<(), Error> {
        let end = line.host_object().unwrap().to_string();
        let Some(mock) = self.mocks.get_mut(&end) else {
            fail!("the trace has the host use {end}, which is no end the guest shares");
        };
        let event = match line.event {
            Event::HostWrite(write) => {
                mock.write(&write.items);
                Event::HostWrite(write)
            }
            Event::HostRead(read) => {
                mock.read(read.capacity);
                Event::HostRead(read)
            }
            Event::HostDone(_) => {
                let Some((count, items, result)) = mock.done() else {
                    fail!(
                        "the trace has the host's operation on {end} done, but the guest hasn't done its part"
                    );
                };
                Event::HostDone(HostDone {
                    count,
                    items,
                    result: copy_result(result)?,
                })
            }
            Event::HostDrop(None) => {
                self.mocks.remove(&end).unwrap().drop_end();
                Event::HostDrop(None)
            }
            event => fail!(
                "the trace has the host's end {end} do {}, which it can't",
                trace::json(&Line::host(end.clone(), event))
            ),
        };
        self.push_host(end, event)
    }

    /// Replay: `mock` is the host's end of the stream or future `end`, e.g. `#stream-1`, which
    /// the trace's `host-*` lines drive.
    pub fn mock(&mut self, end: String, mock: Box<dyn MockEnd>) -> Result<(), Error> {
        if self.mocks.insert(end.clone(), mock).is_some() {
            fail!("{end} crossed twice");
        }
        Ok(())
    }

    /// Completes the parked call `subtask` with `ret`, if it is one.
    fn resolve(&mut self, subtask: &str, ret: Option<String>) {
        let label = unhash(subtask);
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
            expected_ret: None,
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
        let (tx, rx) = oneshot::channel();
        self.waiting.driver = Some(tx);
        self.publish()?;
        Ok(Reply::Later(rx))
    }

    /// Takes the trace's next line, an export call or a host drop, for the exports proxy.
    fn host_event(&mut self, line: Line) -> Result<ExportEvent, Error> {
        let label = line.thread().map(unhash).map(str::to_string);
        match line.event {
            Event::Export(ExportCall { method, args }) => {
                let task = label::open(&mut self.ctx, label.as_deref(), None)?;
                let mut export = self.enter(task, method, args)?;
                export.expected_ret = self.trace_ret(&export.task)?;
                Ok(ExportEvent::Call(export))
            }
            Event::HostDrop(Some(handle)) => {
                self.drop_in(label.as_deref(), handle.clone())?;
                Ok(ExportEvent::Drop(handle))
            }
            _ => unreachable!(),
        }
    }

    /// The export of `task`, an export call that has not returned, returned `ret` to the exports
    /// proxy. The task may still run, until it exits.
    ///
    /// The line meets the streams and futures in `ret`: the host gets their ends with it, so its
    /// lines on them follow it. A replay's exports proxy has made their mocks by then.
    pub fn export_ret(
        &mut self,
        task: &str,
        ret: Option<String>,
        time: Option<u64>,
    ) -> Result<(), Error> {
        let Some(task) = self.exported.take(task) else {
            fail!("#{task} returned to the proxy, but it is no export call");
        };
        let line = Line {
            side: Side::Host(task.to_string()),
            with: std::mem::take(&mut self.handed),
            event: Event::ExportRet(ExportRet { ret, time }),
        };
        self.ctx.push(line)?;
        // The guest has dropped the borrows the host lent it, as `task.return` requires (S8).
        self.ctx.end_scope(task.as_str());
        // A synchronous export has no hooks: it ends here.
        if let Some(i) = self.entering.iter().position(|(t, _)| *t == task) {
            let (task, _) = self.entering.remove(i).unwrap();
            label::close(&mut self.ctx, &task)?;
        }
        self.publish()
    }

    /// Record: the exports proxy hands the host the stream or future `label`, e.g. `stream-1`,
    /// in the result of the export it relates now.
    pub fn handed(&mut self, label: &str) {
        self.handed.push(format!("#{label}"));
    }

    /// In a replay, the trace's result of the export of `task`. A trace with no return of it has
    /// none, and fails once the export returns.
    fn trace_ret(&self, task: &str) -> Result<Option<String>, Error> {
        match self.ctx.next_of(&Side::Host(format!("#{task}"))) {
            Some(Line {
                event: Event::ExportRet(ExportRet { ret, .. }),
                ..
            }) => Ok(ret),
            Some(line) => fail!("#{task} returns next, but the trace has {}", trace::json(&line)),
            None => Ok(None),
        }
    }

    /// In a replay, the export of `task` returned to the exports proxy, which checked its result
    /// against the trace's, from [`Export::expected_ret`]. The check made the mocks of the ends in it, so
    /// the host's lines on them may run now.
    pub fn replay_export_ret(&mut self, task: &str) -> Result<(), Error> {
        assert!(self.replay, "only a replay answers from the trace");
        let ret = match self.ctx.next_of(&Side::Host(format!("#{task}"))) {
            Some(Line {
                event: Event::ExportRet(ExportRet { ret, .. }),
                ..
            }) => ret,
            Some(line) => fail!("#{task} returned, but the trace has {}", trace::json(&line)),
            None => fail!("#{task} returned, but the trace has no more of it"),
        };
        self.export_ret(task, ret, None)
    }

    /// Record: the host drops a guest resource it holds, the own handle value. The drop runs
    /// the resource's destructor in a task of its own, until [`Runtime::host_dropped`].
    pub fn host_drop(&mut self, handle: String) -> Result<(), Error> {
        self.drop_in(None, handle)
    }

    /// Opens the task of the host's drop of `handle`, with the trace's `label` in a replay.
    fn drop_in(&mut self, label: Option<&str>, handle: String) -> Result<(), Error> {
        if let Some(task) = &self.dropping {
            fail!("the host dropped {handle} in the drop of {task}");
        }
        let task: Task = label::open(&mut self.ctx, label, None)?;
        let at = At {
            task: Some(task.clone()),
            thread: None,
        };
        self.push(&at, Event::HostDrop(Some(handle)))?;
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

    /// The host's side of the stream or future `end`, e.g. `#stream-1`, from its relay: in no
    /// task.
    pub fn host_copy(&mut self, end: String, event: Event) -> Result<(), Error> {
        self.push_host(end, event)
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
            // The runtime calls the callback, with the event it waited for, or none after a
            // yield.
            Op::Callback => {
                self.current = Some(slot);
                let at = self.at(slot)?;
                let (ready, with) = self.delivered(slot, a, b, c)?;
                self.push_with(&at, with, Event::Callback(ready))?;
            }
            Op::LowerSync => {
                self.current = Some(slot);
                self.sync_caller = Some(slot);
            }
            // They block: the turn ends. Their lines are written when they return.
            Op::Wait => {
                let at = self.at(slot)?;
                self.expect(&at, "waitable-set.wait", |e| {
                    matches!(e, Event::WaitableSetWait(_))
                })?;
                self.current = None;
                self.publish()?;
            }
            Op::Yield => {
                let at = self.at(slot)?;
                self.expect(&at, "thread.yield", |e| matches!(e, Event::ThreadYield))?;
                self.current = None;
                self.publish()?;
            }
            Op::Poll => self.publish()?,
            // A synchronous copy or cancel may block, so its turn ends; an async one doesn't,
            // and Rule 2 then has nothing to do.
            Op::Copy { write, .. } => {
                let at = self.at(slot)?;
                let (op, is_op): (_, fn(&Event) -> bool) = match write {
                    true => ("a write", |e| matches!(e, Event::Write(_))),
                    false => ("a read", |e| matches!(e, Event::Read(_))),
                };
                self.expect(&at, op, is_op)?;
                self.current = None;
                self.publish()?;
            }
            Op::Cancel { write, .. } => {
                let at = self.at(slot)?;
                let (op, is_op): (_, fn(&Event) -> bool) = match write {
                    true => ("a cancel of a write", |e| matches!(e, Event::CancelWrite(_))),
                    false => ("a cancel of a read", |e| matches!(e, Event::CancelRead(_))),
                };
                self.expect(&at, op, is_op)?;
                self.current = None;
                self.publish()?;
            }
            // A synchronous cancel may block until the callee has ended, so its turn ends; the
            // trace's result tells Rule 2 whether the call returned before the cancel.
            Op::SubtaskCancel => {
                let at = self.at(slot)?;
                self.expect(&at, "subtask.cancel", |e| {
                    matches!(e, Event::SubtaskCancel(_))
                })?;
                self.current = None;
                self.publish()?;
            }
            Op::SubtaskDrop => {}
            Op::Lower => fail!("an async lowering has no before hook"),
            Op::Other(name) => fail!("{name} is not supported yet"),
        }
        Ok(())
    }

    pub fn after(
        &mut self,
        site: u32,
        thread: u32,
        a: u32,
        _b: u32,
        c: u32,
        result: u64,
    ) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        match site.op {
            Op::Lift | Op::Callback => {
                let at = self.at(slot)?;
                let code = match result & 0xf {
                    EXIT => CallbackCode::Exit,
                    YIELD => CallbackCode::Yield,
                    WAIT => CallbackCode::Wait,
                    code => fail!("callback code {code} is not supported yet"),
                };
                self.push(&at, Event::CallbackCode(code))?;
                match code {
                    CallbackCode::Exit => label::close(&mut self.ctx, at.task.as_ref().unwrap())?,
                    // The runtime calls the callback back, which is the thread's next line.
                    CallbackCode::Wait | CallbackCode::Yield => {
                        self.expect(&at, "the callback", |e| matches!(e, Event::Callback(_)))?
                    }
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
                self.push(&at, Event::ThreadYield)?;
                self.current = Some(slot);
            }
            Op::Copy { write, stream } => {
                self.current = Some(slot);
                let copy = GuestCopy {
                    end: end_name(slot, a),
                    len: stream.then_some(c),
                    result: copy_outcome(result)?,
                };
                let event = if write {
                    Event::Write(copy)
                } else {
                    Event::Read(copy)
                };
                let at = self.at(slot)?;
                let with = self.ends(stream, write);
                self.push_with(&at, with, event)?;
            }
            Op::Cancel { write, stream } => {
                self.current = Some(slot);
                let cancel = GuestCancel {
                    end: end_name(slot, a),
                    result: copy_outcome(result)?,
                };
                let event = match write {
                    true => Event::CancelWrite(cancel),
                    false => Event::CancelRead(cancel),
                };
                let at = self.at(slot)?;
                let with = self.ends(stream, write);
                self.push_with(&at, with, event)?;
            }
            Op::SubtaskCancel => {
                self.current = Some(slot);
                let at = self.at(slot)?;
                let subtask = self.source(slot, EVENT_SUBTASK, a)?;
                let result = match result {
                    BLOCKED => CancelReturn::Blocked,
                    r => match self.ended(&subtask, r as u32)? {
                        Some(returned) => CancelReturn::Returned(returned),
                        None if r as u32 == CANCELLED_BEFORE_STARTED => {
                            CancelReturn::CancelledBeforeStarted
                        }
                        None => CancelReturn::CancelledBeforeReturned,
                    },
                };
                let cancel = SubtaskCancel {
                    subtask: subtask.to_string(),
                    result,
                };
                self.push(&at, Event::SubtaskCancel(cancel))?;
            }
            Op::Wait | Op::Poll | Op::SubtaskDrop => {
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
        let at = self.at(slot)?;
        let (ready, with) = self.delivered(slot, code, payload.0, payload.1)?;
        let event = match (site.op, ready) {
            (Op::Wait, Some(ready)) => {
                self.current = Some(slot);
                Event::WaitableSetWait(ready)
            }
            (Op::Wait, None) => fail!("a wait returned no event"),
            (Op::Poll, ready) => Event::WaitableSetPoll(ready),
            (op, _) => fail!("{op:?} has no event hook"),
        };
        self.push_with(&at, with, event)
    }

    /// The guest got a stream or future event `code` on its end `index`: a copy ended with the
    /// packed result `packed`. The end is named by the guest's handle, as no hook sees an end
    /// cross (see [`end_name`]). Its relay's lines say what the other side did.
    fn copy_event(code: u32, packed: u32) -> Result<WaitableEvent, Error> {
        let copy = stream_copy(packed)?;
        let result = copy.result;
        Ok(match code {
            EVENT_STREAM_READ => WaitableEvent::StreamRead(copy),
            EVENT_STREAM_WRITE => WaitableEvent::StreamWrite(copy),
            // A future's event carries no count.
            EVENT_FUTURE_READ => WaitableEvent::FutureRead(result),
            _ => WaitableEvent::FutureWrite(result),
        })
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

    /// The event `code` with payload `p1`, `p2` that the guest's thread `slot` got by a wait, a
    /// poll or a callback, none for `EVENT_NONE`, and the ends it meets, the line's `with`. A
    /// subtask's event retires its label.
    fn delivered(
        &mut self,
        slot: Slot,
        code: u32,
        p1: u32,
        p2: u32,
    ) -> Result<(Option<Ready>, Vec<String>), Error> {
        if code == EVENT_NONE {
            return Ok((None, vec![]));
        }
        if let EVENT_STREAM_READ..=EVENT_FUTURE_WRITE = code {
            let ready = Ready {
                source: end_name(slot, p1),
                event: Self::copy_event(code, p2)?,
            };
            let stream = matches!(code, EVENT_STREAM_READ | EVENT_STREAM_WRITE);
            let write = matches!(code, EVENT_STREAM_WRITE | EVENT_FUTURE_WRITE);
            return Ok((Some(ready), self.ends(stream, write)));
        }
        let subtask = self.source(slot, code, p1)?;
        let event = match self.ended(&subtask, p2)? {
            Some(returned) => WaitableEvent::Subtask(returned),
            None if p2 == CANCELLED_BEFORE_RETURNED => WaitableEvent::SubtaskCancelled,
            None => fail!("a subtask event has state {p2}"),
        };
        let ready = Ready {
            source: subtask.to_string(),
            event,
        };
        Ok((Some(ready), vec![]))
    }

    /// The guest learned that `subtask` ended in `state`, by an event or by its cancel: retires
    /// it, and returns its result if it returned, or none if it was cancelled.
    fn ended(&mut self, subtask: &Subtask, state: u32) -> Result<Option<Returned>, Error> {
        let returned = match state {
            RETURNED => {
                let call = self.calls.remove(subtask).unwrap();
                let ret = match (call.external, call.result) {
                    (true, Some(ret)) => ret,
                    (true, None) => {
                        fail!("{subtask} was delivered before the host gave its result")
                    }
                    // No proxy sees a call between two instances of the guest.
                    (false, _) => None,
                };
                Some(Returned {
                    ret,
                    time: call.time,
                })
            }
            CANCELLED_BEFORE_STARTED | CANCELLED_BEFORE_RETURNED => {
                self.calls.remove(subtask);
                // A replay's parked call never gets the trace's answer: its forwarding code was
                // dropped with the callee's task.
                self.waiting.parked.remove(subtask);
                None
            }
            state => fail!("subtask state {state} is not supported yet"),
        };
        label::close(&mut self.ctx, subtask)?;
        Ok(returned)
    }
}

/// The side of a guest's line at `at`: its thread, a spawned one's label, or else the task's,
/// for its implicit thread. `None` outside of any task.
fn guest_side(at: &At) -> Option<Side> {
    match (&at.thread, &at.task) {
        (Some(thread), _) => Some(Side::Guest(thread.to_string())),
        (None, Some(task)) => Some(Side::Guest(task.to_string())),
        (None, None) => None,
    }
}

/// How the trace names the guest's end at handle `index` of `slot`'s instance:
/// `@instance:handle`. A stand-in for the end's label until the guest can name its pair
/// (`docs/p3-thin-abi.md`, "Pair identity"): no hook sees an end cross, so Γ can't bind the
/// guest's handle to the relay's label.
fn end_name(slot: Slot, index: u32) -> String {
    format!("@{}:{index}", slot.instance)
}

/// What a copy or cancel returned: `None` if BLOCKED, and else its count and copy result.
fn copy_outcome(result: u64) -> Result<CopyReturn, Error> {
    match result {
        BLOCKED => Ok(CopyReturn::Blocked),
        packed => stream_copy(packed as u32).map(CopyReturn::Copied),
    }
}

/// A completed copy's packed result: the count in the high bits, the copy result in the low 4.
fn stream_copy(packed: u32) -> Result<StreamCopy, Error> {
    Ok(StreamCopy {
        count: packed >> 4,
        result: copy_result(packed & 0xf)?,
    })
}

/// The canonical ABI's copy result `r`.
pub(crate) fn copy_result(r: u32) -> Result<CopyResult, Error> {
    Ok(match r {
        0 => CopyResult::Completed,
        1 => CopyResult::Dropped,
        2 => CopyResult::Cancelled,
        r => fail!("copy result {r} is not one of the canonical ABI's"),
    })
}
