// The future relays of `relay.rs`, included after it when the proxy's world has futures.

use crate::bindings::wit_future::FuturePayload;
use wit_bindgen::rt::async_support::{FutureReader, FutureVtable};

/// Relays the future whose readable end `end` crosses the proxy now: returns the readable end
/// to pass on in its place.
pub(crate) fn future<T>(end: FutureReader<T>) -> FutureReader<T::Output>
where
    T: FuturePayload + ToProxy + Relate + ValueTyped,
    T::Output: FuturePayload,
{
    let label = take_label(end.handle());
    let related = label.is_some();
    let (end, label) = future_for(end, label, __sender());
    if !related {
        put_label(end.handle(), label);
    }
    end
}

/// Relays the future of the readable end `end` that `sender` sends, `label`, or a new one: returns
/// the readable end to pass on in its place, and the label. The exports proxy's ends come here
/// through `proxy:conversion`.
pub(crate) fn future_for<T>(
    end: FutureReader<T>,
    label: Option<String>,
    sender: Sender,
) -> (FutureReader<T::Output>, String)
where
    T: FuturePayload + ToProxy + Relate + ValueTyped,
    T::Output: FuturePayload,
{
    let kind = Kind::Future;
    let label = label.unwrap_or_else(|| open(&kind, sender));
    let from = end.take_handle();
    let dst = <T::Output as FuturePayload>::VTABLE;
    let pair = unsafe { (dst.new)() };
    let (reader, to) = (pair as u32, (pair >> 32) as u32);
    spawn(Box::new(FutureRelay::<T> {
        side: Side {
            label: label.clone(),
            kind,
            from_guest: matches!(sender, Sender::Guest),
        },
        from,
        to,
        read: Buffer::new(T::VTABLE.layout, 1),
        write: Buffer::new(dst.layout, 1),
        wave: Vec::new(),
        state: State::Read,
        _t: std::marker::PhantomData,
    }));
    (unsafe { FutureReader::new(reader, dst) }, label)
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// The read of `from` is next, or pending.
    Read,
    /// The write of the value to `to` is next, or pending.
    Write,
    Done,
}

struct FutureRelay<T> {
    side: Side,
    from: u32,
    to: u32,
    read: Buffer,
    /// The value, lowered for `to`.
    write: Buffer,
    wave: Vec<Value>,
    state: State,
    _t: std::marker::PhantomData<T>,
}

impl<T> FutureRelay<T>
where
    T: FuturePayload + ToProxy + Relate + ValueTyped,
    T::Output: FuturePayload,
{
    fn src(&self) -> &'static FutureVtable<T> {
        T::VTABLE
    }
    fn dst(&self) -> &'static FutureVtable<T::Output> {
        <T::Output as FuturePayload>::VTABLE
    }

    /// The read of `from` ended with the result `result`.
    fn read_done(&mut self, result: u32) {
        if result == DROPPED {
            if self.side.from_guest {
                self.side.note(|end| Note::Done {
                    end,
                    count: 0,
                    items: None,
                    result,
                });
                self.side.guest_dropped();
            }
            self.state = State::Done;
            return;
        }
        let value = unsafe { (self.src().lift)(self.read.at(self.src().layout, 0)) };
        let sender = self.side.sender();
        self.wave = waves(std::slice::from_ref(&value), sender);
        if self.side.from_guest {
            let items = Some(list::<T>(&self.wave));
            self.side.note(|end| Note::Done {
                end,
                count: 1,
                items,
                result,
            });
        }
        __set_sender(sender);
        let dst = self.dst();
        unsafe { (dst.lower)(value.to_proxy(), self.write.at(dst.layout, 0)) };
        self.state = State::Write;
    }

    /// The write to `to` ended with the result `result`.
    fn write_done(&mut self, result: u32) {
        let dst = self.dst();
        let ptr = self.write.at(dst.layout, 0);
        if result == DROPPED {
            // The value is still ours.
            drop(unsafe { (dst.lift)(ptr) });
        } else {
            unsafe { (dst.dealloc_lists)(ptr) };
        }
        if !self.side.from_guest {
            let count = u32::from(result != DROPPED);
            self.side.note(|end| Note::Done {
                end,
                count,
                items: None,
                result,
            });
            if result == DROPPED {
                self.side.guest_dropped();
            }
        }
        self.state = State::Done;
    }
}

impl<T> Job for FutureRelay<T>
where
    T: FuturePayload + ToProxy + Relate + ValueTyped,
    T::Output: FuturePayload,
{
    fn step(&mut self, done: Option<u32>) -> Option<u32> {
        if let Some(st) = done {
            match self.state {
                State::Read => self.read_done(st & 0xf),
                State::Write => self.write_done(st & 0xf),
                State::Done => unreachable!("a done relay waits on nothing"),
            }
        }
        loop {
            match self.state {
                State::Read => {
                    if self.side.from_guest {
                        self.side.note(|end| Note::Read { end, capacity: 1 });
                    }
                    let ptr = self.read.at(self.src().layout, 0);
                    let st = unsafe { (self.src().start_read)(self.from, ptr) };
                    if st == BLOCKED {
                        return Some(self.from);
                    }
                    self.read_done(st & 0xf);
                }
                State::Write => {
                    if !self.side.from_guest {
                        let items = list::<T>(&self.wave);
                        self.side.note(|end| Note::Write { end, items });
                    }
                    let dst = self.dst();
                    let ptr = self.write.at(dst.layout, 0);
                    let st = unsafe { (dst.start_write)(self.to, ptr) };
                    if st == BLOCKED {
                        return Some(self.to);
                    }
                    self.write_done(st & 0xf);
                }
                State::Done => return None,
            }
        }
    }

    fn finish(&mut self) {
        unsafe { (self.src().drop_readable)(self.from) };
        unsafe { (self.dst().drop_writable)(self.to) };
        self.side.relay_drops();
    }
}
