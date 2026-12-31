//! The trace: JSON Lines, one observation per line, in guest observation order (see
//! `docs/p3-thin-abi.md`, "Trace format"). Values are WAVE strings whose resources are labels,
//! e.g. `#x-1` or `#borrow-x-1` (see `docs/replay-labels.md`).
//!
//! A guest's line names the task or thread it runs in, and a host's the object it acts on (see
//! [`Line`]). A task, `#task-N`, is bound by its `Export`. An import call gets a subtask,
//! `#subtask-N`, bound by its `Call` and consumed by the line that gives the guest its result:
//! its `Ret`, the event of a wait, a poll or a callback, or its `SubtaskCancel`. Labels are names
//! bound in the trace, never runtime handle numbers, so a trace whose labels are renamed
//! consistently replays the same.

use serde::{Deserialize, Serialize};

// The runtime that only passes lines around needs neither analysis nor replay.
#[cfg(feature = "logic")]
mod analysis;
#[cfg(feature = "logic")]
mod cursor;
mod display;
mod semantics;
#[cfg(feature = "logic")]
pub use analysis::{Dependencies, analyze, predecessors};
#[cfg(feature = "logic")]
pub use cursor::Cursor;
pub use semantics::End;
#[cfg(all(test, feature = "logic"))]
mod samples;

/// A line: whose it is, the host's (on an object) or the guest's (in a task), the ends it
/// meets, and its event, whose key is at the top level, e.g.
/// `{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}` or
/// `{"side":{"Guest":"#task-1"},"ThreadYield":null}`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    /// Typed handoffs, or candidate host ends on a guest operation with a
    /// raw handle. See [`Line::pairs`] for ordering and [`Line::pair_end`] for identity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    /// Logical waitable set, independent of handle allocation and reuse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    #[serde(flatten)]
    pub event: Event,
    /// In a record, when the line was written, in nanoseconds on a monotonic clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// In a record, how much of the time since the line before was the recorder's own work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overhead: Option<u64>,
    /// In a record's line that gives the guest the result of an import outside the call,
    /// or from a synchronous call that may block, when the host was called, on the same clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called_at: Option<u64>,
    /// With `called_at`, when the host returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returned_at: Option<u64>,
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
    Call, CallbackCode, CancelReturn, CopyResult, CopyReturn, Effect, Event, ExportCall, ExportRet,
    GuestCancel, GuestCopy, GuestCopyStart, HostDone, HostRead, HostWrite, Ready, Ret, Returned,
    Side, StreamCopy, SubtaskCancel, WaitableEvent,
};

impl Event {
    /// The event a wait, a poll or a callback delivered to the guest, if this is one that did.
    pub fn ready(&self) -> Option<&Ready> {
        match self {
            Event::WaitableSetWaitRet(ready)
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
            effects: vec![],
            set: None,
            event,
            at: None,
            overhead: None,
            called_at: None,
            returned_at: None,
        }
    }

    /// A host's line on `object`, e.g. `#stream-1`, or the task whose `ExportRet` it saw.
    pub fn host(object: impl Into<String>, event: Event) -> Self {
        Line {
            side: Side::Host(object.into()),
            effects: vec![],
            set: None,
            event,
            at: None,
            overhead: None,
            called_at: None,
            returned_at: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_round_trip_in_the_documented_shape() {
        let text = r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.run","args":["1"]}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-1","method":"m.get","args":["1"]}}
{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-1","ret":"2"},"at":7,"overhead":2}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-2","method":null,"args":[]}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#thread-1"},"ThreadYield":null}
{"side":{"Guest":"#task-1"},"Callback":{"source":"#subtask-2","event":{"Subtask":{"ret":"3"}}},"at":9,"called_at":2,"returned_at":5}
{"side":{"Guest":"#task-1"},"WaitableSetPoll":null}
{"side":{"Guest":"#task-1"},"ThreadYield":null}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"4"}}
{"side":{"Guest":"#task-2"},"HostDrop":"#x-1"}
{"side":{"Guest":"#task-1"},"WaitableSetWaitRet":{"source":"@0:3","event":{"StreamRead":{"count":2,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"WaitableSetPoll":{"source":"@0:4","event":{"FutureWrite":"Dropped"}}}
{"side":{"Host":"#stream-1"},"HostWrite":{"items":"[1, 2]"}}
{"side":{"Host":"#stream-2"},"HostRead":{"capacity":64}}
{"side":{"Host":"#stream-2"},"HostDone":{"count":2,"items":"[1, 2]","result":"Dropped"}}
{"side":{"Host":"#stream-2"},"HostReadableDrop":null}
{"side":{"Guest":"#task-1"},"effects":[{"Writable":"#stream-1"},{"Writable":"#stream-3"}],"Read":{"end":"@0:3","len":64,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"Write":{"end":"@0:4","len":null,"result":{"Copied":{"count":0,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"CancelRead":{"end":"@0:3","result":{"Copied":{"count":2,"result":"Cancelled"}}}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-3","result":"Blocked"}}
{"side":{"Guest":"#task-1"},"WaitableSetWaitRet":{"source":"#subtask-3","event":"SubtaskCancelled"}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-4","result":{"Returned":{"ret":"5"}}}}
{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-5","result":"CancelledBeforeReturned"}}
"##;
        let lines = parse(text);
        assert_eq!(lines.len(), 24);
        assert_eq!(lines[9].host_object(), Some("#task-1"));
        assert_eq!(lines[10].thread(), Some("#task-2"));
        assert_eq!(lines[16].event, Event::HostReadableDrop);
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
        assert_eq!(
            lines[17].effects,
            [
                Effect::Writable("#stream-1".into()),
                Effect::Writable("#stream-3".into())
            ]
        );
        assert!(lines[15].effects.is_empty());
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
