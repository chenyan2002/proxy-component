//! How a line reads for a person, e.g. in an error.
use crate::*;
use std::fmt;

fn display_call(method: &str, args: &[String]) -> String {
    format!("{method}({})", args.join(", "))
}

fn ret(f: &mut fmt::Formatter<'_>, ret: &Option<String>) -> fmt::Result {
    f.write_str(ret.as_deref().unwrap_or("()"))
}

fn copy_result(f: &mut fmt::Formatter<'_>, result: &CopyResult) -> fmt::Result {
    match result {
        CopyResult::Completed => Ok(()),
        CopyResult::Dropped => f.write_str(", dropped"),
        CopyResult::Cancelled => f.write_str(", cancelled"),
    }
}

/// An event the guest got, e.g. `#subtask-1 -> 3` or `@0:3 read 2, dropped`.
fn display_ready(f: &mut fmt::Formatter<'_>, ready: &Ready) -> fmt::Result {
    write!(f, "{} ", ready.source)?;
    let (op, count, result) = match &ready.event {
        WaitableEvent::Subtask(Returned { ret: r }) => {
            f.write_str("-> ")?;
            return ret(f, r);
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

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // What the guest's own copy or cancel returned.
        let outcome = |f: &mut fmt::Formatter<'_>, result: &CopyReturn| match result {
            CopyReturn::Blocked => f.write_str(" -> blocked"),
            CopyReturn::Copied(StreamCopy { count, result }) => {
                write!(f, " -> {count}")?;
                copy_result(f, result)
            }
        };
        match self {
            // As component-ui writes drops, e.g. `drop #x-1`
            Event::HostDrop(handle) | Event::GuestDrop(handle) => write!(f, "drop {handle}"),
            Event::GuestReadableDrop(end) => write!(f, "drop reader {end}"),
            Event::GuestWritableDrop(end) => write!(f, "drop writer {end}"),
            Event::WaitableSetNew => f.write_str("waitable-set.new"),
            Event::WaitableSetDrop => f.write_str("waitable-set.drop"),
            Event::WaitableJoin(member) => write!(f, "waitable.join {member}"),
            Event::HostReadableDrop => f.write_str("drop reader"),
            Event::HostWritableDrop => f.write_str("drop writer"),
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
            Event::ExportRet(ExportRet { ret: r }) => ret(f, r),
            Event::Ret(Ret { subtask, ret: r }) => {
                write!(f, "{subtask} -> ")?;
                ret(f, r)
            }
            // The built-ins, by their canonical names, e.g. `waitable-set.wait -> #subtask-1 -> 3`.
            Event::WaitableSetWaitStart => f.write_str("waitable-set.wait"),
            Event::WaitableSetWaitRet(ready) => {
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
            Event::TaskReturn => f.write_str("task.return"),
            Event::ThreadYieldStart => f.write_str("thread.yield start"),
            Event::ThreadYield => f.write_str("thread.yield"),
            Event::CallbackCode(code) => write!(f, "-> {code:?}"),
            // A stream's copy has its length, a future's none.
            Event::ReadStart(GuestCopyStart { end, len })
            | Event::WriteStart(GuestCopyStart { end, len })
            | Event::Read(GuestCopy { end, len, .. })
            | Event::Write(GuestCopy { end, len, .. }) => {
                let kind = if len.is_some() { "stream" } else { "future" };
                let op = if matches!(self, Event::ReadStart(_) | Event::Read(_)) {
                    "read"
                } else {
                    "write"
                };
                write!(f, "{kind}.{op} {end}")?;
                if let Some(len) = len {
                    write!(f, " {len}")?;
                }
                match self {
                    Event::Read(copy) | Event::Write(copy) => outcome(f, &copy.result),
                    _ => f.write_str(" start"),
                }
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
            Event::SubtaskCancelStart(subtask) => write!(f, "subtask.cancel {subtask} start"),
            Event::SubtaskCancel(SubtaskCancel { subtask, result }) => {
                write!(f, "subtask.cancel {subtask} -> ")?;
                match result {
                    CancelReturn::Blocked => f.write_str("blocked"),
                    CancelReturn::Returned(Returned { ret: r }) => ret(f, r),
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
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.side {
            Side::Host(object) => write!(f, "host {object}: {}", self.event),
            Side::Guest(thread) => write!(f, "{thread}: {}", self.event),
        }?;
        if let Some(set) = &self.set {
            write!(f, " [{set}]")?;
        } else if matches!(self.event, Event::WaitableJoin(_)) {
            f.write_str(" [detach]")?;
        }
        Ok(())
    }
}
