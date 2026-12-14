//! Shared, per-instance P3 recorder and replay verifier.
//!
//! All state transitions finish before returning to a guest adapter.
//! Only the non-suspending private waitable.join runs during a transition.

use trace::abi::{Buffer, CAPACITY, Event, INVALID_SELECTION, MISMATCH, Observation as Op};

#[cfg(target_arch = "wasm32")]
mod wasm;

const BLOCKED: u32 = u32::MAX;
const FUTURE_READ: u32 = 4;
const WAIT: u32 = 2;

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum Binding {
    Free,
    Set(u32),
    Read { slot: u32, set: Option<u32> },
}

#[derive(Clone, Copy, Debug)]
pub enum Delivery {
    Poll,
    Wait(u32),
    Callback(u32),
}

/// One consumer, with a live binding for each set and blocked read. The
/// introduction row serves as its label until drop or delivery.
pub struct State {
    pub buffer: Buffer,
    bindings: [Binding; CAPACITY],
    filtered: Option<u32>,
}

impl State {
    pub const EMPTY: Self = Self {
        buffer: Buffer::EMPTY,
        bindings: [Binding::Free; CAPACITY],
        filtered: None,
    };

    fn find(&self, matches: impl Fn(&Binding) -> bool) -> Option<u32> {
        self.bindings[..self.buffer.cursor as usize]
            .iter()
            .rposition(matches)
            .map(|i| i as u32)
    }

    fn set(&self, slot: u32) -> u32 {
        self.find(|b| *b == Binding::Set(slot))
            .expect("unknown waitable set")
    }

    fn read(&self, slot: u32) -> Option<u32> {
        self.find(|b| matches!(b, Binding::Read { slot: s, .. } if *s == slot))
    }

    fn event(&mut self, mut event: Event) -> Event {
        assert_eq!(event.kind, FUTURE_READ, "unsupported delivery kind");
        let id = self.read(event.source).expect("unknown future read");
        self.bindings[id as usize] = Binding::Free;
        event.source = id;
        event
    }

    fn instruction(&self, value: u32) -> u32 {
        if value & 15 == WAIT {
            self.set(value >> 4) << 4 | WAIT
        } else {
            value
        }
    }

    fn normalize(&mut self, op: Op) -> Op {
        use Op::*;
        let id = self.buffer.cursor;
        match op {
            SetNew { set } => {
                assert!(set != 0 && self.find(|b| *b == Binding::Set(set)).is_none());
                self.bindings[id as usize] = Binding::Set(set);
                SetNew { set: id }
            }
            SetDrop { set } => {
                let set = self.set(set);
                self.bindings[set as usize] = Binding::Free;
                SetDrop { set }
            }
            FutureRead { id: slot, status } => {
                assert!(slot != 0 && self.read(slot).is_none());
                if status == BLOCKED {
                    self.bindings[id as usize] = Binding::Read { slot, set: None };
                }
                FutureRead { id, status }
            }
            Join { source, set } => {
                let source = self.read(source).expect("unknown future read");
                let set = (set != 0).then(|| self.set(set));
                if let Binding::Read {
                    set: membership, ..
                } = &mut self.bindings[source as usize]
                {
                    *membership = set;
                }
                Join {
                    source,
                    set: set.unwrap_or(0),
                }
            }
            Poll { set, event } => Poll {
                set: self.set(set),
                event: event.map(|e| self.event(e)),
            },
            Wait { set, .. } => Wait {
                set: self.set(set),
                id,
            },
            Deliver { request, event } => Deliver {
                request,
                event: self.event(event),
            },
            Callback { function, event } => Callback {
                function,
                event: self.event(event),
            },
            EntryReturn {
                function,
                instruction,
            } => EntryReturn {
                function,
                instruction: self.instruction(instruction),
            },
            CallbackReturn {
                function,
                instruction,
            } => CallbackReturn {
                function,
                instruction: self.instruction(instruction),
            },
            Entry { .. } => op,
        }
    }

    fn expected(&self) -> Option<Op> {
        let i = self.buffer.cursor;
        (i + 1 < self.buffer.limit)
            .then(|| Op::from_row(self.buffer.rows[i as usize]))
            .flatten()
    }

    fn members(&self, set: u32, except: Option<u32>, destination: u32, join: impl FnMut(u32, u32)) {
        let mut join = join;
        for (id, binding) in self.bindings[..self.buffer.cursor as usize]
            .iter()
            .enumerate()
            .rev()
        {
            if let Binding::Read {
                slot,
                set: Some(member),
            } = *binding
                && member == set
                && except != Some(id as u32)
            {
                join(slot, destination);
            }
        }
    }

    /// Validate the next delivery before detaching any competitors.
    /// Keep them detached across a wait or a return of WAIT to the runtime.
    pub fn select(&mut self, slot: u32, delivery: Delivery, join: impl FnMut(u32, u32)) -> bool {
        if self.buffer.select == 0 {
            return true;
        }
        self.buffer.error = INVALID_SELECTION;
        if self.filtered.is_some() {
            return false;
        }
        let set = self.set(slot);
        let event = match (delivery, self.expected()) {
            (Delivery::Poll, Some(Op::Poll { set: s, event })) if s == set => event,
            (Delivery::Wait(id), Some(Op::Deliver { request, event })) if request == id => {
                Some(event)
            }
            (Delivery::Callback(i), Some(Op::Callback { function, event })) if function == i => {
                Some(event)
            }
            _ => return false,
        };
        let source = event.map(|e| e.source);
        if let Some(Event { kind, source, .. }) = event
            && (kind != FUTURE_READ
                || !matches!(self.bindings.get(source as usize),
                Some(Binding::Read { set: Some(s), .. }) if *s == set))
        {
            return false;
        }
        self.members(set, source, 0, join);
        self.filtered = Some(set);
        self.buffer.error = 0;
        true
    }

    /// Commit one actual observation. On mismatch leave the cursor in place
    /// and keep the rejected row for the driver's diagnostic.
    pub fn observe(&mut self, op: Op, join: impl FnMut(u32, u32)) -> bool {
        // Streams and subtasks do not yet have binding rules in this shim.
        if let Op::Join { source, .. } = op
            && self.read(source).is_none()
        {
            return true;
        }
        let i = self.buffer.cursor as usize;
        assert!(i < CAPACITY, "trace full");
        let op = self.normalize(op);
        if self.buffer.limit != 0 && self.expected() != Some(op) {
            self.buffer.rows[i] = op.row();
            self.buffer.error = MISMATCH;
            return false;
        }
        if let Some(set) = self.filtered.take() {
            let Binding::Set(slot) = self.bindings[set as usize] else {
                unreachable!()
            };
            self.members(set, None, slot, join);
        }
        self.buffer.rows[i] = op.row();
        self.buffer.cursor += 1;
        true
    }
}

#[cfg(test)]
mod tests;
