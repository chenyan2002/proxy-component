//! Which hooks each canonical site gets.
use crate::Kind;
use crate::guest::Site;
use anyhow::{Result, bail};
use wasmparser::{CanonicalFunction as Op, CanonicalOption};

/// Which hooks one site calls, in this order: `before`, the original, `after`, `event`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub before: bool,
    pub after: bool,
    pub event: bool,
    /// Pass the first three core parameters. Lifts, lowerings and task returns carry values
    /// which the proxy sees through WIT.
    pub params: bool,
}

const NONE: Row = Row {
    before: false,
    after: false,
    event: false,
    params: true,
};
const BEFORE: Row = Row {
    before: true,
    ..NONE
};
const AROUND: Row = Row {
    after: true,
    ..BEFORE
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Hook {
    Plain { site: u32, row: Row },
    // Ids `site` (creation) and `site + 1` (the thread's body). Trampoline slot `slot`.
    Spawn { site: u32, slot: u32 },
}

fn is_async(options: &[CanonicalOption]) -> bool {
    options.contains(&CanonicalOption::Async)
}

/// The hooks of a site, or `None` if it isn't observed. Not hooked: deterministic guest
/// operations that replay never answers (`resume-later`, `thread.index`,
/// backpressure, context, resources, error contexts, `task.cancel`), synchronous calls
/// and exports, which the WIT proxies see, the creation and forwarding of stream and
/// future ends, and post-return, which may not call
/// imports.
pub(crate) fn row(site: &Site) -> Result<Option<Row>> {
    Ok(Some(match (site.kind, &site.op) {
        (Kind::PostReturn, _) => return Ok(None),
        (Kind::Entry, Op::Lift { options, .. }) if is_async(options) || site.async_type => Row {
            params: false,
            ..AROUND
        },
        (Kind::Entry, _) => return Ok(None),
        (Kind::Callback, _) => AROUND,
        (_, Op::Lower { options, .. }) if is_async(options) => Row {
            after: true,
            params: false,
            ..NONE
        },
        // A synchronous call of an async function can suspend the caller.
        (_, Op::Lower { .. }) if site.async_type => Row {
            params: false,
            ..AROUND
        },
        // The caller can observe the result as soon as task.return runs.
        // Keep its typed arguments on the original call alone.
        (_, Op::TaskReturn { .. }) => Row {
            params: false,
            ..BEFORE
        },
        (_, Op::WaitableSetNew | Op::WaitableJoin | Op::WaitableSetDrop | Op::SubtaskDrop) => Row {
            after: true,
            ..NONE
        },
        // Observe a live handle and drain the recorded prerequisites before releasing it.
        (
            _,
            Op::StreamDropReadable { .. }
            | Op::StreamDropWritable { .. }
            | Op::FutureDropReadable { .. }
            | Op::FutureDropWritable { .. },
        ) => BEFORE,
        (_, Op::WaitableSetWait { .. } | Op::WaitableSetPoll { .. }) => Row {
            event: true,
            ..BEFORE
        },
        (
            _,
            Op::ThreadYield
            | Op::ThreadSuspend
            | Op::ThreadSuspendThenResume
            | Op::ThreadYieldThenResume
            | Op::ThreadSuspendThenPromote
            | Op::ThreadYieldThenPromote,
        ) => AROUND,
        // What the guest's own copy returned, which depends on what the host's end had done
        // by then: the trace's edge between the two. A synchronous one also blocks its
        // caller: a turn boundary, like `lower-sync`.
        (
            _,
            Op::StreamRead { .. }
            | Op::StreamWrite { .. }
            | Op::FutureRead { .. }
            | Op::FutureWrite { .. }
            | Op::StreamCancelRead { .. }
            | Op::StreamCancelWrite { .. }
            | Op::FutureCancelRead { .. }
            | Op::FutureCancelWrite { .. },
        ) => AROUND,
        (_, Op::SubtaskCancel { .. }) => AROUND,
        (_, Op::ThreadSpawnRef { .. } | Op::ThreadSpawnIndirect { .. }) => {
            bail!("shared-everything threads are unsupported")
        }
        _ => return Ok(None),
    }))
}

pub(crate) fn name(site: &Site) -> &'static str {
    match (site.kind, &site.op) {
        (Kind::Entry, _) => "lift",
        (Kind::Callback, _) => "callback",
        (Kind::PostReturn, _) => "post-return",
        (_, Op::Lower { options, .. }) if is_async(options) => "lower",
        // Only a synchronous call of an async function is hooked.
        (_, Op::Lower { .. }) => "lower-sync",
        (_, Op::TaskReturn { .. }) => "task.return",
        (_, Op::SubtaskDrop) => "subtask.drop",
        (_, Op::WaitableSetNew) => "waitable-set.new",
        (_, Op::WaitableJoin) => "waitable.join",
        (_, Op::WaitableSetDrop) => "waitable-set.drop",
        (_, Op::StreamDropReadable { .. }) => "stream.drop-readable",
        (_, Op::StreamDropWritable { .. }) => "stream.drop-writable",
        (_, Op::FutureDropReadable { .. }) => "future.drop-readable",
        (_, Op::FutureDropWritable { .. }) => "future.drop-writable",
        (_, Op::WaitableSetWait { .. }) => "waitable-set.wait",
        (_, Op::WaitableSetPoll { .. }) => "waitable-set.poll",
        (_, Op::ThreadYield) => "thread.yield",
        (_, Op::ThreadSuspend) => "thread.suspend",
        (_, Op::ThreadSuspendThenResume) => "thread.suspend-then-resume",
        (_, Op::ThreadYieldThenResume) => "thread.yield-then-resume",
        (_, Op::ThreadSuspendThenPromote) => "thread.suspend-then-promote",
        (_, Op::ThreadYieldThenPromote) => "thread.yield-then-promote",
        (_, Op::ThreadNewIndirect { .. }) => "thread.new-indirect",
        (_, Op::StreamRead { options, .. }) if !is_async(options) => "stream.read-sync",
        (_, Op::StreamRead { .. }) => "stream.read",
        (_, Op::StreamWrite { options, .. }) if !is_async(options) => "stream.write-sync",
        (_, Op::StreamWrite { .. }) => "stream.write",
        (_, Op::FutureRead { options, .. }) if !is_async(options) => "future.read-sync",
        (_, Op::FutureRead { .. }) => "future.read",
        (_, Op::FutureWrite { options, .. }) if !is_async(options) => "future.write-sync",
        (_, Op::FutureWrite { .. }) => "future.write",
        (_, Op::StreamCancelRead { .. }) => "stream.cancel-read",
        (_, Op::StreamCancelWrite { .. }) => "stream.cancel-write",
        (_, Op::FutureCancelRead { .. }) => "future.cancel-read",
        (_, Op::FutureCancelWrite { .. }) => "future.cancel-write",
        (_, Op::SubtaskCancel { .. }) => "subtask.cancel",
        _ => "other",
    }
}
