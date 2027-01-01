//! Which host actions can change a guest observation? Start with shared
//! state and remove an access only when the recording proves independence.
use super::{Access, conflicts};
use crate::{
    CallbackCode, CancelReturn, CopyResult, CopyReturn, Effect, End, Event, Line, Side,
    WaitableEvent,
};
use std::collections::{HashMap, HashSet};

#[cfg(test)]
mod tests;

#[derive(PartialEq, Eq, Hash)]
enum Location<'a> {
    // Copies can require the driver to suspend. An idle drop runs inline.
    Driver,
    // Unknown forwarding, queued work and wakeups can connect distinct pairs.
    Progress,
    // Among progress readers, only buffered reads may cross collection.
    Collection,
    // Keep buffered reads between guest events and final closes after them.
    Guest,
    // A nested writer can run before delivery. Preserve its side of the
    // handoff even when replay needs no creation edge.
    Delivery(&'a str),
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Action {
    #[default]
    Unknown,
    ResumeCopy,
    Local,
    Park,
    EmptyPoll,
    BufferedRead,
    Collect,
    FinalClose,
}

pub(super) fn constraints(lines: &[Line]) -> Vec<Vec<usize>> {
    use Access::*;
    use Location::*;
    let actions = classify(lines);
    conflicts(lines, |i, line, access| {
        match line.event {
            Event::Call(_)
            | Event::Ret(_)
            | Event::Export(_)
            | Event::HostDrop(_)
            | Event::ReadStart(_)
            | Event::WriteStart(_)
            | Event::ThreadYieldStart
            | Event::ThreadYield
            | Event::SubtaskCancelStart(_)
            | Event::SubtaskCancel(_)
            | Event::WaitableSetWaitStart
            | Event::WaitableSetWaitRet(_) => access(Driver, Write),
            Event::HostRead(_) | Event::HostWrite(_) | Event::HostDone(_) => access(Driver, Read),
            _ => {}
        }
        if let Some((label, _)) = line.pair_end() {
            access(Delivery(label), Read);
        }
        for (label, end) in line.handoffs() {
            if end == End::Writable {
                access(Delivery(label), Write);
            }
        }
        if line.thread().is_some() {
            access(Guest, Write);
        }
        match actions[i] {
            Action::ResumeCopy => {
                access(Driver, Write);
                access(Progress, Write);
            }
            Action::Unknown => access(Progress, Write),
            Action::Local => {}
            Action::Collect => {
                access(Progress, Read);
                access(Collection, Write);
            }
            Action::BufferedRead => {
                access(Progress, Read);
                access(Guest, Read);
            }
            Action::Park | Action::EmptyPoll | Action::FinalClose => {
                access(Progress, Read);
                access(Collection, Read);
                if actions[i] == Action::FinalClose {
                    access(Guest, Read);
                }
            }
        }
    })
}

#[derive(Default)]
struct HostEnd {
    pending: Option<usize>,
    peer_closed: Option<usize>,
    drop_action: Action,
}

struct PendingCopy {
    len: Option<u32>,
    // Track the unused portion of a blocked asynchronous copy in either direction.
    remaining: Option<u32>,
    // Moving the reads themselves additionally requires a quiet guest.
    buffered: bool,
    host_drop: Option<usize>,
}

impl PendingCopy {
    fn new(len: Option<u32>, blocked: bool) -> Self {
        let size = len.unwrap_or(1);
        Self {
            len,
            remaining: (blocked && size > 0).then_some(size),
            buffered: blocked,
            host_drop: None,
        }
    }

    // A stream drop can change the result code. Require the exact positive
    // count from this copy, whether collected by a wait or by cancellation.
    fn confirmed_drop(&self, event: &Event) -> Option<usize> {
        let drop = self.host_drop?;
        let done = match event {
            Event::CancelRead(c) | Event::CancelWrite(c) => {
                let CopyReturn::Copied(done) = &c.result else {
                    return None;
                };
                done
            }
            _ => match &event.ready()?.event {
                WaitableEvent::StreamRead(done) | WaitableEvent::StreamWrite(done) => done,
                _ => return None,
            },
        };
        (matches!(done.result, CopyResult::Dropped)
            && done.count > 0
            && self.len? - self.remaining? == done.count)
            .then_some(drop)
    }

    fn delivered_in_full(&self, event: &Event) -> bool {
        let Some(WaitableEvent::StreamWrite(done)) = event.ready().map(|r| &r.event) else {
            return false;
        };
        self.buffered
            && self.remaining == Some(0)
            && matches!(done.result, CopyResult::Completed)
            && self.len == Some(done.count)
    }
}

#[derive(Default)]
enum FirstRead {
    Handed(usize),
    Reading {
        start: usize,
        call: usize,
    },
    #[default]
    Seen,
}

#[derive(Hash, PartialEq, Eq)]
enum Open<'a> {
    Export(&'a str),
    Published(&'a str),
    Task(&'a str),
    Call(&'a str),
}

fn opposite(end: End) -> End {
    match end {
        End::Readable => End::Writable,
        End::Writable => End::Readable,
    }
}

fn classify(lines: &[Line]) -> Vec<Action> {
    let mut actions = vec![Action::Unknown; lines.len()];
    let mut ends = HashMap::<_, HostEnd>::new();
    let mut first = HashMap::<_, FirstRead>::new();
    let mut unresolved = false;
    let mut last_non_read = None;
    let mut open = HashSet::new();
    let mut waiting = HashSet::new();
    let mut last_guest = 0;
    // A pending copy can predate the handoff of its peer.
    let mut copies = HashMap::new();
    // A join does not say which end joined. Conservatively retain possible
    // membership through detach and delivery until the set is destroyed.
    let mut empty = HashSet::new();
    let tail = lines
        .iter()
        .rposition(|line| {
            !matches!(
                line.event,
                Event::HostReadableDrop | Event::HostWritableDrop
            )
        })
        .map_or(0, |i| i + 1);
    let mut idle = false;
    for (i, line) in lines.iter().enumerate() {
        if !matches!(line.event, Event::HostRead(_)) {
            last_non_read = Some(i);
        }
        if i == tail {
            idle = open.is_empty()
                && waiting.is_empty()
                && copies.is_empty()
                && ends.values().all(|end| end.pending.is_none());
        }
        if let Side::Guest(task) = &line.side {
            last_guest = i;
            match line.event {
                Event::ThreadYieldStart
                | Event::WaitableSetWaitStart
                | Event::CallbackCode(CallbackCode::Wait) => {
                    waiting.insert(task);
                }
                Event::ThreadYield | Event::WaitableSetWaitRet(_) | Event::Callback(_) => {
                    waiting.remove(task);
                }
                _ => {}
            }
            // A read or write result on an already open end resumes a
            // synchronous copy. Async completions arrive via delivery or cancel.
            if let Some(key) = line.event.guest_end() {
                match &line.event {
                    Event::ReadStart(c) | Event::WriteStart(c) => {
                        copies.insert(key, PendingCopy::new(c.len, false));
                    }
                    Event::Read(c) | Event::Write(c) => {
                        if copies.remove(&key).is_some() {
                            actions[i] = Action::ResumeCopy;
                        }
                        if matches!(c.result, CopyReturn::Blocked) {
                            copies.insert(key, PendingCopy::new(c.len, true));
                        }
                    }
                    Event::CancelRead(c) | Event::CancelWrite(c)
                        if matches!(c.result, CopyReturn::Blocked) =>
                    {
                        if let Some(copy) = copies.get_mut(&key) {
                            copy.remaining = None;
                        }
                    }
                    Event::GuestReadableDrop(_) | Event::GuestWritableDrop(_) => {}
                    _ => {
                        // Exact delivery bounds the earlier host action even
                        // across callbacks on other pairs.
                        if let Some(copy) = copies.remove(&key)
                            && !unresolved
                        {
                            if let Some(drop) = copy.confirmed_drop(&line.event) {
                                actions[drop] = Action::Local;
                            } else if copy.delivered_in_full(&line.event)
                                && let Some(start) =
                                    ends.get(&(key.0, End::Readable)).and_then(|e| e.pending)
                                && actions[start] == Action::BufferedRead
                            {
                                actions[start] = Action::Local;
                            }
                        }
                    }
                }
            }
            guest_work(&mut open, task, &line.event);
            match (&line.event, line.set.as_deref()) {
                (Event::WaitableSetNew, Some(set)) => {
                    empty.insert(set);
                }
                (Event::WaitableSetDrop | Event::WaitableJoin(_), Some(set)) => {
                    empty.remove(set);
                }
                (Event::WaitableSetPoll(None), Some(set)) if empty.contains(set) => {
                    actions[i] = Action::EmptyPoll;
                }
                _ => {}
            }
        } else if let (Side::Host(task), Event::ExportRet(_)) = (&line.side, &line.event) {
            open.remove(&Open::Export(task));
            // TaskReturn already published the result. C orders resource
            // effects, but a pair handoff can itself enable a copy.
            if open.remove(&Open::Published(task))
                && !line
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Readable(_) | Effect::Writable(_)))
            {
                actions[i] = Action::Collect;
            }
        }

        for (name, end) in line.handoffs() {
            // A reused label cannot inherit an earlier close.
            let state = ends.entry((name, end)).or_default();
            state.peer_closed = None;
            state.drop_action = Action::Unknown;
            if let Some(copy) = copies.get_mut(&(name, opposite(end))) {
                copy.host_drop = None;
            }
            let prior = first.insert(name, FirstRead::Seen);
            if prior.is_none()
                && end == End::Readable
                && matches!(&line.event, Event::Call(call) if call.method.is_some())
            {
                first.insert(name, FirstRead::Handed(i));
            }
        }

        let Some((name, end)) = line.pair_end() else {
            // An earlier write on an unresolved end could already be
            // waiting, even when Γ supplied no candidates.
            unresolved |= line.event.guest_end().is_some() || line.event.host_end().is_some();
            continue;
        };
        // A synchronous write has an explicit entry, even on another
        // thread. For async writes retain the same-caller proof.
        if !unresolved {
            let state = first.entry(name).or_default();
            match (std::mem::take(state), &line.event) {
                (FirstRead::Handed(call), Event::HostRead(read))
                    if read.capacity > 0 && last_non_read == Some(call) =>
                {
                    *state = FirstRead::Reading { start: i, call };
                }
                (FirstRead::Reading { start, .. }, Event::WriteStart(_)) => {
                    actions[start] = Action::Park
                }
                (FirstRead::Reading { start, call }, Event::Write(_))
                    if lines[call].side == line.side =>
                {
                    actions[start] = Action::Park
                }
                _ => {}
            }
        }

        let peer = opposite(end);
        if line.thread().is_some() {
            if matches!(
                line.event,
                Event::GuestReadableDrop(_) | Event::GuestWritableDrop(_)
            ) && !copies.contains_key(&(name, end))
            {
                ends.entry((name, peer)).or_default().peer_closed = Some(i);
            }
            continue;
        }

        let pending = copies.get_mut(&(name, peer));
        let quiet_since = (!unresolved && waiting.is_empty()).then_some(last_guest);
        ends.entry((name, end)).or_default().observe(
            lines,
            i,
            idle,
            pending,
            quiet_since,
            &mut actions,
        );
    }
    actions
}

impl HostEnd {
    fn observe(
        &mut self,
        lines: &[Line],
        i: usize,
        idle: bool,
        peer: Option<&mut PendingCopy>,
        quiet_since: Option<usize>,
        actions: &mut [Action],
    ) {
        let line = &lines[i];
        match &line.event {
            Event::HostRead(_) | Event::HostWrite(_) => {
                // No buffer remains and the writer cannot submit another
                // until the guest collects its pending notification.
                if let Event::HostRead(read) = &line.event
                    && read.capacity > 0
                    && line.effects.is_empty()
                    && quiet_since.is_some()
                    && peer.is_some_and(|p| p.buffered && p.len.is_some() && p.remaining == Some(0))
                {
                    actions[i] = Action::BufferedRead;
                }
                self.pending = Some(i);
                self.drop_action = Action::Unknown;
            }
            Event::HostDone(done) => {
                let Some(start) = self.pending.take() else {
                    return;
                };
                // An offered handle can have effects even with no accepted
                // items. Reject any possible WAVE label, including in strings.
                let plain = lines[start].effects.is_empty()
                    && line.effects.is_empty()
                    && !matches!(&lines[start].event, Event::HostWrite(w) if w.items.contains('#'))
                    && !done.items.as_ref().is_some_and(|s| s.contains('#'));
                let pending_future = peer.as_ref().is_some_and(|p| p.len.is_none());
                // Count only confirmed, handle-free progress. A host read
                // consumes the smaller buffer. A write can offer more than
                // the guest accepts, so use the actual completion count.
                if let Some(peer) = peer
                    && let Some(left) = peer.remaining.take()
                    && plain
                    && matches!(done.result, CopyResult::Completed)
                    && done.count > 0
                    && done.count <= left
                {
                    match &lines[start].event {
                        Event::HostRead(read) if done.count == read.capacity.min(left) => {
                            peer.remaining = Some(left - done.count);
                            peer.buffered &= quiet_since.is_some_and(|last| last < start);
                            if peer.buffered {
                                actions[start] = Action::BufferedRead;
                                actions[i] = Action::BufferedRead;
                            }
                        }
                        Event::HostWrite(_) => peer.remaining = Some(left - done.count),
                        _ => {}
                    }
                }
                if !plain {
                    return;
                }
                self.drop_action = match done.result {
                    // A known close fixes the result. Only a close before
                    // entry also makes the start local.
                    CopyResult::Dropped
                        if done.count == 0
                            && done.items.as_deref().is_none_or(|items| items == "[]") =>
                    {
                        if let Some(close) = self.peer_closed {
                            actions[i] = Action::Local;
                            if close < start {
                                actions[start] = Action::Local;
                            }
                        }
                        Action::Local
                    }
                    // StreamEnd.notify preserves progress made before closure.
                    CopyResult::Dropped
                        if done.count > 0
                            && done.items.as_deref() != Some("[]")
                            && self.peer_closed.is_some_and(|close| start < close) =>
                    {
                        actions[i] = Action::Local;
                        Action::Local
                    }
                    // FutureEnd.notify preserves a transferred value through a drop.
                    CopyResult::Completed if pending_future && done.count == 1 => Action::Local,
                    CopyResult::Completed | CopyResult::Dropped => Action::FinalClose,
                    CopyResult::Cancelled => Action::Unknown,
                };
            }
            Event::HostReadableDrop | Event::HostWritableDrop => {
                if self.pending.is_none() {
                    if self.peer_closed.is_some() || self.drop_action == Action::Local {
                        actions[i] = Action::Local;
                    } else if self.drop_action == Action::FinalClose {
                        if let Some(peer) = peer {
                            peer.host_drop = Some(i);
                        } else if idle {
                            actions[i] = Action::FinalClose;
                        }
                    }
                }
                *self = Self::default();
            }
            _ => {}
        }
    }
}

fn guest_work<'a>(open: &mut HashSet<Open<'a>>, task: &'a str, event: &'a Event) {
    match event {
        Event::Export(_) => {
            open.remove(&Open::Published(task));
            open.insert(Open::Export(task));
        }
        Event::TaskReturn => {
            if open.remove(&Open::Export(task)) {
                open.insert(Open::Published(task));
            }
            open.insert(Open::Task(task));
        }
        Event::CallbackCode(CallbackCode::Wait | CallbackCode::Yield) => {
            open.insert(Open::Task(task));
        }
        Event::CallbackCode(CallbackCode::Exit) => {
            open.remove(&Open::Task(task));
        }
        Event::Call(call) => {
            open.insert(Open::Call(&call.subtask));
        }
        // Entry names the target, even for a trace starting mid-call.
        // A blocked cancellation leaves the call open until delivery.
        Event::SubtaskCancelStart(subtask) => {
            open.insert(Open::Call(subtask));
        }
        Event::SubtaskCancel(cancel) if !matches!(cancel.result, CancelReturn::Blocked) => {
            open.remove(&Open::Call(&cancel.subtask));
        }
        _ => {}
    }
    if let Some((name, _)) = event.subtask_result() {
        open.remove(&Open::Call(name));
    } else if let Some(ready) = event.ready()
        && matches!(ready.event, WaitableEvent::SubtaskCancelled)
    {
        open.remove(&Open::Call(&ready.source));
    }
}
