// The future mocks of `mock.rs`, included after it when the proxy's world has futures.

use crate::bindings::wit_future::FuturePayload;
use wit_bindgen::rt::async_support::FutureReader;

/// The mock of the future `label` the guest gets: returns the readable end.
pub(crate) fn future<T: FuturePayload + Item>(label: &str) -> FutureReader<T> {
    let pair = unsafe { (T::VTABLE.new)() };
    let (reader, writer) = (pair as u32, (pair >> 32) as u32);
    FutureMock::<T>::register(End::new(label, &Kind::Future, true, writer));
    unsafe { FutureReader::new(reader, T::VTABLE) }
}

/// The mock of the future `label` whose readable end `end` the guest sends: takes the end.
pub(crate) fn take_future<T: FuturePayload + Item>(end: &FutureReader<T>, label: &str) {
    FutureMock::<T>::register(End::new(label, &Kind::Future, false, end.take_handle()));
}

struct FutureMock<T> {
    end: End,
    /// The value of the pending write, lowered, or the room of the pending read.
    buf: Buffer,
    _t: std::marker::PhantomData<T>,
}

impl<T: FuturePayload + Item> FutureMock<T> {
    fn register(end: End) {
        register(
            end.name(),
            FutureMock::<T> {
                end,
                buf: Buffer::new(T::VTABLE.layout, 1),
                _t: std::marker::PhantomData,
            },
        );
    }
    fn ptr(&mut self) -> *mut u8 {
        self.buf.at(T::VTABLE.layout, 0)
    }
}

impl<T: FuturePayload + Item> abi_proxy::MockEnd for FutureMock<T> {
    fn write(&mut self, items: &str) {
        let mut items = list::<T>(items);
        if items.len() != 1 {
            __fail(format!(
                "a future's write has one value, the trace has {}",
                items.len()
            ));
        }
        let ptr = self.ptr();
        unsafe { (T::VTABLE.lower)(items.remove(0), ptr) };
        let st = unsafe { (T::VTABLE.start_write)(self.end.handle, ptr) };
        self.end.started(st);
    }

    fn read(&mut self, _capacity: u32) {
        let st = unsafe { (T::VTABLE.start_read)(self.end.handle, self.ptr()) };
        self.end.started(st);
    }

    fn done(&mut self) -> Option<(u32, Option<String>, u32)> {
        let result = self.end.done()? & 0xf;
        let vt = T::VTABLE;
        let ptr = self.ptr();
        if self.end.writes {
            // The value is the reader's now, unless the reader dropped its end.
            match result {
                DROPPED => drop(unsafe { (vt.lift)(ptr) }),
                _ => unsafe { (vt.dealloc_lists)(ptr) },
            }
            return Some((u32::from(result != DROPPED), None, result));
        }
        if result == DROPPED {
            return Some((0, None, result));
        }
        let value = unsafe { (vt.lift)(ptr) };
        Some((1, Some(waves(std::slice::from_ref(&value))), result))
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
