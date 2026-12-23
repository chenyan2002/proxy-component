// What the relays of a record and the mocks of a replay share: the raw copies of streams and
// futures, through wit-bindgen's vtables. Included at the start of `mod relay` and `mod mock` in
// the imports proxy (see `relay.rs` and `mock.rs`).
use std::alloc::Layout;
use wit_bindgen::rt::async_support::StreamVtable;

#[link(wasm_import_module = "$root")]
unsafe extern "C" {
    #[link_name = "[waitable-set-new]"]
    fn set_new() -> u32;
    #[link_name = "[waitable-set-drop]"]
    fn set_drop(set: u32);
    #[link_name = "[waitable-join]"]
    fn join(waitable: u32, set: u32);
}

/// The status of a copy that blocked; otherwise it is `count << 4 | result`.
const BLOCKED: u32 = u32::MAX;
/// The result of a copy whose other end was dropped.
const DROPPED: u32 = 1;

/// The readable and the writable end of the new pair `pair`.
fn ends(pair: u64) -> (u32, u32) {
    (pair as u32, (pair >> 32) as u32)
}

/// Memory for values of `layout`, aligned for any canonical ABI type.
struct Buffer {
    layout: Layout,
    data: Vec<u64>,
}

impl Buffer {
    /// For `n` values.
    fn new(layout: Layout, n: usize) -> Self {
        assert!(layout.align() <= 8);
        let data = vec![0; (layout.size() * n).div_ceil(8).max(1)];
        Buffer { layout, data }
    }
    fn at(&mut self, i: usize) -> *mut u8 {
        unsafe { (self.data.as_mut_ptr() as *mut u8).add(self.layout.size() * i) }
    }
}

/// Reads the item of a stream at `ptr`.
unsafe fn lift<T>(vtable: &StreamVtable<T>, ptr: *mut u8) -> T {
    match vtable.lift {
        Some(lift) => unsafe { lift(ptr) },
        None => unsafe { std::ptr::read(ptr as *const T) },
    }
}

/// Writes `item` of a stream to `ptr`.
unsafe fn lower<T>(vtable: &StreamVtable<T>, item: T, ptr: *mut u8) {
    match vtable.lower {
        Some(lower) => unsafe { lower(item, ptr) },
        None => unsafe { std::ptr::write(ptr as *mut T, item) },
    }
}

/// The trace form of each of `items`, which `sender` sends.
fn values<T: Relate>(items: &[T], sender: Sender) -> Vec<Value> {
    items.iter().map(|x| x.synth(sender, None)).collect()
}

/// The WAVE of `items` as a `list<T>`: one of `u8`s that is mostly text is a byte string, e.g.
/// `b"hi\n"`.
fn wave<T: ValueTyped>(items: &[Value]) -> String {
    let list = Value::make_list(&<Vec<T>>::value_type(), items.iter().cloned()).unwrap();
    wasm_wave::to_string(&list).unwrap()
}

/// The guest's end of a stream or future: the one it writes, or reads.
fn guest_end(guest_writes: bool) -> EndKind {
    match guest_writes {
        true => EndKind::Writable,
        false => EndKind::Readable,
    }
}

/// The host's end of it.
fn host_end(guest_writes: bool) -> EndKind {
    guest_end(!guest_writes)
}

/// Retires in Γ the end `end` of the stream or future `label`, which was dropped.
fn dropped(label: &str, end: EndKind) {
    __expect(__gamma::drop_end(label, end).map(drop));
}
