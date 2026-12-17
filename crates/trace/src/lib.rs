//! The trace: JSON Lines, one observation per line, in guest observation order (see
//! `docs/p3-thin-abi.md`, "Trace format"). Values are WAVE strings whose resources are labels,
//! e.g. `#x-1` or `#borrow-x-1` (see `docs/replay-labels.md`).
//!
//! Every line names the task it runs in: `#task-N`, bound by its `Export` and consumed by its
//! `ExportRet`. Every import call gets a subtask, `#subtask-N`, bound by its `Call` and
//! consumed by its `Ret` or `Deliver`. Labels are names bound in the trace, never runtime
//! handle numbers, so a trace whose labels are renamed consistently replays the same.

use serde::{Deserialize, Serialize};

/// A replay's cursor: only the recorder, which holds the trace, needs it. A crate that only
/// passes lines around, like the proxy runtime, leaves it out.
#[cfg(feature = "logic")]
mod cursor;
#[cfg(feature = "logic")]
pub use cursor::Cursor;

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

mod bindings {
    wit_bindgen::generate!({
        path: ["wit/util.wit", "wit/recorder.wit"],
        world: "proxy:recorder/trace",
        additional_derives: [serde::Serialize, serde::Deserialize, PartialEq, Eq],
        // No function of the world uses them.
        generate_unused_types: true,
        // Its JSON is flat, e.g. `{"task":"#task-1","Wait":null}`.
        with: { "proxy:recorder/types@0.1.0/line": crate::Line },
    });
}

/// The types of `proxy:recorder/types`, for the `with` of the other bindings of it, e.g.
/// `"proxy:recorder/types@0.1.0": trace::types`.
pub mod types {
    pub use crate::Line;
    pub use crate::bindings::proxy::recorder::types::*;
}
pub use types::{Call, Deliver, Event, ExportCall, ExportRet, Ret, Step};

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
            Event::HostDrop(handle) | Event::GuestDrop(handle) => write!(f, "drop {handle}"),
            Event::Export(ExportCall { method, args }) => f.write_str(&display_call(method, args)),
            Event::Call(Call {
                subtask,
                method,
                args,
            }) => write!(
                f,
                "{subtask} = {}",
                display_call(method.as_deref().unwrap_or("<internal>"), args)
            ),
            Event::ExportRet(ExportRet { ret: r, time }) => ret(f, r, time),
            Event::Ret(Ret {
                subtask,
                ret: r,
                time,
            }) => {
                write!(f, "{subtask} -> ")?;
                ret(f, r, time)
            }
            Event::Deliver(Deliver { source, ret: r }) => {
                write!(f, "deliver {source} -> ")?;
                ret(f, r, &None)
            }
            Event::Wait => f.write_str("wait"),
            Event::Poll(source) => write!(f, "poll -> {}", source.as_deref().unwrap_or("none")),
            Event::Yield => f.write_str("yield"),
            Event::Resume => f.write_str("resume"),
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
{"task":"#task-1","Ret":{"subtask":"#subtask-1","ret":"2","time":7}}
{"task":"#task-1","Call":{"subtask":"#subtask-2","method":null,"args":[]}}
{"task":"#task-1","Wait":null}
{"task":"#task-2","thread":"#thread-1","Resume":null}
{"task":"#task-1","Deliver":{"source":"#subtask-2","ret":"3"}}
{"task":"#task-1","Poll":null}
{"task":"#task-1","Poll":"#subtask-2"}
{"task":"#task-1","Yield":null}
{"task":"#task-1","ExportRet":{"ret":"4","time":null}}
{"HostDrop":"#x-1"}
"##;
        let lines = parse(text);
        assert_eq!(lines.len(), 12);
        assert_eq!(
            lines[1].event,
            Event::Call(Call {
                subtask: "#subtask-1".into(),
                method: Some("m.get".into()),
                args: vec!["1".into()],
            })
        );
        assert_eq!(lines[5].thread.as_deref(), Some("#thread-1"));
        assert_eq!(print(&lines), text);
    }

    #[test]
    fn a_missing_option_is_none() {
        let lines = parse(r##"{"task":"#task-1","Ret":{"subtask":"#subtask-1"}}"##);
        assert_eq!(
            lines[0].event,
            Event::Ret(Ret {
                subtask: "#subtask-1".into(),
                ret: None,
                time: None,
            })
        );
    }

    #[test]
    fn non_trace_lines_are_skipped() {
        let lines = parse("export call: m.run(1)\n{\"task\":\"#task-1\",\"Wait\":null}\n");
        assert_eq!(lines, [Line::new(Some("#task-1".into()), Event::Wait)]);
    }
}
