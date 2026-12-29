// The stream mocks of `mock.rs`, included after it when the proxy's world has streams.

use crate::bindings::wit_stream::StreamPayload;
use wit_bindgen::rt::async_support::StreamReader;

/// The mock of the stream `label` the guest gets: returns the readable end.
pub(crate) fn stream<T: StreamPayload + Item>(label: &str) -> StreamReader<T> {
    let (reader, writer) = ends(unsafe { (T::VTABLE.new)() });
    StreamMock::<T>::register(End::new(label, &Kind::Stream, false, writer));
    StreamReader::new(reader, T::VTABLE)
}

/// The mock of the stream `label` whose readable end `end` the guest sends: takes the end.
pub(crate) fn take_stream<T: StreamPayload + Item>(end: &StreamReader<T>, label: &str) {
    StreamMock::<T>::register(End::new(label, &Kind::Stream, true, end.take_handle()));
}

struct StreamMock<T> {
    end: End,
    /// The items of the pending write, lowered, or the room of the pending read.
    buf: Buffer,
    len: usize,
    _t: std::marker::PhantomData<T>,
}

impl<T: StreamPayload + Item> StreamMock<T> {
    fn register(end: End) {
        let layout = T::VTABLE.layout;
        register(
            end.name(),
            StreamMock::<T> {
                end,
                buf: Buffer::new(layout, 0),
                len: 0,
                _t: std::marker::PhantomData,
            },
        );
    }
}

impl<T: StreamPayload + Item> abi_proxy::MockEnd for StreamMock<T> {
    fn readable(&self) -> bool {
        self.end.guest_writes
    }

    fn write(&mut self, items: &str) {
        let vt = T::VTABLE;
        let items = parse::<T>(items);
        (self.buf, self.len) = (Buffer::new(vt.layout, items.len()), items.len());
        for (i, item) in items.into_iter().enumerate() {
            unsafe { lower(vt, item, self.buf.at(i)) };
        }
        let st = unsafe { (vt.start_write)(self.end.handle, self.buf.at(0), self.len) };
        self.end.started(st);
    }

    fn read(&mut self, capacity: u32) {
        let vt = T::VTABLE;
        (self.buf, self.len) = (Buffer::new(vt.layout, capacity as usize), capacity as usize);
        let st = unsafe { (vt.start_read)(self.end.handle, self.buf.at(0), self.len) };
        self.end.started(st);
    }

    fn poll_write(&mut self) {
        if !self.end.guest_writes {
            self.end.poll();
        }
    }

    fn done(&mut self, cancel: bool) -> Option<(u32, Option<String>, u32)> {
        let vt = T::VTABLE;
        let st = self.end.done(cancel, vt.cancel_read, vt.cancel_write)?;
        let (count, result) = ((st >> 4) as usize, st & 0xf);
        if !self.end.guest_writes {
            // The written items' lists are the reader's now; the others are still ours.
            for i in 0..self.len {
                let ptr = self.buf.at(i);
                if i >= count {
                    drop(unsafe { lift(vt, ptr) });
                } else if let Some(dealloc) = vt.dealloc_lists {
                    unsafe { dealloc(ptr) };
                }
            }
            return Some((count as u32, None, result));
        }
        let items: Vec<T> = (0..count)
            .map(|i| unsafe { lift(vt, self.buf.at(i)) })
            .collect();
        Some((count as u32, Some(written(&items)), result))
    }

    fn drop_end(self: Box<Self>) {
        let vt = T::VTABLE;
        match self.end.guest_writes {
            true => unsafe { (vt.drop_readable)(self.end.handle) },
            false => unsafe { (vt.drop_writable)(self.end.handle) },
        }
        self.end.dropped();
    }
}
