//! What the rewritten guest's hooks report, by site: `before` and `after` a built-in, a lift or a
//! callback, and the `event` a wait or a poll returned.
use crate::abi::*;
use crate::label::{self, Subtask};
use crate::{Context, Error, Mode, Runtime, State, fail};
use gamma::{Location, Slot};
use trace::{
    CallbackCode, CancelReturn, Event, GuestCancel, GuestCopy, GuestCopyStart, Ready, Returned,
    SubtaskCancel, WaitableEvent,
};

impl<C: Context, M: Mode<C>> Runtime<C, M> {
    fn site(&self, site: u32, thread: u32) -> Result<(Site, Slot), Error> {
        let Some(s) = self.sites.get(site as usize) else {
            fail!("no hook site {site}");
        };
        let slot = Slot::new(s.instance, thread);
        Ok((s.clone(), slot))
    }

    /// The guest's thread `slot` called `op`, which may block, or waits for its callback.
    fn expect(&self, slot: Slot, op: &Op) -> Result<(), Error> {
        let Some(side) = self.at(slot)?.side() else {
            fail!("the guest called {} in no task", op.line().0);
        };
        self.mode.expect(&side, op)
    }

    fn set_name(&self, key: Slot) -> Result<String, Error> {
        self.sets.get(&key).cloned().ok_or_else(|| {
            Error(format!(
                "unknown waitable set {} in instance {}",
                key.index, key.instance
            ))
        })
    }

    fn end_turn(&mut self) -> Result<(), Error> {
        self.current = None;
        M::publish_due(self)
    }

    pub fn before(&mut self, site: u32, thread: u32, a: u32, b: u32, c: u32) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        match site.op {
            Op::Lift => {
                let task = if site.functions.is_empty() {
                    // Called by another instance of the guest, in the caller's turn.
                    self.open_call(None, vec![], false)?;
                    label::open(&mut self.ctx, None, None)?
                } else {
                    let Some((task, method)) = self.entering.pop_front() else {
                        fail!(
                            "the guest entered {:?}, which no proxy called",
                            site.functions
                        );
                    };
                    if !site.functions.contains(&method) {
                        fail!(
                            "the guest entered {:?}, but the proxy called {method}",
                            site.functions
                        );
                    }
                    task
                };
                label::attach(&mut self.ctx, &task, Location::Thread(slot))?;
                self.current = Some(slot);
            }
            // The runtime calls the callback, with the event it waited for, or none after a
            // yield.
            Op::Callback => {
                self.current = Some(slot);
                let at = self.at(slot)?;
                let ready = self.delivered(slot, a, b, c)?;
                let set = self.callback_sets.remove(&slot);
                self.push_in_set(&at, Event::Callback(ready), set)?;
            }
            Op::TaskReturn => {
                // Resolution belongs to the task, even on a spawned thread.
                let task = self.at(slot)?.task;
                self.push(&crate::At::task(task), Event::TaskReturn)?;
            }
            Op::LowerSync => {
                self.current = Some(slot);
                self.sync_caller = Some(slot);
            }
            // Record entry before publishing what can happen during the operation.
            // Even async subtask.cancel can run the callee before it returns.
            op @ (Op::Wait
            | Op::Yield
            | Op::Copy { .. }
            | Op::Cancel { .. }
            | Op::SubtaskCancel) => {
                match op {
                    Op::Yield => self.push(&self.at(slot)?, Event::ThreadYieldStart)?,
                    Op::SubtaskCancel => {
                        let subtask = self.source(slot, EVENT_SUBTASK, a)?;
                        self.push(
                            &self.at(slot)?,
                            Event::SubtaskCancelStart(subtask.to_string()),
                        )?;
                    }
                    Op::Wait => {
                        let set = self.set_name(Slot::new(slot.instance, a))?;
                        self.push_in_set(&self.at(slot)?, Event::WaitableSetWaitStart, Some(set))?;
                    }
                    Op::Copy {
                        sync: true,
                        write,
                        stream,
                    } => {
                        // An earlier action on this pair must run before the start.
                        M::publish_due(self)?;
                        let start = GuestCopyStart {
                            end: end_name(slot, a),
                            len: stream.then_some(c),
                        };
                        let event = if write {
                            Event::WriteStart(start)
                        } else {
                            Event::ReadStart(start)
                        };
                        self.delivery.effects = self.mode.candidates(&self.ctx, stream, write);
                        self.push(&self.at(slot)?, event)?;
                    }
                    _ => {}
                }
                self.expect(slot, &op)?;
                self.end_turn()?;
            }
            Op::Drop { stream, write } => {
                let at = self.here()?;
                let name = end_name(slot, a);
                let event = if write {
                    Event::GuestWritableDrop(name)
                } else {
                    Event::GuestReadableDrop(name)
                };
                // A reader drop can change a pending Completed(n) to Dropped(n).
                // Collect exactly the host lines that precede this drop in the DAG.
                M::publish_due(self)?;
                self.delivery.effects = self.mode.candidates(&self.ctx, stream, write);
                self.push(&at, event)?;
            }
            Op::SetNew | Op::SetDrop | Op::Join | Op::SubtaskDrop => {
                fail!("set changes have only an after hook")
            }
            Op::Poll => M::publish_due(self)?,
            Op::Lower => fail!("an async lowering has no before hook"),
            Op::Other(name) => fail!("{name} is not supported yet"),
        }
        Ok(())
    }

    pub fn after(
        &mut self,
        site: u32,
        thread: u32,
        a: u32,
        b: u32,
        c: u32,
        result: u64,
    ) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        // Set operations do not switch tasks. They can also occur in synchronous exports.
        let key = |handle| Slot::new(slot.instance, handle);
        match site.op {
            Op::SetNew => {
                let set = format!("#set-{}", self.next_set);
                self.next_set += 1;
                self.sets.insert(key(result as u32), set.clone());
                return self.push_in_set(&self.here()?, Event::WaitableSetNew, Some(set));
            }
            Op::SetDrop => {
                let Some(set) = self.sets.remove(&key(a)) else {
                    fail!("unknown waitable set {a}");
                };
                return self.push_in_set(&self.here()?, Event::WaitableSetDrop, Some(set));
            }
            Op::SubtaskDrop => {
                // Dropping a waitable implicitly detaches it, even after delivery.
                if let Some((subtask, true)) = self.subtask_handles.remove(&key(a)) {
                    return self.push(&self.here()?, Event::WaitableJoin(subtask.to_string()));
                }
                return Ok(());
            }
            Op::Join => {
                let set = match b {
                    0 => None,
                    _ => Some(self.set_name(key(b))?),
                };
                let name = match self.subtask_handles.get_mut(&key(a)) {
                    Some((subtask, joined)) => {
                        *joined = set.is_some();
                        subtask.to_string()
                    }
                    None => end_name(slot, a),
                };
                return self.push_in_set(&self.here()?, Event::WaitableJoin(name), set);
            }
            _ => {}
        }
        // What returned to the guest starts or continues its turn, but for a lift or a callback,
        // which returned to the runtime.
        self.current = Some(slot);
        match site.op {
            Op::Lift | Op::Callback => {
                let at = self.at(slot)?;
                let code = match result & 0xf {
                    EXIT => CallbackCode::Exit,
                    YIELD => CallbackCode::Yield,
                    WAIT => CallbackCode::Wait,
                    code => fail!("callback code {code} is not supported yet"),
                };
                let set = if code == CallbackCode::Wait {
                    Some(self.set_name(key((result >> 4) as u32))?)
                } else {
                    None
                };
                if let Some(name) = &set {
                    self.callback_sets.insert(slot, name.clone());
                }
                self.push_in_set(&at, Event::CallbackCode(code), set)?;
                match code {
                    CallbackCode::Exit => label::close(&mut self.ctx, at.task.as_ref().unwrap())?,
                    // The runtime calls the callback back, which is the thread's next line.
                    CallbackCode::Wait | CallbackCode::Yield => self.expect(slot, &Op::Callback)?,
                }
                self.end_turn()?;
            }
            Op::Lower => {
                self.lowered(&site, slot, result)?;
            }
            Op::LowerSync => {
                self.sync_caller = None;
                let Some(subtask) = self.call_of(slot, State::Blocked) else {
                    fail!("the guest called {:?}, which no proxy saw", site.functions);
                };
                self.returned(&subtask)?;
            }
            Op::Yield => {
                let at = self.at(slot)?;
                self.push(&at, Event::ThreadYield)?;
            }
            Op::Copy {
                write,
                stream,
                sync,
            } => {
                if sync {
                    M::publish_due(self)?;
                }
                let copy = GuestCopy {
                    end: end_name(slot, a),
                    len: stream.then_some(c),
                    result: copy_outcome(result)?,
                };
                let event = if write {
                    Event::Write(copy)
                } else {
                    Event::Read(copy)
                };
                let at = self.at(slot)?;
                self.delivery.effects = self.mode.candidates(&self.ctx, stream, write);
                self.push(&at, event)?;
            }
            Op::Cancel { write, stream } => {
                let cancel = GuestCancel {
                    end: end_name(slot, a),
                    result: copy_outcome(result)?,
                };
                let event = match write {
                    true => Event::CancelWrite(cancel),
                    false => Event::CancelRead(cancel),
                };
                let at = self.at(slot)?;
                self.delivery.effects = self.mode.candidates(&self.ctx, stream, write);
                self.push(&at, event)?;
            }
            Op::SubtaskCancel => {
                let at = self.at(slot)?;
                let subtask = self.source(slot, EVENT_SUBTASK, a)?;
                let result = match result {
                    BLOCKED => CancelReturn::Blocked,
                    r => match self.ended(&subtask, r as u32)? {
                        Some(returned) => CancelReturn::Returned(returned),
                        None if r as u32 == CANCELLED_BEFORE_STARTED => {
                            CancelReturn::CancelledBeforeStarted
                        }
                        None => CancelReturn::CancelledBeforeReturned,
                    },
                };
                let cancel = SubtaskCancel {
                    subtask: subtask.to_string(),
                    result,
                };
                self.push(&at, Event::SubtaskCancel(cancel))?;
            }
            Op::SetNew | Op::SetDrop | Op::Join | Op::SubtaskDrop => unreachable!(),
            Op::TaskReturn | Op::Wait | Op::Poll | Op::Drop { .. } => {
                fail!("{:?} has no after hook", site.op)
            }
            Op::Other(name) => fail!("{name} is not supported yet"),
        }
        Ok(())
    }

    /// An async lowering by `caller` returned `result` to the guest: its state and subtask
    /// handle.
    fn lowered(&mut self, site: &Site, caller: Slot, result: u64) -> Result<(), Error> {
        let (state, handle) = ((result & 0xf) as u32, (result >> 4) as u32);
        let external = !site.functions.is_empty();
        let subtask = match self.call_of(caller, State::InCall) {
            Some(subtask) => subtask,
            // The host returned at once, and `ret` gave the guest its result.
            None if external && state == RETURNED => return Ok(()),
            None if external => fail!("the guest called {:?}, which no proxy saw", site.functions),
            // A callee whose lift has no hooks.
            None => self.open_call(None, vec![], false)?,
        };
        match state {
            RETURNED => self.returned(&subtask),
            STARTED => {
                self.calls.get_mut(&subtask).unwrap().state = State::Started;
                let handle = Slot::new(caller.instance, handle);
                label::attach(&mut self.ctx, &subtask, Location::GuestHandle(handle))?;
                self.subtask_handles.insert(handle, (subtask, false));
                Ok(())
            }
            _ => fail!("subtask state {state} is not supported yet"),
        }
    }

    /// After a wait or a poll: the event the guest got.
    pub fn event(
        &mut self,
        site: u32,
        thread: u32,
        set: u32,
        code: u32,
        payload: (u32, u32),
    ) -> Result<(), Error> {
        let (site, slot) = self.site(site, thread)?;
        self.current = Some(slot);
        let at = self.at(slot)?;
        let ready = self.delivered(slot, code, payload.0, payload.1)?;
        let event = match (site.op, ready) {
            (Op::Wait, Some(ready)) => Event::WaitableSetWaitRet(ready),
            (Op::Wait, None) => fail!("a wait returned no event"),
            (Op::Poll, ready) => Event::WaitableSetPoll(ready),
            (op, _) => fail!("{op:?} has no event hook"),
        };
        let set = self.set_name(Slot::new(slot.instance, set))?;
        self.push_in_set(&at, event, Some(set))
    }

    /// The label of the object an event is about.
    fn source(&self, slot: Slot, code: u32, index: u32) -> Result<Subtask, Error> {
        if code != EVENT_SUBTASK {
            fail!("event code {code} is not supported yet");
        }
        match label::label_of(
            &self.ctx,
            Location::GuestHandle(Slot::new(slot.instance, index)),
        ) {
            Some(label) => Ok(label),
            None => fail!(
                "the guest got an event of handle {index} in instance {}, which is no subtask the trace knows",
                slot.instance
            ),
        }
    }

    /// The event `code` with payload `p1`, `p2` that the guest's thread `slot` got by a wait, a
    /// poll or a callback, none for `EVENT_NONE`, and the candidate ends in `effects`. A
    /// subtask's event retires its label.
    fn delivered(
        &mut self,
        slot: Slot,
        code: u32,
        p1: u32,
        p2: u32,
    ) -> Result<Option<Ready>, Error> {
        if code == EVENT_NONE {
            return Ok(None);
        }
        if let EVENT_STREAM_READ..=EVENT_FUTURE_WRITE = code {
            let ready = Ready {
                source: end_name(slot, p1),
                event: copy_event(code, p2)?,
            };
            let stream = matches!(code, EVENT_STREAM_READ | EVENT_STREAM_WRITE);
            let write = matches!(code, EVENT_STREAM_WRITE | EVENT_FUTURE_WRITE);
            self.delivery.effects = self.mode.candidates(&self.ctx, stream, write);
            return Ok(Some(ready));
        }
        let subtask = self.source(slot, code, p1)?;
        let event = match self.ended(&subtask, p2)? {
            Some(returned) => WaitableEvent::Subtask(returned),
            None if p2 == CANCELLED_BEFORE_RETURNED => WaitableEvent::SubtaskCancelled,
            None => fail!("a subtask event has state {p2}"),
        };
        let ready = Ready {
            source: subtask.to_string(),
            event,
        };
        Ok(Some(ready))
    }

    /// The guest learned that `subtask` ended in `state`, by an event or by its cancel: retires
    /// it, and returns its result if it returned, or none if it was cancelled.
    fn ended(&mut self, subtask: &Subtask, state: u32) -> Result<Option<Returned>, Error> {
        let returned = match state {
            RETURNED => {
                let call = self.calls.remove(subtask).unwrap();
                let ret = match (call.external, call.result) {
                    (true, Some(ret)) => ret,
                    (true, None) => {
                        fail!("{subtask} was delivered before the host gave its result")
                    }
                    // No proxy sees a call between two instances of the guest.
                    (false, _) => None,
                };
                self.delivery = call.delivery;
                Some(Returned { ret })
            }
            CANCELLED_BEFORE_STARTED | CANCELLED_BEFORE_RETURNED => {
                self.calls.remove(subtask);
                self.mode.cancelled(subtask);
                None
            }
            state => fail!("subtask state {state} is not supported yet"),
        };
        label::close(&mut self.ctx, subtask)?;
        Ok(returned)
    }
}
