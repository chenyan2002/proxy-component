//! The canonical ABI as the hooks see it: the sites, and the codes and packed results in the
//! core values they get.
use crate::{Error, fail};
use gamma::Slot;
use trace::{CopyResult, CopyReturn, Event, StreamCopy, WaitableEvent};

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
    TaskReturn,
    Wait,
    Poll,
    SetNew,
    Join,
    SetDrop,
    SubtaskDrop,
    Drop {
        stream: bool,
        write: bool,
    },
    /// `thread.yield` and the other built-ins that yield and come back.
    Yield,
    /// `subtask.cancel`, async or not.
    SubtaskCancel,
    /// `{stream,future}.{read,write}`, async or not: the guest's own copy on its end.
    Copy {
        sync: bool,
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
    /// The line that the op writes when it returns, for the ops that may block and for the
    /// callback: what an error calls the op, and whether an event is the line's.
    pub(crate) fn line(&self) -> (&'static str, fn(&Event) -> bool) {
        match self {
            Op::Wait => ("waitable-set.wait", |e| {
                matches!(e, Event::WaitableSetWaitRet(_))
            }),
            Op::Yield => ("thread.yield", |e| matches!(e, Event::ThreadYield)),
            Op::SubtaskCancel => ("subtask.cancel", |e| matches!(e, Event::SubtaskCancel(_))),
            Op::Copy { write: true, .. } => ("a write", |e| matches!(e, Event::Write(_))),
            Op::Copy { write: false, .. } => ("a read", |e| matches!(e, Event::Read(_))),
            Op::Cancel { write: true, .. } => ("a cancel of a write", |e| {
                matches!(e, Event::CancelWrite(_))
            }),
            Op::Cancel { write: false, .. } => {
                ("a cancel of a read", |e| matches!(e, Event::CancelRead(_)))
            }
            Op::Callback => ("the callback", |e| matches!(e, Event::Callback(_))),
            op => unreachable!("{op:?} doesn't block"),
        }
    }

    /// The op of a site, by its `HookSite::op` name.
    pub fn of(name: &str) -> Op {
        match name {
            "lift" => Op::Lift,
            "callback" => Op::Callback,
            "lower" => Op::Lower,
            "lower-sync" => Op::LowerSync,
            "task.return" => Op::TaskReturn,
            "subtask.drop" => Op::SubtaskDrop,
            "waitable-set.new" => Op::SetNew,
            "waitable.join" => Op::Join,
            "waitable-set.drop" => Op::SetDrop,
            "stream.drop-readable"
            | "stream.drop-writable"
            | "future.drop-readable"
            | "future.drop-writable" => Op::Drop {
                stream: name.starts_with("stream"),
                write: name.ends_with("writable"),
            },
            "waitable-set.wait" => Op::Wait,
            "waitable-set.poll" => Op::Poll,
            "thread.yield" | "thread.yield-then-resume" | "thread.yield-then-promote" => Op::Yield,
            "subtask.cancel" => Op::SubtaskCancel,
            "stream.read" | "stream.write" | "future.read" | "future.write"
            | "stream.read-sync" | "stream.write-sync" | "future.read-sync"
            | "future.write-sync" => Op::Copy {
                sync: name.ends_with("-sync"),
                write: name.contains(".write"),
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

/// Callback codes, in the low 4 bits of a lift's or callback's result.
pub(crate) const EXIT: u64 = 0;
pub(crate) const YIELD: u64 = 1;
pub(crate) const WAIT: u64 = 2;
/// Event codes.
pub(crate) const EVENT_NONE: u32 = 0;
pub(crate) const EVENT_SUBTASK: u32 = 1;
pub(crate) const EVENT_STREAM_READ: u32 = 2;
pub(crate) const EVENT_STREAM_WRITE: u32 = 3;
pub(crate) const EVENT_FUTURE_READ: u32 = 4;
pub(crate) const EVENT_FUTURE_WRITE: u32 = 5;
/// What an async copy or cancel returns when it doesn't complete at once.
pub(crate) const BLOCKED: u64 = 0xffff_ffff;
/// Subtask states, in the low 4 bits of an async lowering's result and in a subtask event.
pub(crate) const STARTED: u32 = 1;
pub(crate) const RETURNED: u32 = 2;
/// The states a cancelled subtask ends in: before its callee started, and before it returned.
pub(crate) const CANCELLED_BEFORE_STARTED: u32 = 3;
pub(crate) const CANCELLED_BEFORE_RETURNED: u32 = 4;

/// The guest got a stream or future event `code` on its end `index`: a copy ended with the
/// packed result `packed`. The end is named by the guest's handle, as no hook sees an end
/// cross (see [`end_name`]). Its relay's lines say what the other side did.
pub(crate) fn copy_event(code: u32, packed: u32) -> Result<WaitableEvent, Error> {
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

/// How the trace names the guest's end at handle `index` of `slot`'s instance:
/// `@instance:handle`. A stand-in for the end's label until the guest can name its pair
/// (`docs/p3-thin-abi.md`, "Pair identity"): no hook sees an end cross, so Γ can't bind the
/// guest's handle to the relay's label.
pub(crate) fn end_name(slot: Slot, index: u32) -> String {
    format!("@{}:{index}", slot.instance)
}

/// What a copy or cancel returned: `None` if BLOCKED, and else its count and copy result.
pub(crate) fn copy_outcome(result: u64) -> Result<CopyReturn, Error> {
    match result {
        BLOCKED => Ok(CopyReturn::Blocked),
        packed => stream_copy(packed as u32).map(CopyReturn::Copied),
    }
}

/// A completed copy's packed result: the count in the high bits, the copy result in the low 4.
pub(crate) fn stream_copy(packed: u32) -> Result<StreamCopy, Error> {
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
