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
    // A driver can test call/return adjacency or suspend at a stackful wait.
    Driver,
    // Unknown forwarding, queued work and wakeups can connect distinct pairs.
    Progress,
    // Final closes may commute with one another only after active work.
    Shutdown,
    // A nested writer can run before delivery. Preserve its side of the
    // handoff even when replay needs no creation edge.
    Delivery(&'a str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Unknown,
    ResumeCopy,
    Local,
    Park,
    EmptyPoll,
    FinalClose,
}

pub(super) fn constraints(lines: &[Line]) -> Vec<Vec<usize>> {
    use Access::*;
    use Location::*;
    let actions = classify(lines);
    conflicts(lines, |i, line, access| {
        match line.event {
            Event::Export(_)
            | Event::HostDrop(_)
            | Event::Call(_)
            | Event::Ret(_)
            | Event::ReadStart(_)
            | Event::WriteStart(_)
            | Event::ThreadYieldStart
            | Event::ThreadYield
            | Event::SubtaskCancelStart(_)
            | Event::SubtaskCancel(_)
            | Event::WaitableSetWaitStart
            | Event::WaitableSetWaitRet(_) => access(Driver, Write),
            _ if line.event.host_end().is_some() => access(Driver, Read),
            _ => {}
        }
        if let Some((label, _)) = line.pair_end() {
            access(Delivery(label), Read);
        }
        if line.event.guest_end().is_none() {
            for effect in &line.effects {
                if let Effect::Writable(label) = effect {
                    access(Delivery(label), Write);
                }
            }
        }
        if line.thread().is_some() {
            access(Shutdown, Write);
        }
        match actions[i] {
            Action::ResumeCopy => {
                access(Driver, Write);
                access(Progress, Write);
            }
            Action::Unknown => access(Progress, Write),
            Action::Local => {}
            Action::Park | Action::EmptyPoll => access(Progress, Read),
            Action::FinalClose => {
                access(Progress, Read);
                access(Shutdown, Read);
            }
        }
    })
}

#[derive(Default)]
struct HostEnd {
    pending: Option<usize>,
    peer_closed: Option<usize>,
    finished: bool,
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
    Task(&'a str),
    Call(&'a str),
    Wait(&'a str),
    Copy(&'a str, End),
}

fn classify(lines: &[Line]) -> Vec<Action> {
    let mut actions = vec![Action::Unknown; lines.len()];
    let mut ends = HashMap::<_, HostEnd>::new();
    let mut first = HashMap::<_, FirstRead>::new();
    let mut unresolved = false;
    let mut last_non_read = None;
    let mut open = HashSet::new();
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
            idle = open.is_empty() && ends.values().all(|end| end.pending.is_none());
        }
        if let Side::Guest(task) = &line.side {
            // A read or write result on an already open end resumes a
            // synchronous copy. Async completions arrive via delivery or cancel.
            if matches!(line.event, Event::Read(_) | Event::Write(_))
                && let Some((name, end)) = line.event.guest_end()
                && open.contains(&Open::Copy(name, end))
            {
                actions[i] = Action::ResumeCopy;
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
        }

        if line.event.guest_end().is_none() {
            for effect in &line.effects {
                let (name, end) = match effect {
                    Effect::Readable(name) => (name.as_str(), End::Readable),
                    Effect::Writable(name) => (name.as_str(), End::Writable),
                    _ => continue,
                };
                // A reused label cannot inherit an earlier close.
                let state = ends.entry((name, end)).or_default();
                state.peer_closed = None;
                state.finished = false;
                let prior = first.insert(name, FirstRead::Seen);
                if prior.is_none()
                    && end == End::Readable
                    && matches!(&line.event, Event::Call(call) if call.method.is_some())
                {
                    first.insert(name, FirstRead::Handed(i));
                }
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

        if line.thread().is_some() {
            if matches!(
                line.event,
                Event::GuestReadableDrop(_) | Event::GuestWritableDrop(_)
            ) && !open.contains(&Open::Copy(name, end))
            {
                let peer = match end {
                    End::Readable => End::Writable,
                    End::Writable => End::Readable,
                };
                ends.entry((name, peer)).or_default().peer_closed = Some(i);
            }
            continue;
        }

        ends.entry((name, end))
            .or_default()
            .observe(lines, i, idle, &mut actions);
    }
    actions
}

impl HostEnd {
    fn observe(&mut self, lines: &[Line], i: usize, idle: bool, actions: &mut [Action]) {
        let line = &lines[i];
        match &line.event {
            Event::HostRead(_) | Event::HostWrite(_) => {
                self.pending = Some(i);
                self.finished = false;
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
                self.finished =
                    plain && matches!(done.result, CopyResult::Completed | CopyResult::Dropped);
                if plain
                    && self.peer_closed.is_some_and(|drop| drop < start)
                    && done.count == 0
                    && done.result == CopyResult::Dropped
                    && done.items.as_deref().is_none_or(|items| items == "[]")
                {
                    actions[start] = Action::Local;
                    actions[i] = Action::Local;
                }
            }
            Event::HostReadableDrop | Event::HostWritableDrop => {
                if self.pending.is_none() {
                    if self.peer_closed.is_some() {
                        actions[i] = Action::Local;
                    } else if idle && self.finished {
                        actions[i] = Action::FinalClose;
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
            open.insert(Open::Export(task));
        }
        Event::TaskReturn | Event::CallbackCode(CallbackCode::Wait | CallbackCode::Yield) => {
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
        Event::ThreadYieldStart | Event::WaitableSetWaitStart => {
            open.insert(Open::Wait(task));
        }
        Event::ThreadYield | Event::WaitableSetWaitRet(_) => {
            open.remove(&Open::Wait(task));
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
    if let Some((name, end)) = event.guest_end() {
        let copy = Open::Copy(name, end);
        match event {
            Event::ReadStart(_) | Event::WriteStart(_) => {
                open.insert(copy);
            }
            Event::Read(c) | Event::Write(c) if matches!(c.result, CopyReturn::Blocked) => {
                open.insert(copy);
            }
            Event::CancelRead(c) | Event::CancelWrite(c)
                if matches!(c.result, CopyReturn::Blocked) => {}
            Event::GuestReadableDrop(_) | Event::GuestWritableDrop(_) => {}
            _ => {
                open.remove(&copy);
            }
        }
    }
}
