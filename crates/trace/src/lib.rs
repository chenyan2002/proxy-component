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

/// A line: whose it is, the host's (on an object) or the guest's (in a task), the ends it
/// meets, and its event, whose key is at the top level, e.g.
/// `{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}` or
/// `{"side":{"Guest":"#task-1"},"ThreadYield":null}`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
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
        // Its event's key is at the top level, e.g. `{"side":…,"ThreadYield":null}`.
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
    Call, CallbackCode, CancelReturn, CopyResult, CopyReturn, Event, ExportCall, ExportRet,
    GuestCancel, GuestCopy, HostDone, HostRead, HostWrite, Ready, Ret, Returned, Side, StreamCopy,
    SubtaskCancel, WaitableEvent,
};

impl Event {
    /// The event a wait, a poll or a callback delivered to the guest, if this is one that did.
    pub fn ready(&self) -> Option<&Ready> {
        match self {
            Event::WaitableSetWait(ready)
            | Event::WaitableSetPoll(Some(ready))
            | Event::Callback(Some(ready)) => Some(ready),
            _ => None,
        }
    }

    pub fn ready_mut(&mut self) -> Option<&mut Ready> {
        match self {
            Event::WaitableSetWait(ready)
            | Event::WaitableSetPoll(Some(ready))
            | Event::Callback(Some(ready)) => Some(ready),
            _ => None,
        }
    }
}

impl Line {
    /// A guest's line on `thread`: a task's label for its implicit thread, e.g. `#task-1`, or a
    /// spawned thread's.
    pub fn guest(thread: impl Into<String>, event: Event) -> Self {
        Line {
            side: Side::Guest(thread.into()),
            with: vec![],
            event,
        }
    }

    /// A host's line on `object`, e.g. `#stream-1`, or the task whose `ExportRet` it saw.
    pub fn host(object: impl Into<String>, event: Event) -> Self {
        Line {
            side: Side::Host(object.into()),
            with: vec![],
            event,
        }
    }

    /// The object of a host's line.
    pub fn host_object(&self) -> Option<&str> {
        match &self.side {
            Side::Host(object) => Some(object),
            Side::Guest(_) => None,
        }
    }

    /// The thread of a guest's line: a task's label for its implicit thread.
    pub fn thread(&self) -> Option<&str> {
        match &self.side {
            Side::Guest(thread) => Some(thread),
            Side::Host(_) => None,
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
/// A result and its time, e.g. `ok (1.459708ms)`.
fn ret(
    f: &mut std::fmt::Formatter<'_>,
    ret: &Option<String>,
    time: &Option<u64>,
) -> std::fmt::Result {
    f.write_str(ret.as_deref().unwrap_or("()"))?;
    match time {
        Some(ns) => write!(f, " ({:?})", std::time::Duration::from_nanos(*ns)),
        None => Ok(()),
    }
}

fn copy_result(f: &mut std::fmt::Formatter<'_>, result: &CopyResult) -> std::fmt::Result {
    match result {
        CopyResult::Completed => Ok(()),
        CopyResult::Dropped => f.write_str(", dropped"),
        CopyResult::Cancelled => f.write_str(", cancelled"),
    }
}

/// An event the guest got, e.g. `#subtask-1 -> 3` or `@0:3 read 2, dropped`.
fn display_ready(f: &mut std::fmt::Formatter<'_>, ready: &Ready) -> std::fmt::Result {
    write!(f, "{} ", ready.source)?;
    let (op, count, result) = match &ready.event {
        WaitableEvent::Subtask(Returned { ret: r, time }) => {
            f.write_str("-> ")?;
            return ret(f, r, time);
        }
        WaitableEvent::SubtaskCancelled => return f.write_str("cancelled"),
        WaitableEvent::StreamRead(StreamCopy { count, result }) => ("read", Some(count), result),
        WaitableEvent::StreamWrite(StreamCopy { count, result }) => ("write", Some(count), result),
        WaitableEvent::FutureRead(result) => ("read", None, result),
        WaitableEvent::FutureWrite(result) => ("write", None, result),
    };
    f.write_str(op)?;
    if let Some(count) = count {
        write!(f, " {count}")?;
    }
    copy_result(f, result)
}

impl std::fmt::Display for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // What the guest's own copy or cancel returned.
        let outcome = |f: &mut std::fmt::Formatter<'_>, result: &CopyReturn| match result {
            CopyReturn::Blocked => f.write_str(" -> blocked"),
            CopyReturn::Copied(StreamCopy { count, result }) => {
                write!(f, " -> {count}")?;
                copy_result(f, result)
            }
        };
        match self {
            // As component-ui writes drops, e.g. `drop #x-1`
            Event::HostDrop(Some(handle)) | Event::GuestDrop(handle) => write!(f, "drop {handle}"),
            Event::HostDrop(None) => f.write_str("drop"),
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
            // The built-ins, by their canonical names, e.g. `waitable-set.wait -> #subtask-1 -> 3`.
            Event::WaitableSetWait(ready) => {
                f.write_str("waitable-set.wait -> ")?;
                display_ready(f, ready)
            }
            Event::WaitableSetPoll(ready) => {
                f.write_str("waitable-set.poll -> ")?;
                match ready {
                    Some(ready) => display_ready(f, ready),
                    None => f.write_str("none"),
                }
            }
            Event::Callback(Some(ready)) => {
                f.write_str("callback ")?;
                display_ready(f, ready)
            }
            // A callback with no event: the task runs again after it yielded.
            Event::Callback(None) => f.write_str("resume"),
            Event::ThreadYield => f.write_str("thread.yield"),
            Event::CallbackCode(code) => write!(f, "-> {code:?}"),
            // A stream's copy has its length, a future's none.
            Event::Read(copy) | Event::Write(copy) => {
                let kind = if copy.len.is_some() {
                    "stream"
                } else {
                    "future"
                };
                let op = if matches!(self, Event::Read(_)) {
                    "read"
                } else {
                    "write"
                };
                write!(f, "{kind}.{op} {}", copy.end)?;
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
                write!(f, "{op} {end}")?;
                outcome(f, result)
            }
            Event::SubtaskCancel(SubtaskCancel { subtask, result }) => {
                write!(f, "subtask.cancel {subtask} -> ")?;
                match result {
                    CancelReturn::Blocked => f.write_str("blocked"),
                    CancelReturn::Returned(Returned { ret: r, time }) => ret(f, r, time),
                    CancelReturn::CancelledBeforeStarted => f.write_str("cancelled before started"),
                    CancelReturn::CancelledBeforeReturned => {
                        f.write_str("cancelled before returned")
                    }
                }
            }
            Event::HostWrite(HostWrite { items }) => write!(f, "write {items}"),
            Event::HostRead(HostRead { capacity }) => write!(f, "read {capacity}"),
            Event::HostDone(HostDone {
                count,
                items,
                result,
            }) => {
                write!(f, "done {}", items.as_deref().unwrap_or(&count.to_string()))?;
                copy_result(f, result)
            }
        }
    }
}

/// The event, prefixed by its thread, e.g. `#task-1: m(1)`, or by the host's object, e.g.
/// `host #stream-1: read 64`.
impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.side {
            Side::Host(object) => write!(f, "host {object}: {}", self.event),
            Side::Guest(thread) => write!(f, "{thread}: {}", self.event),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_round_trip_in_the_documented_shape() {
        let text = r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.run","args":["1"]}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-1","method":"m.get","args":["1"]}}
{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-1","ret":"2","time":7}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-2","method":null,"args":[]}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#thread-1"},"ThreadYield":null}
{"side":{"Guest":"#task-1"},"Callback":{"source":"#subtask-2","event":{"Subtask":{"ret":"3","time":5}}}}
{"side":{"Guest":"#task-1"},"WaitableSetPoll":null}
{"side":{"Guest":"#task-1"},"ThreadYield":null}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"4","time":null}}
{"side":{"Guest":"#task-2"},"HostDrop":"#x-1"}
{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"@0:3","event":{"StreamRead":{"count":2,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"WaitableSetPoll":{"source":"@0:4","event":{"FutureWrite":"Dropped"}}}
{"side":{"Host":"#stream-1"},"HostWrite":{"items":"[1, 2]"}}
{"side":{"Host":"#stream-2"},"HostRead":{"capacity":64}}
{"side":{"Host":"#stream-2"},"HostDone":{"count":2,"items":"[1, 2]","result":"Dropped"}}
{"side":{"Host":"#stream-2"},"HostDrop":null}
{"side":{"Guest":"#task-1"},"with":["#stream-1","#stream-3"],"Read":{"end":"@0:3","len":64,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"Write":{"end":"@0:4","len":null,"result":{"Copied":{"count":0,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"CancelRead":{"end":"@0:3","result":{"Copied":{"count":2,"result":"Cancelled"}}}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-3","result":"Blocked"}}
{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"#subtask-3","event":"SubtaskCancelled"}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-4","result":{"Returned":{"ret":"5","time":6}}}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-5","result":"CancelledBeforeReturned"}}
"##;
        let lines = parse(text);
        assert_eq!(lines.len(), 24);
        assert_eq!(lines[9].host_object(), Some("#task-1"));
        assert_eq!(lines[10].thread(), Some("#task-2"));
        assert_eq!(lines[16].event, Event::HostDrop(None));
        assert_eq!(lines[4].event, Event::CallbackCode(CallbackCode::Wait));
        assert_eq!(lines[6].event.ready().unwrap().source, "#subtask-2");
        assert_eq!(
            lines[1].event,
            Event::Call(Call {
                subtask: "#subtask-1".into(),
                method: Some("m.get".into()),
                args: vec!["1".into()],
            })
        );
        assert_eq!(lines[5].side, Side::Guest("#thread-1".into()));
        assert_eq!(lines[17].with, ["#stream-1", "#stream-3"]);
        assert!(lines[15].with.is_empty());
        assert_eq!(print(&lines), text);
    }

    #[test]
    fn a_missing_option_is_none() {
        let lines = parse(r##"{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-1"}}"##);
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
    fn a_line_has_a_side() {
        assert_eq!(parse(r##"{"ThreadYield":null}"##), []);
    }

    #[test]
    fn non_trace_lines_are_skipped() {
        let lines = parse(concat!(
            "export call: m.run(1)\n",
            r##"{"side":{"Guest":"#task-1"},"ThreadYield":null}"##,
        ));
        assert_eq!(lines, [Line::guest("#task-1", Event::ThreadYield)]);
    }
}
