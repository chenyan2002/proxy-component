//! The trace: JSON Lines, one observation per line, in guest observation order (see
//! `docs/p3-thin-abi.md`, "Trace format"). Values are WAVE strings whose resources are labels,
//! e.g. `#x-1` or `#borrow-x-1` (see `docs/replay-labels.md`).
//!
//! Every line names the task it runs in: `#task-N`, bound by its `Export` and consumed by its
//! `ExportRet`. Every import call gets a subtask, `#subtask-N`, bound by its `Call` and
//! consumed by its `Ret` or `Deliver`. Labels are names bound in the trace, never runtime
//! handle numbers, so a trace whose labels are renamed consistently replays the same.
use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The task the line runs in. `None` outside of any, e.g. when the host drops a resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The thread, when it is not the task's implicit thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(flatten)]
    pub event: Event,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The host calls an export: the line's task begins.
    Export { method: String, args: Vec<String> },
    /// The export returns: the line's task ends.
    ExportRet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ret: Option<String>,
        /// In record mode, how long the export took, in nanoseconds, with the imports it called.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<u64>,
    },
    /// The host drops a guest resource it holds: an own handle label, e.g. `#x-1`.
    HostDrop { handle: String },
    /// The guest calls an import. `method` is `None` for a call to another instance of the
    /// guest, which no WIT proxy sees.
    Call {
        subtask: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        method: Option<String>,
        #[serde(default)]
        args: Vec<String>,
    },
    /// The result of a call, at its call site.
    Ret {
        subtask: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ret: Option<String>,
        /// In record mode, how long the host took, in nanoseconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<u64>,
    },
    /// The guest drops a host resource it holds.
    GuestDrop { handle: String },
    /// An event the guest got from a wait, a poll or a callback: `source` returned `ret`.
    Deliver {
        source: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ret: Option<String>,
    },
    /// The guest waits: its turn ends.
    Wait {},
    /// The guest polls, and gets the event of `source`, if any. A hit is followed by its
    /// `Deliver`.
    Poll { source: Option<String> },
    /// The guest yields: its turn ends.
    Yield {},
    /// The guest runs again after a yield, or a callback with no event.
    Resume {},
}

impl Line {
    pub fn new(task: Option<String>, event: Event) -> Self {
        Line {
            task,
            thread: None,
            event,
        }
    }
}

/// Parses a trace, skipping lines that are not trace lines, e.g. a guest's own output.
pub fn parse(text: &str) -> Vec<Line> {
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// Prints a trace, one JSON line per entry.
pub fn print(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| format!("{}\n", json(line)))
        .collect()
}

pub fn json(line: &Line) -> String {
    serde_json::to_string(line).unwrap()
}

/// Names the tasks and subtasks of a synchronous guest, from the calls and returns the
/// generated components report, in order. Every export gets a new task and every import call
/// a new subtask. Calls nest: a return is the return of the innermost open call.
#[derive(Default)]
pub struct Recorder {
    tasks: u32,
    subtasks: u32,
    /// The open calls, innermost last: `(is_export, label)`.
    open: Vec<(bool, String)>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }
    fn task(&self) -> Option<String> {
        self.open
            .iter()
            .rev()
            .find(|(is_export, _)| *is_export)
            .map(|(_, label)| label.clone())
    }
    pub fn args(&mut self, method: Option<String>, args: Vec<String>, is_export: bool) -> Line {
        if is_export {
            self.tasks += 1;
            let task = format!("#task-{}", self.tasks);
            self.open.push((true, task.clone()));
            let method = method.expect("an export has a name");
            Line::new(Some(task), Event::Export { method, args })
        } else {
            self.subtasks += 1;
            let subtask = format!("#subtask-{}", self.subtasks);
            self.open.push((false, subtask.clone()));
            let event = Event::Call {
                subtask,
                method,
                args,
            };
            Line::new(self.task(), event)
        }
    }
    pub fn ret(&mut self, ret: Option<String>, is_export: bool, time: Option<u64>) -> Line {
        let (open_export, label) = self.open.pop().expect("a return without a call");
        assert_eq!(open_export, is_export, "a return of the wrong side");
        if is_export {
            Line::new(Some(label), Event::ExportRet { ret, time })
        } else {
            let event = Event::Ret {
                subtask: label,
                ret,
                time,
            };
            Line::new(self.task(), event)
        }
    }
    /// A drop by the host (`is_export`), outside of any task, or by the guest.
    pub fn drop(&mut self, handle: String, is_export: bool) -> Line {
        if is_export {
            Line::new(None, Event::HostDrop { handle })
        } else {
            Line::new(self.task(), Event::GuestDrop { handle })
        }
    }
}

/// The next export entry of a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportEvent {
    /// The host calls an export.
    Call { method: String, args: Vec<String> },
    /// The host drops a guest resource: the dropped handle label.
    Drop { handle: String },
}

/// What the host returns from an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRet {
    Ret(Option<String>),
    /// The guest called `wasi:cli/exit`, which doesn't return: the exit code.
    Exit(i32),
}

/// An open call of a replay: its label in the trace and its method.
struct Open {
    label: String,
    method: Option<String>,
    /// For `wasi:cli/exit`, the exit code: the call has no return.
    exit: Option<i32>,
}

/// The cursor of a synchronous guest's replay. It checks that every line runs in the task the
/// guest is in, and that every return is the return of the call the guest is in.
#[derive(Default)]
pub struct Replayer {
    trace: VecDeque<Line>,
    /// The open export, then the open import call, if any.
    task: Option<Open>,
    call: Option<Open>,
}

impl Replayer {
    pub fn new(text: &str) -> Self {
        Replayer {
            trace: parse(text).into(),
            ..Default::default()
        }
    }
    fn next(&mut self, expected: &str) -> Line {
        let line = self
            .trace
            .pop_front()
            .unwrap_or_else(|| panic!("the trace ended, the guest expected {expected}"));
        let task = self.task.as_ref().map(|open| &open.label);
        // An export starts its own task, and the host drops outside of one.
        if !matches!(line.event, Event::Export { .. } | Event::HostDrop { .. }) {
            assert_eq!(
                line.task.as_ref(),
                task,
                "the guest is in {}, but the trace has {line} in {}",
                task.map_or("no task", |t| t),
                line.task.as_deref().unwrap_or("no task"),
            );
        }
        line
    }
    /// Takes the next export entry; `None` at the end of the trace.
    pub fn replay_export(&mut self) -> Option<ExportEvent> {
        let line = self.trace.pop_front()?;
        match line.event {
            Event::Export { method, args } => {
                println!("export call: {}", display_call(&method, &args));
                let label = line.task.expect("an Export names its task");
                self.task = Some(Open {
                    label,
                    method: Some(method.clone()),
                    exit: None,
                });
                Some(ExportEvent::Call { method, args })
            }
            Event::HostDrop { handle } => {
                println!("export call: drop {handle}");
                Some(ExportEvent::Drop { handle })
            }
            _ => panic!("the trace has {line}, which the guest didn't do"),
        }
    }
    /// Takes the `ExportRet` of `method`, the open export.
    pub fn export_ret(&mut self, method: &str) -> Option<String> {
        let line = self.next(&format!("{method} to return"));
        let Event::ExportRet { ret, .. } = &line.event else {
            panic!("{method} returned, but the trace has {line}")
        };
        let task = self.task.take().expect("an export returned outside of one");
        assert_eq!(task.method.as_deref(), Some(method));
        println!("export ret: {line}");
        ret.clone()
    }
    /// Takes the `Call` of `method`.
    pub fn import_args(&mut self, method: &str) -> Vec<String> {
        let line = self.next(&format!("a call of {method}"));
        let Event::Call {
            subtask,
            method: m,
            args,
        } = line.event
        else {
            panic!("the guest called {method}, but the trace has {line}")
        };
        if let Some(m) = &m {
            assert_eq!(
                m, method,
                "the guest called {method}, but the trace has a call of {m}"
            );
        }
        println!("import call: {}", display_call(method, &args));
        let exit = method.starts_with("wasi:cli/exit").then(|| {
            // `exit: func(status: result)`, or `exit-with-code: func(status-code: u8)`.
            match args.first() {
                Some(arg) if arg.starts_with("err") => 1,
                Some(arg) => arg.parse::<i32>().unwrap_or(0),
                None => 0,
            }
        });
        self.call = Some(Open {
            label: subtask,
            method: Some(method.to_string()),
            exit,
        });
        args
    }
    /// Takes the `Ret` of the last `import_args`.
    pub fn import_ret(&mut self) -> ImportRet {
        let call = self.call.take().expect("import_ret without import_args");
        if let Some(code) = call.exit {
            return ImportRet::Exit(code);
        }
        let name = call.method.as_deref().unwrap_or("an import");
        let line = self.next(&format!("{name} to return"));
        let Event::Ret { subtask, ret, .. } = &line.event else {
            panic!("{name} returned, but the trace has {line}")
        };
        assert_eq!(
            subtask, &call.label,
            "{name} returned, but the trace has the return of {subtask}, not of {}",
            call.label
        );
        println!("import ret: {line}");
        ImportRet::Ret(ret.clone())
    }
    /// Takes the next `GuestDrop`, and returns its handle label.
    pub fn import_drop(&mut self) -> String {
        let line = self.next("a drop by the guest");
        let Event::GuestDrop { handle } = line.event else {
            panic!("the guest dropped a resource, but the trace has {line}")
        };
        println!("import call: drop {handle}");
        handle
    }
}

fn display_call(method: &str, args: &[String]) -> String {
    format!("{method}({})", args.join(", "))
}

/// As `proxy-component run` prints events, e.g. `m(1)` or `ok (1.459708ms)`.
impl std::fmt::Display for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ret = |f: &mut std::fmt::Formatter<'_>, ret: &Option<String>, time: &Option<u64>| {
            f.write_str(ret.as_deref().unwrap_or("()"))?;
            match time {
                Some(ns) => write!(f, " ({:?})", std::time::Duration::from_nanos(*ns)),
                None => Ok(()),
            }
        };
        match self {
            // As component-ui writes drops, e.g. `drop #x-1`
            Event::HostDrop { handle } | Event::GuestDrop { handle } => write!(f, "drop {handle}"),
            Event::Export { method, args } => f.write_str(&display_call(method, args)),
            Event::Call {
                subtask,
                method,
                args,
            } => write!(
                f,
                "{subtask} = {}",
                display_call(method.as_deref().unwrap_or("<internal>"), args)
            ),
            Event::ExportRet { ret: r, time } => ret(f, r, time),
            Event::Ret {
                subtask,
                ret: r,
                time,
            } => {
                write!(f, "{subtask} -> ")?;
                ret(f, r, time)
            }
            Event::Deliver { source, ret: r } => {
                write!(f, "deliver {source} -> ")?;
                ret(f, r, &None)
            }
            Event::Wait {} => f.write_str("wait"),
            Event::Poll { source } => write!(f, "poll -> {}", source.as_deref().unwrap_or("none")),
            Event::Yield {} => f.write_str("yield"),
            Event::Resume {} => f.write_str("resume"),
        }
    }
}

/// The event, prefixed by its task and thread, e.g. `#task-1: m(1)`.
impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(task) = &self.task {
            f.write_str(task)?;
            if let Some(thread) = &self.thread {
                write!(f, "/{thread}")?;
            }
            f.write_str(": ")?;
        }
        write!(f, "{}", self.event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_round_trip_in_the_documented_shape() {
        let text = r##"{"task":"#task-1","Export":{"method":"m.run","args":["1"]}}
{"task":"#task-1","Call":{"subtask":"#subtask-1","method":"m.get","args":["1"]}}
{"task":"#task-1","Ret":{"subtask":"#subtask-1","ret":"2"}}
{"task":"#task-1","Call":{"subtask":"#subtask-2","args":[]}}
{"task":"#task-1","Wait":{}}
{"task":"#task-2","thread":"#thread-1","Resume":{}}
{"task":"#task-1","Deliver":{"source":"#subtask-2","ret":"3"}}
{"task":"#task-1","Poll":{"source":null}}
{"task":"#task-1","Yield":{}}
{"task":"#task-1","ExportRet":{"ret":"4"}}
{"HostDrop":{"handle":"#x-1"}}
"##;
        let lines = parse(text);
        assert_eq!(lines.len(), 11);
        assert_eq!(
            lines[1].event,
            Event::Call {
                subtask: "#subtask-1".into(),
                method: Some("m.get".into()),
                args: vec!["1".into()],
            }
        );
        assert_eq!(lines[5].thread.as_deref(), Some("#thread-1"));
        assert_eq!(print(&lines), text);
    }

    /// Records a synchronous guest's calls, then replays them.
    fn recorded() -> String {
        let mut r = Recorder::new();
        let lines = [
            r.args(Some("run".into()), vec!["1".into()], true),
            r.args(Some("get".into()), vec![], false),
            r.ret(Some("2".into()), false, Some(5)),
            r.drop("#c-1".into(), false),
            r.ret(Some("3".into()), true, None),
            r.drop("#x-1".into(), true),
            r.args(Some("run".into()), vec!["2".into()], true),
            r.args(Some("get".into()), vec![], false),
            r.ret(None, false, None),
            r.ret(None, true, None),
        ];
        print(&lines)
    }

    #[test]
    fn a_recorded_trace_names_its_tasks_and_subtasks() {
        let text = recorded();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(
            lines[..6],
            [
                r##"{"task":"#task-1","Export":{"method":"run","args":["1"]}}"##,
                r##"{"task":"#task-1","Call":{"subtask":"#subtask-1","method":"get","args":[]}}"##,
                r##"{"task":"#task-1","Ret":{"subtask":"#subtask-1","ret":"2","time":5}}"##,
                r##"{"task":"#task-1","GuestDrop":{"handle":"#c-1"}}"##,
                r##"{"task":"#task-1","ExportRet":{"ret":"3"}}"##,
                r##"{"HostDrop":{"handle":"#x-1"}}"##,
            ]
        );
        assert!(lines[7].contains("#subtask-2"));
    }

    fn replay(text: &str) {
        let mut r = Replayer::new(text);
        while let Some(event) = r.replay_export() {
            match event {
                ExportEvent::Call { method, .. } => {
                    r.import_args("get");
                    r.import_ret();
                    if r.trace
                        .front()
                        .is_some_and(|l| matches!(l.event, Event::GuestDrop { .. }))
                    {
                        r.import_drop();
                    }
                    r.export_ret(&method);
                }
                ExportEvent::Drop { .. } => {}
            }
        }
    }

    #[test]
    fn a_recorded_trace_replays_with_renamed_labels() {
        let text = recorded();
        replay(&text);
        replay(&text.replace("#task-1", "#a").replace("#subtask-2", "#a"));
    }

    #[test]
    #[should_panic(expected = "the guest is in #task-2, but the trace has")]
    fn lines_run_in_the_open_task() {
        let text = recorded().replacen(
            r##"{"task":"#task-2","Call""##,
            r##"{"task":"#task-1","Call""##,
            1,
        );
        replay(&text);
    }

    #[test]
    #[should_panic(expected = "get returned, but the trace has the return of #subtask-9")]
    fn a_return_is_the_open_call_s() {
        replay(&recorded().replace(
            r##""Ret":{"subtask":"#subtask-2""##,
            r##""Ret":{"subtask":"#subtask-9""##,
        ));
    }

    #[test]
    fn exit_does_not_return() {
        let mut r = Replayer::new(
            r##"{"task":"#t","Export":{"method":"run","args":[]}}
{"task":"#t","Call":{"subtask":"#s","method":"wasi:cli/exit@0.2.6.exit","args":["err"]}}"##,
        );
        r.replay_export();
        r.import_args("wasi:cli/exit@0.2.6.exit");
        assert_eq!(r.import_ret(), ImportRet::Exit(1));
    }

    #[test]
    #[should_panic(expected = "the guest called b, but the trace has a call of a")]
    fn wrong_import() {
        let mut r = Replayer::new(r##"{"Call":{"subtask":"#s","method":"a","args":[]}}"##);
        r.import_args("b");
    }

    #[test]
    #[should_panic(expected = "f returned, but the trace has")]
    fn missing_export_ret() {
        let mut r = Replayer::new(
            r##"{"task":"#t","Export":{"method":"f","args":[]}}
{"task":"#t","Call":{"subtask":"#s","method":"a","args":[]}}"##,
        );
        r.replay_export();
        r.export_ret("f");
    }

    #[test]
    fn non_trace_lines_are_skipped() {
        let lines = parse("export call: m.run(1)\n{\"task\":\"#task-1\",\"Wait\":{}}\n");
        assert_eq!(lines, [Line::new(Some("#task-1".into()), Event::Wait {})]);
    }
}
