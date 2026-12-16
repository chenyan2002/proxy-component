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
//! This first slice handles async calls, waits, polls, yields and callbacks. Streams, futures,
//! spawned threads and cancellation are rejected with [`Error`].
use std::collections::{HashMap, VecDeque};
use std::fmt;

use futures_channel::oneshot;
use gamma::{Gamma, Id, Kind, Slot};
use trace::{Event, Line};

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

impl From<gamma::Error> for Error {
    fn from(e: gamma::Error) -> Self {
        Error(e.to_string())
    }
}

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
    task: Option<String>,
    thread: Option<String>,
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

enum Mode {
    /// The lines written so far.
    Record(Vec<Line>),
    Replay(Replay),
}

struct Replay {
    /// The trace's lines not yet seen, in order.
    lines: VecDeque<Line>,
    /// The calls the trace has not answered yet, by subtask label.
    parked: HashMap<String, oneshot::Sender<Option<String>>>,
    /// The exports proxy, waiting for its next export.
    driver: Option<oneshot::Sender<Option<Export>>>,
}

impl Replay {
    /// The index of the guest's next line: the first one left that is not an `ExportRet`.
    fn head(&self) -> Option<usize> {
        self.lines
            .iter()
            .position(|l| !matches!(l.event, Event::ExportRet { .. }))
    }

    fn peek(&self) -> Option<&Line> {
        self.head().map(|i| &self.lines[i])
    }
}

/// A line without its timings, which no replay reproduces.
fn untimed(line: &Line) -> Line {
    let mut line = line.clone();
    match &mut line.event {
        Event::ExportRet { time, .. } | Event::Ret { time, .. } => *time = None,
        _ => {}
    }
    line
}

fn unhash(label: &str) -> &str {
    label.strip_prefix('#').unwrap_or(label)
}

/// Records a run as a trace, or replays one.
pub struct Runtime {
    sites: Vec<Site>,
    gamma: Gamma,
    mode: Mode,
    /// The tasks the exports proxy has called and their methods, until the guest enters them.
    entering: VecDeque<(String, String)>,
    /// The thread of the current turn, between a turn start and a turn end.
    current: Option<Slot>,
    /// The open calls, by subtask label.
    calls: HashMap<String, Call>,
    /// The thread entering a synchronous lowering, until its call is opened.
    sync_caller: Option<Slot>,
}

impl Runtime {
    fn new(sites: Vec<Site>, mode: Mode) -> Self {
        Runtime {
            sites,
            gamma: Gamma::new(),
            mode,
            entering: VecDeque::new(),
            current: None,
            calls: HashMap::new(),
            sync_caller: None,
        }
    }

    /// Records a run.
    pub fn record(sites: Vec<Site>) -> Self {
        Runtime::new(sites, Mode::Record(Vec::new()))
    }

    /// Replays `trace`.
    pub fn replay(sites: Vec<Site>, trace: Vec<Line>) -> Self {
        Runtime::new(
            sites,
            Mode::Replay(Replay {
                lines: trace.into(),
                parked: HashMap::new(),
                driver: None,
            }),
        )
    }

    fn replaying(&mut self) -> &mut Replay {
        match &mut self.mode {
            Mode::Replay(r) => r,
            Mode::Record(_) => panic!("only a replay answers from the trace"),
        }
    }

    /// Γ, for the forwarding code to relate the resources it passes.
    pub fn gamma(&mut self) -> &mut Gamma {
        &mut self.gamma
    }

    /// The lines recorded since the last call. None in a replay.
    pub fn take_lines(&mut self) -> Vec<Line> {
        match &mut self.mode {
            Mode::Record(lines) => std::mem::take(lines),
            Mode::Replay(_) => Vec::new(),
        }
    }

    /// Ends a replay: the run must have reached the end of the trace.
    pub fn finish(&self) -> Result<(), Error> {
        if let Mode::Replay(r) = &self.mode
            && let Some(line) = r.lines.front()
        {
            fail!("the run ended before the trace's {}", trace::json(line));
        }
        Ok(())
    }

    /// Records a line, or checks it against the trace. An `ExportRet` is checked against its
    /// task's next line, the others against the guest's next line.
    fn push(&mut self, at: &At, event: Event) -> Result<(), Error> {
        let hash = |label: &Option<String>| label.as_ref().map(|l| format!("#{l}"));
        let line = Line {
            task: hash(&at.task),
            thread: hash(&at.thread),
            event,
        };
        let r = match &mut self.mode {
            Mode::Record(lines) => {
                lines.push(line);
                return Ok(());
            }
            Mode::Replay(r) => r,
        };
        let i = match line.event {
            Event::ExportRet { .. } => r.lines.iter().position(|l| l.task == line.task),
            _ => r.head(),
        };
        match i {
            Some(i) if untimed(&r.lines[i]) == untimed(&line) => {
                r.lines.remove(i);
                Ok(())
            }
            Some(i) => fail!(
                "the trace has {}, but the run has {}",
                trace::json(&r.lines[i]),
                trace::json(&line)
            ),
            None => fail!(
                "the trace has ended, but the run has {}",
                trace::json(&line)
            ),
        }
    }

    /// In a replay, the subtask label of the trace's next line, if it is a call: Γ takes the
    /// trace's labels. A call the trace doesn't have next gets a fresh one, and fails its check.
    fn next_subtask(&self) -> Option<String> {
        match &self.mode {
            Mode::Replay(r) => match r.peek().map(|l| &l.event) {
                Some(Event::Call { subtask, .. }) => Some(unhash(subtask).to_string()),
                _ => None,
            },
            Mode::Record(_) => None,
        }
    }

    /// The task and thread that the guest's thread `slot` runs.
    fn at(&self, slot: Slot) -> Result<At, Error> {
        match self.gamma.running(slot) {
            Some((task, thread)) => Ok(At {
                task: Some(task.to_string()),
                thread: thread.map(str::to_string),
            }),
            None => fail!(
                "thread {} of instance {} runs no task the trace knows",
                slot.index,
                slot.instance
            ),
        }
    }

    /// Where the current turn runs, or else the synchronous export the exports proxy called
    /// last, whose lift has no hooks. `None` outside of any task.
    fn here(&self) -> Result<At, Error> {
        match self.current {
            Some(slot) => self.at(slot),
            None => Ok(At {
                task: self.entering.back().map(|(task, _)| task.clone()),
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
    ) -> Result<String, Error> {
        let at = self.here()?;
        let label = self.next_subtask();
        let subtask = self
            .gamma
            .open(Kind::Subtask, label.as_deref(), at.task.as_deref())?;
        self.push(
            &at,
            Event::Call {
                subtask: format!("#{subtask}"),
                method,
                args,
            },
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
        };
        self.calls.insert(subtask.clone(), call);
        Ok(subtask)
    }

    /// The open call of `caller` in `state`.
    fn call_of(&self, caller: Slot, state: State) -> Option<String> {
        self.calls
            .iter()
            .find(|(_, call)| call.caller == Some(caller) && call.state == state)
            .map(|(subtask, _)| subtask.clone())
    }

    /// `subtask`'s result reaches the guest at its call site.
    fn returned(&mut self, subtask: &str) -> Result<(), Error> {
        let call = self.calls.remove(subtask).unwrap();
        if call.external && call.result.is_none() {
            fail!("#{subtask} returned to the guest before the host gave a result");
        }
        let event = Event::Ret {
            subtask: format!("#{subtask}"),
            ret: call.result.flatten(),
            time: None,
        };
        self.push(&call.at, event)?;
        self.gamma.close(subtask, &Kind::Subtask)?;
        Ok(())
    }

    /// Whether nothing is left to run but new exports: no task is live or about to enter, and
    /// no call waits for the trace.
    fn idle(&self) -> bool {
        self.entering.is_empty()
            && !self.gamma.bindings().any(|(_, b)| b.kind == Kind::Task)
            && match &self.mode {
                Mode::Replay(r) => r.parked.is_empty(),
                Mode::Record(_) => true,
            }
    }

    /// Rule 2, at the end of a turn: completes the operation of the trace's next line, if the
    /// host is to complete it, or gives the exports proxy its next export. Nothing in a record.
    ///
    /// When the trace has no more guest lines, or the guest is idle and the next one is no
    /// export, the exports proxy gets `None`: no run reaches the rest, which `finish` reports.
    fn publish(&mut self) -> Result<(), Error> {
        let idle = self.idle();
        let Mode::Replay(r) = &mut self.mode else {
            return Ok(());
        };
        let Some(i) = r.head() else {
            if let Some(driver) = r.driver.take() {
                let _ = driver.send(None);
            }
            return Ok(());
        };
        if idle && !matches!(r.lines[i].event, Event::Export { .. }) {
            if let Some(driver) = r.driver.take() {
                let _ = driver.send(None);
            }
            return Ok(());
        }
        let line = r.lines[i].clone();
        match line.event {
            Event::Export { method, args } => {
                if let Some(driver) = r.driver.take() {
                    let task = line.task.as_deref().map(unhash);
                    let export = self.enter(task, method, args)?;
                    let _ = driver.send(Some(export));
                }
            }
            Event::Deliver { source, ret } => self.resolve(&source, ret),
            // A poll hit: its result must be there before the poll.
            Event::Poll {
                source: Some(source),
            } => {
                let ret = match r.lines.get(i + 1).map(|l| &l.event) {
                    Some(Event::Deliver { source: s, ret }) if *s == source => ret.clone(),
                    _ => fail!("the trace's poll of {source} is not followed by its delivery"),
                };
                self.resolve(&source, ret)
            }
            // A call its caller blocks in.
            Event::Ret { subtask, ret, .. } => self.resolve(&subtask, ret),
            _ => {}
        }
        Ok(())
    }

    /// Completes the parked call `source` with `ret`, if it is one.
    fn resolve(&mut self, source: &str, ret: Option<String>) {
        let label = unhash(source);
        if let Some(tx) = self.replaying().parked.remove(label) {
            self.calls.get_mut(label).unwrap().result = Some(ret.clone());
            let _ = tx.send(ret);
        }
    }

    /// Opens the task of an export call, under `label` or a fresh one.
    fn enter(
        &mut self,
        label: Option<&str>,
        method: String,
        args: Vec<String>,
    ) -> Result<Export, Error> {
        let task = self.gamma.open(Kind::Task, label, None)?;
        let at = At {
            task: Some(task.clone()),
            thread: None,
        };
        let event = Event::Export {
            method: method.clone(),
            args: args.clone(),
        };
        self.push(&at, event)?;
        self.entering.push_back((task.clone(), method.clone()));
        Ok(Export { task, method, args })
    }

    // The forwarding code.

    /// The exports proxy calls an export. Returns the task's label, for [`Runtime::export_ret`].
    pub fn export(&mut self, method: String, args: Vec<String>) -> Result<String, Error> {
        Ok(self.enter(None, method, args)?.task)
    }

    /// In a replay, the export the exports proxy is to call next, once the trace reaches it.
    /// `None` once the trace has no more guest lines, or no run could reach them (see
    /// [`Runtime::finish`]).
    pub fn next_export(&mut self) -> Result<Reply<Option<Export>>, Error> {
        let idle = self.idle();
        let r = self.replaying();
        assert!(r.driver.is_none(), "one next_export at a time");
        match r.peek().cloned() {
            None => Ok(Reply::Now(None)),
            Some(line) if idle && !matches!(line.event, Event::Export { .. }) => {
                Ok(Reply::Now(None))
            }
            Some(Line {
                task,
                event: Event::Export { method, args },
                ..
            }) => {
                let export = self.enter(task.as_deref().map(unhash), method, args)?;
                Ok(Reply::Now(Some(export)))
            }
            Some(_) => {
                let (tx, rx) = oneshot::channel();
                r.driver = Some(tx);
                Ok(Reply::Later(rx))
            }
        }
    }

    /// The export of `task` returned `ret` to the exports proxy. The task may still run, until
    /// it exits.
    pub fn export_ret(&mut self, task: &str, ret: Option<String>) -> Result<(), Error> {
        let at = At {
            task: Some(task.to_string()),
            thread: None,
        };
        self.push(&at, Event::ExportRet { ret, time: None })?;
        // A synchronous export has no hooks: it ends here.
        if let Some(i) = self.entering.iter().position(|(t, _)| t == task) {
            self.entering.remove(i);
            self.gamma.close(task, &Kind::Task)?;
        }
        self.publish()
    }

    /// The imports proxy gets a call of `method`, to forward to the host. Returns the subtask's
    /// label, for [`Runtime::ret`].
    pub fn call(&mut self, method: String, args: Vec<String>) -> Result<String, Error> {
        assert!(
            matches!(self.mode, Mode::Record(_)),
            "a replay calls no host"
        );
        self.open_call(Some(method), args, true)
    }

    /// In a replay, the imports proxy gets a call of `method`, which the trace answers: at once
    /// if its `Ret` is next, and once the replay reaches its delivery otherwise.
    pub fn replay_call(
        &mut self,
        method: String,
        args: Vec<String>,
    ) -> Result<Reply<Option<String>>, Error> {
        let subtask = self.open_call(Some(method), args, true)?;
        let now = match self.replaying().peek().map(|l| &l.event) {
            Some(Event::Ret {
                subtask: s, ret, ..
            }) if unhash(s) == subtask => Some(ret.clone()),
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
    pub fn ret(&mut self, subtask: &str, ret: Option<String>) -> Result<(), Error> {
        assert!(
            matches!(self.mode, Mode::Record(_)),
            "a replay calls no host"
        );
        let Some(call) = self.calls.get_mut(subtask) else {
            fail!("#{subtask} returned, but it is not an open call");
        };
        call.result = Some(ret);
        if call.state == State::InCall {
            self.returned(subtask)?;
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
                    self.gamma.open(Kind::Task, None, None)?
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
                self.gamma.attach(&task, &Kind::Task, Id::Thread(slot))?;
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
                self.push(&at, Event::Wait {})?;
                self.current = None;
                self.publish()?;
            }
            Op::Yield => {
                let at = self.at(slot)?;
                self.push(&at, Event::Yield {})?;
                self.current = None;
                self.publish()?;
            }
            Op::Poll => self.publish()?,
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
                        self.gamma.close(at.task.as_deref().unwrap(), &Kind::Task)?;
                    }
                    YIELD => self.push(&at, Event::Yield {})?,
                    WAIT => self.push(&at, Event::Wait {})?,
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
                self.push(&at, Event::Resume {})?;
                self.current = Some(slot);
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
                let handle = Id::GuestHandle(Slot::new(caller.instance, handle));
                self.gamma.attach(&subtask, &Kind::Subtask, handle)?;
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
                    _ => Some(format!("#{}", self.source(slot, code, payload.0)?)),
                };
                self.push(&at, Event::Poll { source })?;
                if code == EVENT_NONE {
                    return Ok(());
                }
                self.observe(slot, code, payload.0, payload.1)
            }
            _ => fail!("{:?} has no event hook", site.op),
        }
    }

    /// The label of the object an event is about.
    fn source(&self, slot: Slot, code: u32, index: u32) -> Result<String, Error> {
        if code != EVENT_SUBTASK {
            fail!("event code {code} is not supported yet");
        }
        match self
            .gamma
            .by_id(Id::GuestHandle(Slot::new(slot.instance, index)))
        {
            Some(label) => Ok(label.to_string()),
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
            self.push(&at, Event::Resume {})?;
            return Ok(());
        }
        let subtask = self.source(slot, code, p1)?;
        if p2 != RETURNED {
            fail!("subtask state {p2} is not supported yet");
        }
        let call = self.calls.remove(&subtask).unwrap();
        let ret = match (call.external, call.result) {
            (true, Some(ret)) => ret,
            (true, None) => fail!("#{subtask} was delivered before the host gave its result"),
            // No proxy sees a call between two instances of the guest.
            (false, _) => None,
        };
        self.push(
            &at,
            Event::Deliver {
                source: format!("#{subtask}"),
                ret,
            },
        )?;
        self.gamma.close(&subtask, &Kind::Subtask)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(op: &str, functions: &[&str]) -> Site {
        Site {
            op: Op::of(op),
            instance: 0,
            functions: functions.iter().map(|f| f.to_string()).collect(),
        }
    }

    const LIFT: u32 = 0;
    const LOWER: u32 = 1;
    const WAIT_SITE: u32 = 2;

    /// An export `run` that calls `get`, and waits.
    fn recorder() -> Runtime {
        Runtime::record(vec![
            site("lift", &["run"]),
            site("lower", &["get"]),
            site("waitable-set.wait", &[]),
        ])
    }

    fn started(handle: u32) -> u64 {
        (STARTED | handle << 4) as u64
    }

    fn json(lines: Vec<Line>) -> Vec<String> {
        lines.iter().map(trace::json).collect()
    }

    #[test]
    fn results_are_delivered_in_the_order_the_guest_observes_them() {
        let mut r = recorder();
        let task = r.export("run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        let a = r.call("get".into(), vec!["1".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        let b = r.call("get".into(), vec!["2".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(4)).unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        // The host answers b first, but the guest gets a first.
        r.ret(&b, Some("20".into())).unwrap();
        r.ret(&a, Some("10".into())).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
            .unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (4, RETURNED))
            .unwrap();
        r.after(LIFT, 1, 0, 0, 0, EXIT).unwrap();
        r.export_ret(&task, None).unwrap();
        assert_eq!(
            json(r.take_lines())[4..],
            [
                r##"{"task":"#task-1","Deliver":{"source":"#subtask-1","ret":"10"}}"##,
                r##"{"task":"#task-1","Wait":{}}"##,
                r##"{"task":"#task-1","Deliver":{"source":"#subtask-2","ret":"20"}}"##,
                r##"{"task":"#task-1","ExportRet":{}}"##,
            ]
        );
        // Everything is closed, and the handles and the thread are free.
        assert_eq!(r.gamma().bindings().count(), 0);
    }

    #[test]
    fn a_handle_is_reused_after_its_subtask_is_delivered() {
        let mut r = recorder();
        r.export("run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        for (i, value) in ["10", "20"].into_iter().enumerate() {
            let sub = r.call("get".into(), vec![]).unwrap();
            r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
            r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
            r.ret(&sub, Some(value.into())).unwrap();
            r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
                .unwrap();
            let delivered = r.take_lines().pop().unwrap();
            let source = format!("#subtask-{}", i + 1);
            assert_eq!(
                delivered.event,
                Event::Deliver {
                    source,
                    ret: Some(value.into())
                }
            );
        }
    }

    #[test]
    fn an_entry_is_of_the_export_the_proxy_called() {
        let mut r = recorder();
        r.export("tick".into(), vec![]).unwrap();
        let err = r.before(LIFT, 1, 0, 0, 0).unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"the guest entered ["run"], but the proxy called tick"#
        );
    }

    #[test]
    fn a_started_call_is_one_the_proxy_saw() {
        let mut r = recorder();
        r.export("run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        let err = r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"the guest called ["get"], which no proxy saw"#
        );
    }

    #[test]
    fn a_delivery_needs_the_host_s_result() {
        let mut r = recorder();
        r.export("run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.call("get".into(), vec![]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        let err = r
            .event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 was delivered before the host gave its result"
        );
    }
}
