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
        Event::ExportRet(ExportRet { time, .. })
        | Event::Ret(Ret { time, .. })
        | Event::Ready(Ready {
            event: WaitableEvent::Subtask(Returned { time, .. }),
            ..
        }) => *time = None,
        _ => {}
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

    /// The next line of `task`, e.g. `#task-1`.
    pub fn next_of(&self, task: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.task.as_deref() == Some(task))
    }

    /// Checks a line the run would write against the trace, and consumes the trace's: an
    /// `ExportRet` against its task's next line, the others against the guest's next line.
    pub fn push(&mut self, line: &Line) -> Result<(), String> {
        let i = match line.event {
            Event::ExportRet(_) => self.lines.iter().position(|l| l.task == line.task),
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
    /// `is_end` tells a host drop's handle value of a stream's or future's end, by Γ's kind of
    /// its label, from a resource's.
    pub fn step(&self, idle: bool, is_end: impl Fn(&str) -> bool) -> Result<Step, String> {
        let Some(i) = self.head() else {
            return Ok(Step::End);
        };
        let line = &self.lines[i];
        let is_host = matches!(
            line.event,
            Event::Export(_)
                | Event::HostDrop(_)
                | Event::HostWrite(_)
                | Event::HostRead(_)
                | Event::HostDone(_)
        );
        if idle && !is_host {
            return Ok(Step::End);
        }
        Ok(match &line.event {
            Event::HostWrite(_) | Event::HostRead(_) | Event::HostDone(_) => {
                Step::HostEnd(line.event.clone())
            }
            Event::HostDrop(end) if is_end(end) => Step::HostEnd(line.event.clone()),
            Event::Export(_) | Event::HostDrop(_) if self.ready(i) => Step::Host(line.clone()),
            // A poll hit: its event must be pending before the poll.
            Event::Poll(Some(source)) => match self.lines.get(i + 1).map(|l| &l.event) {
                Some(Event::Ready(ready)) if ready.source == *source => resolve(ready),
                _ => {
                    return Err(format!(
                        "the trace's poll of {source} is not followed by its event"
                    ));
                }
            },
            Event::Ready(ready) => resolve(ready),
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
