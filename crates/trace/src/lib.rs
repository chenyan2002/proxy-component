//! The trace: JSON Lines, one observation per line, in guest observation order (see
//! `docs/p3-thin-abi.md`, "Trace format"). Values are WAVE strings whose resources are labels,
//! e.g. `#x-1` or `#borrow-x-1` (see `docs/replay-labels.md`).
//!
//! Every line names the task it runs in: `#task-N`, bound by its `Export` and consumed by its
//! `ExportRet`. Every import call gets a subtask, `#subtask-N`, bound by its `Call` and
//! consumed by its `Ret`, or by its `Ready` if the guest gets its result by an event. Labels are names bound in the trace, never runtime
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
    /// The streams and futures whose host's end the line meets, e.g. `#stream-1`: what a
    /// guest's handle can be. Left out when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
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
        with: {
            "proxy:recorder/types@0.1.0/line": crate::Line,
        },
    });
}

/// The types of `proxy:recorder/types`, for the `with` of the other bindings of it, e.g.
/// `"proxy:recorder/types@0.1.0": trace::types`.
pub mod types {
    pub use crate::Line;
    pub use crate::bindings::proxy::recorder::types::*;
}
pub use types::{
    Call, CopyResult, Event, ExportCall, ExportRet, GuestCancel, GuestCopy, HostDone, HostRead,
    HostWrite, Ready, Ret, Returned, Step, StreamCopy, WaitableEvent,
};

impl Line {
    pub fn new(task: Option<String>, event: Event) -> Self {
        Line {
            task,
            thread: None,
            with: vec![],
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
        let copy_result = |f: &mut std::fmt::Formatter<'_>, result: &CopyResult| match result {
            CopyResult::Completed => Ok(()),
            CopyResult::Dropped => f.write_str(", dropped"),
            CopyResult::Cancelled => f.write_str(", cancelled"),
        };
        // What the guest's own copy or cancel returned.
        let outcome = |f: &mut std::fmt::Formatter<'_>, result: &Option<StreamCopy>| match result {
            None => f.write_str(" -> blocked"),
            Some(StreamCopy { count, result }) => {
                write!(f, " -> {count}")?;
                copy_result(f, result)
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
            Event::Wait => f.write_str("wait"),
            Event::Poll(source) => write!(f, "poll -> {}", source.as_deref().unwrap_or("none")),
            Event::Yield => f.write_str("yield"),
            Event::Resume => f.write_str("resume"),
            Event::Ready(Ready { source, event }) => {
                write!(f, "ready {source}: ")?;
                let (op, count, result) = match event {
                    WaitableEvent::Subtask(Returned { ret: r, time }) => {
                        f.write_str("-> ")?;
                        return ret(f, r, time);
                    }
                    WaitableEvent::StreamRead(StreamCopy { count, result }) => {
                        ("read", Some(count), result)
                    }
                    WaitableEvent::StreamWrite(StreamCopy { count, result }) => {
                        ("write", Some(count), result)
                    }
                    WaitableEvent::FutureRead(result) => ("read", None, result),
                    WaitableEvent::FutureWrite(result) => ("write", None, result),
                };
                f.write_str(op)?;
                if let Some(count) = count {
                    write!(f, " {count}")?;
                }
                copy_result(f, result)
            }
            Event::Read(copy) | Event::Write(copy) => {
                let op = if matches!(self, Event::Read(_)) { "read" } else { "write" };
                write!(f, "{} {op}", copy.end)?;
                if let Some(len) = copy.len {
                    write!(f, " {len}")?;
                }
                outcome(f, &copy.result)
            }
            Event::CancelRead(GuestCancel { end, result })
            | Event::CancelWrite(GuestCancel { end, result }) => {
                let op = match self {
                    Event::CancelRead(_) => "cancel-read",
                    _ => "cancel-write",
                };
                write!(f, "{end} {op}")?;
                outcome(f, result)
            }
            Event::HostWrite(HostWrite { end, items }) => write!(f, "{end} <- write {items}"),
            Event::HostRead(HostRead { end, capacity }) => write!(f, "{end} <- read {capacity}"),
            Event::HostDone(HostDone {
                end,
                count,
                items,
                result,
            }) => {
                write!(
                    f,
                    "{end} <- done {}",
                    items.as_deref().unwrap_or(&count.to_string())
                )?;
                copy_result(f, result)
            }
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
{"task":"#task-1","Ready":{"source":"#subtask-2","event":{"Subtask":{"ret":"3","time":5}}}}
{"task":"#task-1","Poll":null}
{"task":"#task-1","Poll":"#subtask-2"}
{"task":"#task-1","Yield":null}
{"task":"#task-1","ExportRet":{"ret":"4","time":null}}
{"HostDrop":"#x-1"}
{"task":"#task-1","Ready":{"source":"@0:3","event":{"StreamRead":{"count":2,"result":"Completed"}}}}
{"task":"#task-1","Ready":{"source":"@0:4","event":{"FutureWrite":"Dropped"}}}
{"HostWrite":{"end":"#stream-1","items":"[1, 2]"}}
{"HostRead":{"end":"#stream-2","capacity":64}}
{"HostDone":{"end":"#stream-2","count":2,"items":"[1, 2]","result":"Dropped"}}
{"task":"#task-1","with":["#stream-1","#stream-3"],"Read":{"end":"@0:3","len":64,"result":null}}
{"task":"#task-1","Write":{"end":"@0:4","len":null,"result":{"count":0,"result":"Completed"}}}
{"task":"#task-1","CancelRead":{"end":"@0:3","result":{"count":2,"result":"Cancelled"}}}
"##;
        let lines = parse(text);
        assert_eq!(lines.len(), 20);
        assert_eq!(
            lines[1].event,
            Event::Call(Call {
                subtask: "#subtask-1".into(),
                method: Some("m.get".into()),
                args: vec!["1".into()],
            })
        );
        assert_eq!(lines[5].thread.as_deref(), Some("#thread-1"));
        assert_eq!(lines[17].with, ["#stream-1", "#stream-3"]);
        assert!(lines[16].with.is_empty());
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
