use crate::*;

/// A replay's position in its trace: the lines no run has reached yet. A replay consumes them
/// out of order, as each task and the host reach theirs.
pub struct Cursor {
    lines: std::collections::VecDeque<Line>,
}

/// A line without its timings, which no replay reproduces, and without its `with`, which the
/// record computed and a replay takes from the trace.
fn untimed(line: &Line) -> Line {
    let mut line = line.clone();
    line.with.clear();
    match &mut line.event {
        Event::ExportRet(ExportRet { time, .. }) | Event::Ret(Ret { time, .. }) => *time = None,
        event => {
            if let Some(Ready {
                event: WaitableEvent::Subtask(Returned { time, .. }),
                ..
            }) = event.ready_mut()
            {
                *time = None
            }
        }
    }
    line
}

/// What the host does for the guest to get `ready`: return the subtask's result. A stream or
/// future event needs nothing: its relay's lines before it made it pending.
fn resolve(ready: &Ready) -> Step {
    match &ready.event {
        WaitableEvent::Subtask(Returned { ret, time }) => Step::Resolve(Ret {
            subtask: ready.source.clone(),
            ret: ret.clone(),
            time: *time,
        }),
        _ => Step::None,
    }
}

impl Cursor {
    pub fn new(lines: Vec<Line>) -> Self {
        Cursor {
            lines: lines.into(),
        }
    }

    /// The index of the guest's next line: the first one left that is not an `ExportRet`,
    /// which the exports proxy sees only when it is next scheduled.
    fn head(&self) -> Option<usize> {
        self.lines
            .iter()
            .position(|l| !matches!(l.event, Event::ExportRet(_)))
    }

    /// The guest's next line.
    pub fn next(&self) -> Option<&Line> {
        self.head().map(|i| &self.lines[i])
    }

    /// The index of the next line of `task`, e.g. `#task-1`: the guest's on its implicit
    /// thread, or the host's `ExportRet` of it.
    fn of(&self, task: &str) -> Option<usize> {
        let task = Some(task);
        self.lines
            .iter()
            .position(|l| l.thread() == task || l.host_object() == task)
    }

    /// The next line of `task`, e.g. `#task-1`.
    pub fn next_of(&self, task: &str) -> Option<&Line> {
        self.of(task).map(|i| &self.lines[i])
    }

    /// Checks a line the run would write against the trace, and consumes the trace's: an
    /// `ExportRet` against its task's next line, the others against the guest's next line.
    pub fn push(&mut self, line: &Line) -> Result<(), String> {
        let i = match (&line.event, line.host_object()) {
            (Event::ExportRet(_), Some(task)) => self.of(task),
            _ => self.head(),
        };
        match i {
            Some(i) if untimed(&self.lines[i]) == untimed(line) => {
                self.lines.remove(i);
                Ok(())
            }
            Some(i) => Err(format!(
                "the trace has {}, but the run has {}",
                json(&self.lines[i]),
                json(line)
            )),
            None => Err(format!(
                "the trace has ended, but the run has {}",
                json(line)
            )),
        }
    }

    /// Whether the exports proxy may do the host's line `i` now. An export may overlap the
    /// tasks before it. A drop waits for every line before it, including the `ExportRet` that
    /// gave the host the resource.
    fn ready(&self, i: usize) -> bool {
        match self.lines[i].event {
            Event::Export(_) => true,
            Event::HostDrop(_) => i == 0,
            _ => false,
        }
    }

    /// Rule 2, at the end of a turn: what the trace's next line has the host do, given whether
    /// the guest is `idle`: no task is live or about to enter, and no call waits for the trace.
    pub fn step(&self, idle: bool) -> Result<Step, String> {
        let Some(i) = self.head() else {
            return Ok(Step::End);
        };
        let line = &self.lines[i];
        // `head` skips the host's `ExportRet`s, so a host line here is one of an end's.
        if line.host_object().is_some() {
            return Ok(Step::HostEnd(line.clone()));
        }
        let exports = matches!(line.event, Event::Export(_) | Event::HostDrop(_));
        if idle && !exports {
            return Ok(Step::End);
        }
        if let Some(ready) = line.event.ready() {
            return Ok(resolve(ready));
        }
        Ok(match &line.event {
            Event::Export(_) | Event::HostDrop(_) if self.ready(i) => Step::Host(line.clone()),
            // A call its caller blocks in.
            Event::Ret(ret) => Step::Resolve(ret.clone()),
            _ => Step::None,
        })
    }

    /// Ends a replay: the run must have reached the end of the trace.
    pub fn finish(&self) -> Result<(), String> {
        match self.lines.front() {
            Some(line) => Err(format!("the run ended before the trace's {}", json(line))),
            None => Ok(()),
        }
    }
}
