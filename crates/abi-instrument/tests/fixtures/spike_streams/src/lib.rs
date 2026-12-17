//! The stream proxy of the spikes in tests/spikes/streams.rs. It uses the payloads' generated
//! vtables (`<T as StreamPayload>::VTABLE`) and declares the thread and waitable-set built-ins
//! from `$root` itself: wit-bindgen 0.63 has no thread API, and its `WaitableSet` is private.
//!
//! - **Relays** (S9, S10): `produce`, `forward` and `produce-async` return a stream at once and
//!   relay it in a cooperative thread, logging every step as `tag << 16 | relay << 8 | value`.
//! - **Endpoint operations** (S5): each `begin` export starts an operation, which blocks, and
//!   joins its end to a private waitable set; the matching `collect` export polls that set.
use std::cell::Cell;

mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "proxy" });
}
use bindings::log;
use bindings::wit_future::FuturePayload;
use bindings::wit_stream::StreamPayload;
use wit_bindgen::rt::async_support::{FutureReader, StreamReader};

#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[thread-new-indirect-v0]"]
    fn thread_new(start: u32, arg: u32) -> u32;
    #[link_name = "[thread-resume-later]"]
    fn resume_later(thread: u32);
    #[link_name = "[waitable-set-new]"]
    fn set_new() -> u32;
    #[link_name = "[waitable-join]"]
    fn join(waitable: u32, set: u32);
    #[link_name = "[waitable-set-wait]"]
    fn set_wait(set: u32, event: *mut [u32; 2]) -> u32;
    #[link_name = "[waitable-set-poll]"]
    fn set_poll(set: u32, event: *mut [u32; 2]) -> u32;
}

const BLOCKED: u32 = u32::MAX;
const RAW_DROPPED: u32 = 1;

// The relays' log tags.
const P_RETURN: u32 = 2;
const R_WRITE: u32 = 3;
const R_WROTE: u32 = 4;
const R_DONE: u32 = 5;
const F_ENTER: u32 = 6;
const F_READ: u32 = 7;
const F_WROTE: u32 = 8;
const F_DONE: u32 = 9;
const S_ENTER: u32 = 10;
const PING: u32 = 11;
const T_START: u32 = 14;

fn note(tag: u32, relay: u8, value: u32) {
    log((tag << 16) | ((relay as u32) << 8) | (value & 0xff));
}

struct Proxy;

impl bindings::Guest for Proxy {
    fn produce(n: u32) -> StreamReader<u8> {
        thread_stream(S_ENTER, n, || Step::Produce { n, k: 1 })
    }

    fn forward(s: StreamReader<u8>) -> StreamReader<u8> {
        let from = s.take_handle();
        thread_stream(F_ENTER, 0, || Step::Forward {
            from,
            len: 0,
            off: 0,
            src_done: false,
        })
    }

    async fn produce_async(n: u32) -> StreamReader<u8> {
        Self::produce(n)
    }

    fn ping() {
        note(PING, 0, 0);
    }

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
        assert_eq!(status, BLOCKED, "the write did not block");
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

// Relays run by cooperative threads.
//
// All the threads of an instance share one shadow stack (`__stack_pointer`), and a thread that
// blocks with frames on it would have them overwritten by whichever thread runs next. So a
// relay thread blocks only in `relay_start`, which keeps nothing on the shadow stack: all its
// state is on the heap, and its work is in `step`, which returns before the thread blocks.

enum Step {
    /// Writes 1..=n to `to`.
    Produce { n: u32, k: u32 },
    /// Copies `from` to `to`: `len` items in `buf`, `off` of them written.
    Forward {
        from: u32,
        len: u32,
        off: u32,
        src_done: bool,
    },
}

struct Relay {
    id: u8,
    job: Step,
    to: u32,
    set: u32,
    event: [u32; 2],
    /// An operation is pending, and `event` has its completion.
    pending: bool,
    started: bool,
    buf: Vec<u8>,
}

thread_local! {
    static NEXT: Cell<u8> = const { Cell::new(1) };
}

fn next_relay() -> u8 {
    NEXT.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// A new stream whose writable end is handed to a relay thread doing `job`.
fn thread_stream(note_tag: u32, n: u32, job: impl FnOnce() -> Step) -> StreamReader<u8> {
    let id = next_relay();
    note(note_tag, id, n);
    let (writer, reader) = bindings::wit_stream::new::<u8>();
    let to = writer.handle();
    std::mem::forget(writer);
    let relay = Relay {
        id,
        job: job(),
        to,
        set: unsafe { set_new() },
        event: [0; 2],
        pending: false,
        started: false,
        buf: vec![0; 4],
    };
    let arg = Box::into_raw(Box::new(relay)) as u32;
    let start: extern "C" fn(u32) = relay_start;
    unsafe { resume_later(thread_new(start as usize as u32, arg)) };
    note(P_RETURN, id, 0);
    reader
}

/// The thread's body: `step` until the relay is done, blocking in between.
extern "C" fn relay_start(arg: u32) {
    let relay = arg as *mut Relay;
    while unsafe { step(relay) } {
        unsafe { set_wait((*relay).set, &raw mut (*relay).event) };
    }
    unsafe { finish(relay) };
}

/// Moves items until an operation blocks (true: wait for it) or the relay is done (false).
#[inline(never)]
unsafe fn step(relay: *mut Relay) -> bool {
    let r = unsafe { &mut *relay };
    if !r.started {
        r.started = true;
        note(T_START, r.id, 0);
    }
    let w = <u8 as StreamPayload>::VTABLE;
    let completed = r.pending.then(|| {
        r.pending = false;
        r.event[1]
    });
    match &mut r.job {
        Step::Produce { n, k } => {
            if let Some(st) = completed {
                note(R_WROTE, r.id, raw_count(st));
                if st & 0xf == RAW_DROPPED {
                    return false;
                }
                *k += 1;
            }
            while *k <= *n {
                note(R_WRITE, r.id, *k);
                r.buf[0] = *k as u8;
                let st = unsafe { (w.start_write)(r.to, r.buf.as_mut_ptr(), 1) };
                if st == BLOCKED {
                    unsafe { join(r.to, r.set) };
                    r.pending = true;
                    return true;
                }
                note(R_WROTE, r.id, raw_count(st));
                if st & 0xf == RAW_DROPPED {
                    return false;
                }
                *k += 1;
            }
            false
        }
        Step::Forward {
            from,
            len,
            off,
            src_done,
        } => {
            let mut writing = *off < *len;
            if let Some(st) = completed {
                if writing {
                    note(F_WROTE, r.id, raw_count(st));
                    if st & 0xf == RAW_DROPPED {
                        return false;
                    }
                    *off += st >> 4;
                } else {
                    note(F_READ, r.id, raw_count(st));
                    (*len, *off) = (st >> 4, 0);
                    *src_done = st & 0xf == RAW_DROPPED;
                }
            }
            loop {
                writing = *off < *len;
                if writing {
                    let ptr = unsafe { r.buf.as_mut_ptr().add(*off as usize) };
                    let st = unsafe { (w.start_write)(r.to, ptr, (*len - *off) as usize) };
                    if st == BLOCKED {
                        unsafe { join(r.to, r.set) };
                        r.pending = true;
                        return true;
                    }
                    note(F_WROTE, r.id, raw_count(st));
                    if st & 0xf == RAW_DROPPED {
                        return false;
                    }
                    *off += st >> 4;
                } else if *src_done {
                    return false;
                } else {
                    let st = unsafe { (w.start_read)(*from, r.buf.as_mut_ptr(), 4) };
                    if st == BLOCKED {
                        unsafe { join(*from, r.set) };
                        r.pending = true;
                        return true;
                    }
                    note(F_READ, r.id, raw_count(st));
                    (*len, *off) = (st >> 4, 0);
                    *src_done = st & 0xf == RAW_DROPPED;
                }
            }
        }
    }
}

#[inline(never)]
unsafe fn finish(relay: *mut Relay) {
    let r = unsafe { Box::from_raw(relay) };
    let w = <u8 as StreamPayload>::VTABLE;
    match r.job {
        Step::Produce { .. } => {
            unsafe { (w.drop_writable)(r.to) };
            note(R_DONE, r.id, 0);
        }
        Step::Forward { from, .. } => {
            unsafe { (w.drop_readable)(from) };
            unsafe { (w.drop_writable)(r.to) };
            note(F_DONE, r.id, 0);
        }
    }
}

/// A raw status's count, 0xff if the other end dropped with nothing transferred.
fn raw_count(st: u32) -> u32 {
    if st & 0xf == RAW_DROPPED && st >> 4 == 0 {
        0xff
    } else {
        st >> 4
    }
}

// Endpoint operations: one in flight at a time, on a private waitable set.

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
