// The stream relays of `relay.rs`, included after it when the proxy's world has streams.

use crate::bindings::wit_stream::StreamPayload;
use wit_bindgen::rt::async_support::{StreamReader, StreamVtable};

/// Relays the stream whose readable end `end` crosses the proxy now: returns the readable end
/// to pass on in its place.
pub(crate) fn stream<T>(end: StreamReader<T>) -> StreamReader<T::Output>
where
    T: StreamPayload + ToProxy + Relate + ValueTyped,
    T::Output: StreamPayload,
{
    let label = take_label(end.handle());
    let related = label.is_some();
    let (end, label) = stream_for(end, label, __sender());
    if !related {
        put_label(end.handle(), label);
    }
    end
}

/// Relays the stream of the readable end `end` that `sender` sends, `label`, or a new one: returns
/// the readable end to pass on in its place, and the label. The exports proxy's ends come here
/// through `proxy:conversion`.
pub(crate) fn stream_for<T>(
    end: StreamReader<T>,
    label: Option<String>,
    sender: Sender,
) -> (StreamReader<T::Output>, String)
where
    T: StreamPayload + ToProxy + Relate + ValueTyped,
    T::Output: StreamPayload,
{
    let kind = Kind::Stream;
    let label = label.unwrap_or_else(|| open(&kind, sender));
    let from = end.take_handle();
    let pair = unsafe { (<T::Output as StreamPayload>::VTABLE.new)() };
    let (reader, to) = (pair as u32, (pair >> 32) as u32);
    let (src, dst) = (T::VTABLE, <T::Output as StreamPayload>::VTABLE);
    spawn(Box::new(StreamRelay::<T> {
        side: Side {
            label: label.clone(),
            kind,
            from_guest: matches!(sender, Sender::Guest),
        },
        from,
        to,
        read: Buffer::new(src.layout, CAPACITY),
        write: Buffer::new(dst.layout, CAPACITY),
        waves: Vec::new(),
        len: 0,
        off: 0,
        reading: true,
        src_done: false,
        dst_done: false,
        _t: std::marker::PhantomData,
    }));
    (StreamReader::new(reader, dst), label)
}

struct StreamRelay<T: StreamPayload + ToProxy + ValueTyped>
where
    T::Output: StreamPayload,
{
    side: Side,
    /// The end the relay reads, of `T`, and the one it writes, of `T::Output`.
    from: u32,
    to: u32,
    read: Buffer,
    /// The items read and not yet all written: `len` of them, lowered, `off` written.
    write: Buffer,
    /// Their WAVE, for the lines of a write to the guest.
    waves: Vec<Value>,
    len: usize,
    off: usize,
    /// Whether the pending or next operation is a read.
    reading: bool,
    /// The writer of `from` dropped its end, or the reader of `to` its.
    src_done: bool,
    dst_done: bool,
    _t: std::marker::PhantomData<T>,
}

impl<T> StreamRelay<T>
where
    T: StreamPayload + ToProxy + Relate + ValueTyped,
    T::Output: StreamPayload,
{
    fn src(&self) -> &'static StreamVtable<T> {
        T::VTABLE
    }
    fn dst(&self) -> &'static StreamVtable<T::Output> {
        <T::Output as StreamPayload>::VTABLE
    }

    /// A read of `from` ended with `st`: converts the items, for the writes.
    fn read_done(&mut self, st: u32) {
        let (count, result) = ((st >> 4) as usize, st & 0xf);
        let src = self.src();
        let items: Vec<T> = (0..count)
            .map(|i| {
                let ptr = self.read.at(src.layout, i);
                match src.lift {
                    Some(lift) => unsafe { lift(ptr) },
                    None => unsafe { std::ptr::read(ptr as *const T) },
                }
            })
            .collect();
        let sender = self.side.sender();
        self.waves = waves(&items, sender);
        if self.side.from_guest {
            let items = Some(list::<T>(&self.waves));
            self.side.note(|end| Note::Done {
                end,
                count: count as u32,
                items,
                result,
            });
        }
        if result == DROPPED {
            self.src_done = true;
            if self.side.from_guest {
                self.side.guest_dropped();
            }
        }
        __set_sender(sender);
        let dst = self.dst();
        for (i, item) in items.into_iter().enumerate() {
            let ptr = self.write.at(dst.layout, i);
            let item = item.to_proxy();
            match dst.lower {
                Some(lower) => unsafe { lower(item, ptr) },
                None => unsafe { std::ptr::write(ptr as *mut T::Output, item) },
            }
        }
        (self.len, self.off) = (count, 0);
        // Nothing to write after an empty read.
        self.reading = count == 0;
    }

    /// A write to `to` ended with `st`.
    fn write_done(&mut self, st: u32) {
        let (count, result) = ((st >> 4) as usize, st & 0xf);
        let dst = self.dst();
        // The written items' lists are the reader's now: free ours.
        if let Some(dealloc) = dst.dealloc_lists {
            for i in self.off..self.off + count {
                unsafe { dealloc(self.write.at(dst.layout, i)) };
            }
        }
        if !self.side.from_guest {
            self.side.note(|end| Note::Done {
                end,
                count: count as u32,
                items: None,
                result,
            });
        }
        self.off += count;
        if result == DROPPED {
            self.dst_done = true;
            if !self.side.from_guest {
                self.side.guest_dropped();
            }
            // The items the reader didn't take are still ours.
            for i in self.off..self.len {
                let ptr = self.write.at(dst.layout, i);
                match dst.lift {
                    Some(lift) => drop(unsafe { lift(ptr) }),
                    None => drop(unsafe { std::ptr::read(ptr as *const T::Output) }),
                }
            }
            self.off = self.len;
        }
        if self.off == self.len {
            self.reading = true;
        }
    }
}

impl<T> Job for StreamRelay<T>
where
    T: StreamPayload + ToProxy + Relate + ValueTyped,
    T::Output: StreamPayload,
{
    fn step(&mut self, done: Option<u32>) -> Option<u32> {
        if let Some(st) = done {
            if self.reading {
                self.read_done(st);
            } else {
                self.write_done(st);
            }
        }
        loop {
            if self.dst_done || (self.reading && self.src_done) {
                return None;
            }
            if self.reading {
                if self.side.from_guest {
                    self.side.note(|end| Note::Read {
                        end,
                        capacity: CAPACITY as u32,
                    });
                }
                let ptr = self.read.at(self.src().layout, 0);
                let st = unsafe { (self.src().start_read)(self.from, ptr, CAPACITY) };
                if st == BLOCKED {
                    return Some(self.from);
                }
                self.read_done(st);
            } else {
                if !self.side.from_guest {
                    let items = list::<T>(&self.waves[self.off..]);
                    self.side.note(|end| Note::Write { end, items });
                }
                let dst = self.dst();
                let ptr = self.write.at(dst.layout, self.off);
                let st = unsafe { (dst.start_write)(self.to, ptr, self.len - self.off) };
                if st == BLOCKED {
                    return Some(self.to);
                }
                self.write_done(st);
            }
        }
    }

    fn finish(&mut self) {
        unsafe { (self.src().drop_readable)(self.from) };
        unsafe { (self.dst().drop_writable)(self.to) };
        self.side.relay_drops();
    }
}
