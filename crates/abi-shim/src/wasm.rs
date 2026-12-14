//! Core exports called by generated adapters. No borrow spans a guest call.

use super::{Delivery, Event, Op, State, WAIT};
use std::cell::RefCell;

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State::EMPTY) };
}

#[link(wasm_import_module = "canon")]
unsafe extern "C" {
    #[link_name = "waitable-join"]
    fn waitable_join(slot: u32, set: u32);
}

fn join(slot: u32, set: u32) {
    // SAFETY: The rewriter links the canonical function of this instance
    // with this exact signature. It cannot suspend or reenter the guest.
    unsafe { waitable_join(slot, set) }
}

// The driver accesses only this region, between guest invocations.
#[unsafe(no_mangle)]
pub extern "C" fn abi_trace() -> *mut trace::abi::Buffer {
    STATE.with_borrow_mut(|s| &raw mut s.buffer)
}

fn observe(op: Op) {
    if !STATE.with_borrow_mut(|s| s.observe(op, join)) {
        core::arch::wasm32::unreachable()
    }
}

fn select(set: u32, delivery: Delivery) {
    if !STATE.with_borrow_mut(|s| s.select(set, delivery, join)) {
        core::arch::wasm32::unreachable()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn entry(function: u32) {
    observe(Op::Entry { function })
}

#[unsafe(no_mangle)]
pub extern "C" fn callback(function: u32, kind: u32, source: u32, status: u32) {
    observe(Op::Callback {
        function,
        event: Event {
            kind,
            source,
            status,
        },
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn returned(is_callback: u32, function: u32, callback: u32, instruction: u32) {
    observe(if is_callback == 0 {
        Op::EntryReturn {
            function,
            instruction,
        }
    } else {
        Op::CallbackReturn {
            function,
            instruction,
        }
    });
    if instruction & 15 == WAIT {
        select(instruction >> 4, Delivery::Callback(callback));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn before_poll(set: u32) {
    select(set, Delivery::Poll)
}

#[unsafe(no_mangle)]
pub extern "C" fn poll(set: u32, kind: u32, source: u32, status: u32) {
    observe(Op::Poll {
        set,
        event: (kind != 0).then_some(Event {
            kind,
            source,
            status,
        }),
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn wait(set: u32) -> u32 {
    let id = STATE.with_borrow(|s| s.buffer.cursor);
    observe(Op::Wait { set, id });
    select(set, Delivery::Wait(id));
    id
}

#[unsafe(no_mangle)]
pub extern "C" fn deliver(request: u32, kind: u32, source: u32, status: u32) {
    observe(Op::Deliver {
        request,
        event: Event {
            kind,
            source,
            status,
        },
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn set_new(set: u32) {
    observe(Op::SetNew { set })
}

#[unsafe(no_mangle)]
pub extern "C" fn set_drop(set: u32) {
    observe(Op::SetDrop { set })
}

#[unsafe(no_mangle)]
pub extern "C" fn future_read(id: u32, status: u32) {
    observe(Op::FutureRead { id, status })
}

#[unsafe(no_mangle)]
pub extern "C" fn joined(source: u32, set: u32) {
    observe(Op::Join { source, set })
}
