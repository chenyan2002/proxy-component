// The stream mocks of `mock.rs`, included after it when the proxy's world has streams.

use crate::bindings::wit_stream::StreamPayload;
use wit_bindgen::rt::async_support::StreamReader;

/// The mock of the stream `label` the guest gets: returns the readable end.
pub(crate) fn stream<T: StreamPayload + Item>(label: &str) -> StreamReader<T> {
    let pair = unsafe { (T::VTABLE.new)() };
    let (reader, writer) = (pair as u32, (pair >> 32) as u32);
    StreamMock::<T>::register(End::new(label, &Kind::Stream, true, writer));
    StreamReader::new(reader, T::VTABLE)
}

/// The mock of the stream `label` whose readable end `end` the guest sends: takes the end.
pub(crate) fn take_stream<T: StreamPayload + Item>(end: &StreamReader<T>, label: &str) {
    StreamMock::<T>::register(End::new(label, &Kind::Stream, false, end.take_handle()));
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
    fn ptr(&mut self, i: usize) -> *mut u8 {
        self.buf.at(T::VTABLE.layout, i)
    }
}

impl<T: StreamPayload + Item> abi_proxy::MockEnd for StreamMock<T> {
    fn write(&mut self, items: &str) {
        let vt = T::VTABLE;
        let items = list::<T>(items);
        (self.buf, self.len) = (Buffer::new(vt.layout, items.len()), items.len());
        for (i, item) in items.into_iter().enumerate() {
            let ptr = self.ptr(i);
            match vt.lower {
                Some(lower) => unsafe { lower(item, ptr) },
                None => unsafe { std::ptr::write(ptr as *mut T, item) },
            }
        }
        let st = unsafe { (vt.start_write)(self.end.handle, self.ptr(0), self.len) };
        self.end.started(st);
    }

    fn read(&mut self, capacity: u32) {
        let vt = T::VTABLE;
        (self.buf, self.len) = (Buffer::new(vt.layout, capacity as usize), capacity as usize);
        let st = unsafe { (vt.start_read)(self.end.handle, self.ptr(0), self.len) };
        self.end.started(st);
    }

    fn done(&mut self) -> Option<(u32, Option<String>, u32)> {
        let st = self.end.done()?;
        let (count, result) = ((st >> 4) as usize, st & 0xf);
        let vt = T::VTABLE;
        let lift = |ptr: *mut u8| match vt.lift {
            Some(lift) => unsafe { lift(ptr) },
            None => unsafe { std::ptr::read(ptr as *const T) },
        };
        if self.end.writes {
            // The written items' lists are the reader's now; the others are still ours.
            for i in 0..self.len {
                let ptr = self.ptr(i);
                if i >= count {
                    drop(lift(ptr));
                } else if let Some(dealloc) = vt.dealloc_lists {
                    unsafe { dealloc(ptr) };
                }
            }
            return Some((count as u32, None, result));
        }
        let items: Vec<T> = (0..count).map(|i| lift(self.ptr(i))).collect();
        Some((count as u32, Some(waves(&items)), result))
    }

    fn drop_end(self: Box<Self>) {
        let vt = T::VTABLE;
        match self.end.writes {
            true => unsafe { (vt.drop_writable)(self.end.handle) },
            false => unsafe { (vt.drop_readable)(self.end.handle) },
        }
        self.end.dropped();
    }
}
