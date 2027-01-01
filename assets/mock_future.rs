// The future mocks of `mock.rs`, included after it when the proxy's world has futures.

use crate::bindings::wit_future::FuturePayload;
use wit_bindgen::rt::async_support::FutureReader;

/// The mock of the future `label` the guest gets: returns the readable end.
pub(crate) fn future<T: FuturePayload + Item>(label: &str) -> FutureReader<T> {
    let (reader, writer) = ends(unsafe { (T::VTABLE.new)() });
    FutureMock::<T>::register(End::new(label, &Kind::Future, false, writer));
    unsafe { FutureReader::new(reader, T::VTABLE) }
}

/// The mock of the future `label` whose readable end `end` the guest sends: takes the end.
pub(crate) fn take_future<T: FuturePayload + Item>(end: &FutureReader<T>, label: &str) {
    FutureMock::<T>::register(End::new(label, &Kind::Future, true, end.take_handle()));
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
}

impl<T: FuturePayload + Item> abi_proxy::MockEnd for FutureMock<T> {
    fn readable(&self) -> bool {
        self.end.guest_writes
    }

    fn write(&mut self, items: &str) {
        let mut items = parse::<T>(items);
        if items.len() != 1 {
            __fail(format!(
                "a future's write has one value, the trace has {}",
                items.len()
            ));
        }
        let ptr = self.buf.at(0);
        unsafe { (T::VTABLE.lower)(items.remove(0), ptr) };
        let st = unsafe { (T::VTABLE.start_write)(self.end.handle, ptr) };
        self.end.started(st);
    }

    fn read(&mut self, _capacity: u32) {
        let st = unsafe { (T::VTABLE.start_read)(self.end.handle, self.buf.at(0)) };
        self.end.started(st);
    }

    fn done(&mut self, cancel: bool) -> Option<(u32, Option<String>, u32)> {
        let vt = T::VTABLE;
        let result = self.end.done(cancel, vt.cancel_read, vt.cancel_write)? & 0xf;
        const COMPLETED: u32 = 0;
        let completed = result == COMPLETED;
        let ptr = self.buf.at(0);
        if !self.end.guest_writes {
            // The value is still ours on cancellation or a reader drop.
            if completed {
                unsafe { (vt.dealloc_lists)(ptr) };
            } else {
                drop(unsafe { (vt.lift)(ptr) });
            }
            return Some((u32::from(completed), None, result));
        }
        if !completed {
            return Some((0, Some(written::<T>(&[])), result));
        }
        let value = unsafe { (vt.lift)(ptr) };
        Some((1, Some(written(std::slice::from_ref(&value))), result))
    }

    fn drop_end(self: Box<Self>) {
        let vt = T::VTABLE;
        match self.end.guest_writes {
            true => unsafe { (vt.drop_readable)(self.end.handle) },
            false => {
                // An unwritten future can close once its writer has received
                // the reader's drop. No copy was started, so there is no HostDone.
                if self.end.status.is_none() && self.end.poll_event() == Some(DROPPED) {
                    dropped(&self.end.label, EndKind::Readable);
                }
                unsafe { (vt.drop_writable)(self.end.handle) };
            }
        }
        self.end.dropped();
    }
}
