//! Which hooks each canonical site gets.
use crate::Kind;
use crate::guest::Site;
use anyhow::{Result, bail};
use wasmparser::{CanonicalFunction as Op, CanonicalOption};

/// Which hooks one site calls, in this order: `before`, the original, `after`, `event`. A
/// callback drains right after `before`, since its event arrives in its parameters. Every
/// other site drains last.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub before: bool,
    pub after: bool,
    pub event: bool,
    pub drain: bool,
    /// Pass the first three core parameters. Lifts and lowerings carry typed values instead,
    /// which the proxy sees through WIT.
    pub params: bool,
}

const NONE: Row = Row {
    before: false,
    after: false,
    event: false,
    drain: false,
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
/// operations that replay never answers (sets, joins, `resume-later`, `thread.index`,
/// backpressure, context, resources, error contexts, `task.cancel`), synchronous calls
/// and exports, which the WIT proxies see, async stream and future transfers, which a relay
/// sees, and post-return, which may not call imports.
pub(crate) fn row(site: &Site) -> Result<Option<Row>> {
    Ok(Some(match (site.kind, &site.op) {
        (Kind::PostReturn, _) => return Ok(None),
        (Kind::Entry, Op::Lift { options, .. }) if is_async(options) || site.async_type => Row {
            params: false,
            ..AROUND
        },
        (Kind::Entry, _) => return Ok(None),
        (Kind::Callback, _) => Row {
            drain: true,
            ..AROUND
        },
        (_, Op::Lower { options, .. }) if is_async(options) => Row {
            after: true,
            drain: true,
            params: false,
            ..NONE
        },
        // A synchronous call of an async function can suspend the caller.
        (_, Op::Lower { .. }) if site.async_type => Row {
            params: false,
            ..AROUND
        },
        (_, Op::WaitableSetWait { .. } | Op::WaitableSetPoll { .. }) => Row {
            event: true,
            drain: true,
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
        // A relay is the guest's peer for every stream and future, and sees each transfer
        // from its own end (S9), so the async forms are not hooked. A synchronous one blocks
        // its caller: a turn boundary, like `lower-sync`.
        (
            _,
            Op::StreamRead { options, .. }
            | Op::StreamWrite { options, .. }
            | Op::FutureRead { options, .. }
            | Op::FutureWrite { options, .. },
        ) if is_async(options) => return Ok(None),
        (
            _,
            Op::StreamCancelRead { async_, .. }
            | Op::StreamCancelWrite { async_, .. }
            | Op::FutureCancelRead { async_, .. }
            | Op::FutureCancelWrite { async_, .. },
        ) if *async_ => return Ok(None),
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
        (_, Op::SubtaskCancel { .. }) => Row {
            drain: true,
            ..AROUND
        },
        // Where Γ learns the handles of a guest-made stream's two ends, and where an end leaves
        // the guest's table before the guest can reuse its handle.
        (_, Op::StreamNew { .. } | Op::FutureNew { .. }) => Row {
            after: true,
            ..NONE
        },
        // Both ends leave the guest, as a drop's does.
        (_, Op::StreamForward { .. } | Op::FutureForward { .. }) => BEFORE,
        (
            _,
            Op::StreamDropReadable { .. }
            | Op::StreamDropWritable { .. }
            | Op::FutureDropReadable { .. }
            | Op::FutureDropWritable { .. }
            | Op::SubtaskDrop,
        ) => BEFORE,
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
        (_, Op::WaitableSetWait { .. }) => "waitable-set.wait",
        (_, Op::WaitableSetPoll { .. }) => "waitable-set.poll",
        (_, Op::ThreadYield) => "thread.yield",
        (_, Op::ThreadSuspend) => "thread.suspend",
        (_, Op::ThreadSuspendThenResume) => "thread.suspend-then-resume",
        (_, Op::ThreadYieldThenResume) => "thread.yield-then-resume",
        (_, Op::ThreadSuspendThenPromote) => "thread.suspend-then-promote",
        (_, Op::ThreadYieldThenPromote) => "thread.yield-then-promote",
        (_, Op::ThreadNewIndirect { .. }) => "thread.new-indirect",
        (_, Op::StreamRead { .. }) => "stream.read",
        (_, Op::StreamWrite { .. }) => "stream.write",
        (_, Op::FutureRead { .. }) => "future.read",
        (_, Op::FutureWrite { .. }) => "future.write",
        (_, Op::StreamCancelRead { .. }) => "stream.cancel-read",
        (_, Op::StreamCancelWrite { .. }) => "stream.cancel-write",
        (_, Op::FutureCancelRead { .. }) => "future.cancel-read",
        (_, Op::FutureCancelWrite { .. }) => "future.cancel-write",
        (_, Op::SubtaskCancel { .. }) => "subtask.cancel",
        (_, Op::StreamForward { .. }) => "stream.forward",
        (_, Op::FutureForward { .. }) => "future.forward",
        (_, Op::StreamNew { .. }) => "stream.new",
        (_, Op::FutureNew { .. }) => "future.new",
        (_, Op::StreamDropReadable { .. }) => "stream.drop-readable",
        (_, Op::StreamDropWritable { .. }) => "stream.drop-writable",
        (_, Op::FutureDropReadable { .. }) => "future.drop-readable",
        (_, Op::FutureDropWritable { .. }) => "future.drop-writable",
        (_, Op::SubtaskDrop) => "subtask.drop",
        _ => "other",
    }
}
