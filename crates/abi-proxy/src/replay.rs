//! A replay: the trace has what the host did, and the runtime does it, when the run reaches it.
//! What the guest does is checked against the trace.
use crate::abi::copy_result;
use crate::label::{self, Subtask, Task};
use crate::{Context, Error, Mode, Op, Runtime, State, fail};
use futures_channel::oneshot;
use std::collections::{HashMap, VecDeque};
use trace::{
    Call as CallLine, CancelReturn, CopyResult, CopyReturn, Event, ExportCall, ExportRet, HostDone,
    Line, Ready, Ret, Returned, Side, SubtaskCancel, WaitableEvent,
};

/// The trace a replay reads, and its cursor (see `trace::Cursor`).
pub trait Reader {
    /// Checks `line` against the trace, and consumes the trace's.
    fn check(&mut self, line: Line) -> Result<(), Error>;
    /// The guest's next line.
    fn next(&self) -> Option<Line>;
    /// The next line on a guest thread or a host object, including meetings via `with`.
    fn next_of(&self, side: &Side) -> Option<Line>;
    /// The next host action or the return it depends on (see `trace::Cursor::pending`).
    fn pending(&self) -> Option<Line>;
    /// The run ended.
    fn finish(&self) -> Result<(), Error>;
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
    /// The trace's result, for the exports proxy to check the guest's against once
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
    /// True if this mock holds the readable end.
    fn readable(&self) -> bool;
    /// Starts writing `items`, the trace's WAVE list.
    fn write(&mut self, items: &str);
    /// Starts reading up to `capacity` items.
    fn read(&mut self, capacity: u32);
    /// Collect a ready stream write without advancing the trace.
    fn poll_write(&mut self) {}
    /// The operation started last, once it completed: the count it copied, the items it read
    /// as a WAVE list, and the canonical ABI's copy result.
    /// If `cancel` is set, cancel a still-blocked operation and report its actual result.
    fn done(&mut self, cancel: bool) -> Option<(u32, Option<String>, u32)>;
    /// Drops the end.
    fn drop_end(self: Box<Self>);
}

fn unhash(label: &str) -> &str {
    label.strip_prefix('#').unwrap_or(label)
}

/// The state of a replay.
pub struct Replay<R: Reader> {
    trace: R,
    /// The calls the trace has not answered yet.
    parked: HashMap<Subtask, oneshot::Sender<Option<String>>>,
    /// Parked calls completed whose forwarding code has not run since.
    waking: usize,
    /// The exports proxy, waiting for its next export.
    driver: Option<oneshot::Sender<Option<ExportEvent>>>,
    /// The host's ends of the streams and futures, by their trace name, e.g. `#stream-1`.
    mocks: HashMap<String, Box<dyn MockEnd>>,
}

impl<R: Reader> Replay<R> {
    pub fn new(trace: R) -> Self {
        Replay {
            trace,
            parked: HashMap::new(),
            waking: 0,
            driver: None,
            mocks: HashMap::new(),
        }
    }

    /// A host's line on `host`, an end.
    fn push_host(&mut self, host: String, event: Event) -> Result<(), Error> {
        self.trace.check(Line::host(host, event))
    }

    /// The trace's return of the export of `task`, if the trace has it.
    fn trace_ret(&self, task: &str) -> Result<Option<ExportRet>, Error> {
        match self.trace.next_of(&Side::Host(format!("#{task}"))) {
            Some(Line {
                event: Event::ExportRet(ret),
                ..
            }) => Ok(Some(ret)),
            Some(line) => fail!(
                "#{task} returns next, but the trace has {}",
                trace::json(&line)
            ),
            None => Ok(None),
        }
    }
}

impl<C: Context, R: Reader> Mode<C> for Replay<R> {
    fn push(&mut self, line: Line) -> Result<(), Error> {
        let observed = match &line.event {
            Event::Read(copy) if copy.len.is_some() && copy.result != CopyReturn::Blocked => {
                self.trace.next()
            }
            _ => None,
        };
        self.trace.check(line)?;
        // A reader drop can turn a pending Completed(n) into Dropped(n).
        // Collect the write now only if HostDone is next on its chain:
        // another read may still need the rest of the same buffer.
        for end in observed.into_iter().flat_map(|read| read.with) {
            if let Some(mock) = self.mocks.get_mut(&end)
                && let Some(Line {
                    event: Event::HostDone(done),
                    ..
                }) = self.trace.next_of(&Side::Host(end))
                && done.result == CopyResult::Completed
            {
                mock.poll_write();
            }
        }
        Ok(())
    }
    /// None: a replay takes `with` from the trace. Γ learns of the guest's drop of an end at the
    /// host's time, which a replay may place elsewhere, so its answer could differ.
    fn ends(&self, _ctx: &C, _stream: bool, _write: bool) -> Vec<String> {
        vec![]
    }
    /// The label of the trace's next line, if it is a call. A call the trace doesn't have next
    /// gets a fresh one, and fails its check.
    fn next_subtask(&self) -> Option<String> {
        match self.trace.next().map(|l| l.event) {
            Some(Event::Call(call)) => Some(unhash(&call.subtask).to_string()),
            _ => None,
        }
    }
    /// Checks that the thread's next line is the op's. Otherwise a trace that has the thread do
    /// something else would never let the op return, and the replay would hang instead of
    /// failing. Other threads' lines may come first: they run while this one blocks.
    fn expect(&self, side: &Side, op: &Op) -> Result<(), Error> {
        let (op, is_op) = op.line();
        match self.trace.next_of(side) {
            Some(line) if is_op(&line.event) => Ok(()),
            Some(line) => fail!(
                "the guest called {op}, but the trace has {}",
                trace::json(&line)
            ),
            None => fail!("the guest called {op}, but the trace has no more of its thread"),
        }
    }
    /// The exports proxy may take the next export before it runs the one before: the one it took
    /// first.
    fn running(entering: &VecDeque<(Task, String)>) -> Option<&Task> {
        entering.front().map(|(task, _)| task)
    }
    /// A parked call never gets the trace's answer: its forwarding code was dropped with the
    /// callee's task.
    fn cancelled(&mut self, subtask: &Subtask) {
        self.parked.remove(subtask);
    }
    fn turn_ended(rt: &mut Runtime<C, Self>) -> Result<(), Error> {
        rt.publish()
    }
}

impl<C: Context, R: Reader> Runtime<C, Replay<R>> {
    // What the trace has the host do next.

    /// Whether nothing is left to run but new exports: no task is live or about to enter, and
    /// no call waits for the trace.
    fn idle(&self) -> bool {
        self.entering.is_empty() && !self.ctx.has_task() && self.mode.parked.is_empty()
    }

    /// Rule 2, at the end of a turn: the mocks of the host's ends do the lines the guest's next
    /// line follows from, and then the host does what that line needs: the exports proxy calls an
    /// export or drops a resource, or a parked call completes, by its return or the event that
    /// delivers it.
    ///
    /// When the trace has no more guest lines, or the guest is idle and the next one is no
    /// export, the exports proxy gets `None`: no run reaches the rest, which `finish` reports.
    fn publish(&mut self) -> Result<(), Error> {
        while let Some(line) = self.mode.trace.pending() {
            // Wait for the exports proxy to hand over the resource or end.
            if let Event::ExportRet(_) = line.event {
                return Ok(());
            }
            // The driver can request another export before building the arguments
            // of a queued call. Retry at the next turn boundary once its mocks exist.
            if !self.entering.is_empty()
                && !self.mode.mocks.contains_key(line.host_object().unwrap())
            {
                return Ok(());
            }
            self.host_end(line)?;
        }
        let line = match self.mode.trace.next() {
            Some(line)
                if !self.idle() || matches!(line.event, Event::Export(_) | Event::HostDrop(_)) =>
            {
                line
            }
            _ => {
                if let Some(driver) = self.mode.driver.take() {
                    let _ = driver.send(None);
                }
                return Ok(());
            }
        };
        match &line.event {
            Event::Export(_) | Event::HostDrop(_) => {
                if let Some(driver) = self.mode.driver.take() {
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

    /// Completes the parked call `subtask` with `ret`, if it is one.
    fn resolve(&mut self, subtask: &str, ret: Option<String>) {
        let label = unhash(subtask);
        if let Some(tx) = self.mode.parked.remove(label) {
            self.calls.get_mut(label).unwrap().result = Some(ret.clone());
            self.mode.waking += 1;
            let _ = tx.send(ret);
        }
    }

    /// The parked calls the replay completed whose forwarding code has not run since, to
    /// return their results. A hook that published one lets them run before it returns
    /// (spike S1), so that the guest's next poll sees the result.
    pub fn waking(&self) -> usize {
        self.mode.waking
    }

    /// The forwarding code of a parked call got its result.
    pub fn woke(&mut self) -> Result<(), Error> {
        if self.mode.waking == 0 {
            fail!("a parked call woke that the replay did not complete");
        }
        self.mode.waking -= 1;
        Ok(())
    }

    /// The run ended: it must have reached the end of the trace.
    pub fn finish(&self) -> Result<(), Error> {
        self.mode.trace.finish()
    }

    // The imports proxy, whose answers are the trace's.

    /// The imports proxy gets a call of `method`, which the trace answers: at once
    /// if its `Ret` is next, and once the replay reaches its delivery otherwise.
    ///
    /// Returns the trace's arguments, for the imports proxy to check the guest's against.
    pub fn call(&mut self, method: String) -> Result<(Vec<String>, Reply<Option<String>>), Error> {
        let args = match self.mode.trace.next() {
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
        let now = match self.mode.trace.next().map(|l| l.event) {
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
        self.mode.parked.insert(subtask, tx);
        // The caller blocks, so its turn ends.
        if state == State::Blocked {
            self.publish()?;
        }
        Ok(Reply::Later(rx))
    }

    /// The guest drops a host resource it holds. The trace's next line must be a drop in the same
    /// task. Returns the trace's handle value, for the imports proxy to check the guest's
    /// against.
    pub fn guest_drop(&mut self) -> Result<String, Error> {
        let handle = match self.mode.trace.next() {
            Some(Line {
                event: Event::GuestDrop(handle),
                ..
            }) => handle,
            Some(line) => fail!(
                "the guest dropped a resource, but the trace has {}",
                trace::json(&line)
            ),
            None => fail!("the guest dropped a resource, but the trace has ended"),
        };
        self.guest_dropped(handle.clone())?;
        Ok(handle)
    }

    /// The mock of a host's end, the line's `host`, does the trace's `line`, and checks what
    /// came of it.
    fn host_end(&mut self, line: Line) -> Result<(), Error> {
        let end = line.host_object().unwrap().to_string();
        let Some(mock) = self.mode.mocks.get_mut(&end) else {
            fail!("the trace has the host use {end}, which is no end the guest shares");
        };
        let event = match line.event {
            Event::HostWrite(write) if !mock.readable() => {
                mock.write(&write.items);
                Event::HostWrite(write)
            }
            Event::HostRead(read) if mock.readable() => {
                mock.read(read.capacity);
                Event::HostRead(read)
            }
            Event::HostDone(expected) => {
                let cancel = expected.result == CopyResult::Cancelled;
                let Some((count, items, result)) = mock.done(cancel) else {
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
            Event::HostReadableDrop if mock.readable() => {
                self.mode.mocks.remove(&end).unwrap().drop_end();
                Event::HostReadableDrop
            }
            Event::HostWritableDrop if !mock.readable() => {
                self.mode.mocks.remove(&end).unwrap().drop_end();
                Event::HostWritableDrop
            }
            event => fail!(
                "the trace has the host's end {end} do {}, which it can't",
                trace::json(&Line::host(end.clone(), event))
            ),
        };
        self.mode.push_host(end, event)
    }

    /// `mock` is the host's end of the stream or future `end`, e.g. `#stream-1`, which
    /// the trace's `host-*` lines drive.
    pub fn mock(&mut self, end: String, mock: Box<dyn MockEnd>) -> Result<(), Error> {
        if self.mode.mocks.insert(end.clone(), mock).is_some() {
            fail!("{end} crossed twice");
        }
        Ok(())
    }

    // The exports proxy, which does the trace's calls and drops.

    /// What the exports proxy is to do next, once the trace reaches it: call an
    /// export, or drop a guest resource. `None` once the trace has no more guest lines, or no
    /// run could reach them (see [`Runtime::finish`]).
    pub fn next_export(&mut self) -> Result<Reply<Option<ExportEvent>>, Error> {
        assert!(self.mode.driver.is_none(), "one next_export at a time");
        let (tx, rx) = oneshot::channel();
        self.mode.driver = Some(tx);
        self.publish()?;
        Ok(Reply::Later(rx))
    }

    /// Takes the trace's next line, an export call or a host drop, for the exports proxy.
    fn host_event(&mut self, line: Line) -> Result<ExportEvent, Error> {
        // A guest's line, so of a task.
        let label = unhash(line.thread().unwrap()).to_string();
        match line.event {
            Event::Export(ExportCall { method, args }) => {
                let task = label::open(&mut self.ctx, Some(&label), None)?;
                self.enter(task, method.clone(), args.clone())?;
                // A trace with no return of it has none, and fails once the export returns.
                let ret = self.mode.trace_ret(&label)?;
                Ok(ExportEvent::Call(Export {
                    task: label,
                    method,
                    args,
                    expected_ret: ret.and_then(|r| r.ret),
                }))
            }
            Event::HostDrop(handle) => {
                self.drop_in(Some(&label), handle.clone())?;
                Ok(ExportEvent::Drop(handle))
            }
            _ => unreachable!(),
        }
    }

    /// The export of `task` returned to the exports proxy, which checked its result against the
    /// trace's, from [`Export::expected_ret`]. The check made the mocks of the ends in it, so the
    /// host's lines on them may run now.
    pub fn export_ret(&mut self, task: &str) -> Result<(), Error> {
        let Some(ExportRet { ret }) = self.mode.trace_ret(task)? else {
            fail!("#{task} returned, but the trace has no more of it");
        };
        self.exported(task, vec![], ret)?;
        self.publish()
    }
}
