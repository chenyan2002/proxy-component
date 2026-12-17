//! Raw stream and future operations from sync exports of a wit-bindgen proxy. Each `begin`
//! starts an operation through the payload's vtable, which blocks, and joins its end to a
//! private waitable set. The matching `collect` export, called later, polls that set for the
//! completion. None of it uses wit-bindgen's async runtime.
use std::cell::Cell;

mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "proxy" });
}
use bindings::wit_future::FuturePayload;
use bindings::wit_stream::StreamPayload;
use wit_bindgen::rt::async_support::{FutureReader, StreamReader};

#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[waitable-set-new]"]
    fn set_new() -> u32;
    #[link_name = "[waitable-join]"]
    fn join(waitable: u32, set: u32);
    #[link_name = "[waitable-set-poll]"]
    fn set_poll(set: u32, event: *mut [u32; 2]) -> u32;
}

thread_local! {
    static SET: Cell<u32> = const { Cell::new(0) };
    /// The end with an operation in flight, and its buffer.
    static END: Cell<(u32, *mut u8)> = const { Cell::new((0, std::ptr::null_mut())) };
}

fn set() -> u32 {
    SET.with(|s| {
        if s.get() == 0 {
            s.set(unsafe { set_new() });
        }
        s.get()
    })
}

/// Joins `end` to the private set and keeps it, with `buf`, for `collect`.
fn park(end: u32, buf: *mut u8) {
    unsafe { join(end, set()) };
    END.with(|e| e.set((end, buf)));
}

/// Polls the private set: (event code, the event's end matches the parked one, payload).
fn poll() -> (u32, bool, u32) {
    let mut event = [0u32; 2];
    let code = unsafe { set_poll(set(), &mut event) };
    let (end, _) = END.with(|e| e.get());
    (code, event[0] == end, event[1])
}

fn buffer(n: usize) -> *mut u8 {
    Box::leak(vec![0u8; n.max(4)].into_boxed_slice()).as_mut_ptr()
}

struct Proxy;

impl bindings::Guest for Proxy {
    fn begin_read(s: StreamReader<u8>, n: u32) -> u32 {
        let end = s.take_handle();
        let buf = buffer(n as usize);
        let status = unsafe { (<u8 as StreamPayload>::VTABLE.start_read)(end, buf, n as usize) };
        park(end, buf);
        status
    }

    fn collect_read() -> Vec<u8> {
        let (code, same, payload) = poll();
        let (end, buf) = END.with(|e| e.get());
        let count = (payload >> 4) as usize;
        let mut out = vec![code as u8, same as u8, count as u8];
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(buf, count) });
        unsafe { (<u8 as StreamPayload>::VTABLE.drop_readable)(end) };
        out
    }

    fn open_write() -> StreamReader<u8> {
        let (writer, reader) = bindings::wit_stream::new::<u8>();
        let end = writer.handle();
        std::mem::forget(writer);
        let buf = buffer(3);
        unsafe { std::ptr::copy_nonoverlapping([1u8, 2, 3].as_ptr(), buf, 3) };
        let status = unsafe { (<u8 as StreamPayload>::VTABLE.start_write)(end, buf, 3) };
        assert_eq!(status, u32::MAX, "the write did not block");
        park(end, buf);
        reader
    }

    fn collect_write() -> u32 {
        let (code, same, payload) = poll();
        let (end, _) = END.with(|e| e.get());
        unsafe { (<u8 as StreamPayload>::VTABLE.drop_writable)(end) };
        assert!(same);
        (code << 16) | (payload >> 4)
    }

    fn begin_future(f: FutureReader<u32>) -> u32 {
        let end = f.take_handle();
        let buf = buffer(4);
        let status = unsafe { (<u32 as FuturePayload>::VTABLE.start_read)(end, buf) };
        park(end, buf);
        status
    }

    fn collect_future() -> u32 {
        let (code, same, _) = poll();
        let (end, buf) = END.with(|e| e.get());
        let value = unsafe { *(buf as *const u32) };
        unsafe { (<u32 as FuturePayload>::VTABLE.drop_readable)(end) };
        assert!(same);
        (code << 16) | value
    }
}

bindings::export!(Proxy with_types_in bindings);
