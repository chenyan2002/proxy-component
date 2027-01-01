mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
/// A Γ result, or the trap of its error.
#[allow(dead_code)]
fn __expect<T>(result: Result<T, String>) -> T {
    result
        .unwrap_or_else(|e| {
            __gamma::fail(&e);
            unreachable!()
        })
}
use proxy::util::gamma as __gamma;
/// The runtime's host.
struct Io;
impl abi_proxy::component::Host for Io {
    const REPLAY: bool = true;
    const SITES: &'static [(&'static str, u32, &'static [&'static str])] = &[
        ("lower", 0u32, &["test:p3/host.get"]),
        ("lower-sync", 0u32, &["test:p3/host.get"]),
        ("lower", 0u32, &["test:p3/host.read"]),
        ("waitable-set.new", 0u32, &[]),
        ("waitable.join", 0u32, &[]),
        ("waitable-set.wait", 0u32, &[]),
        ("waitable-set.poll", 0u32, &[]),
        ("subtask.drop", 0u32, &[]),
        ("subtask.cancel", 0u32, &[]),
        ("waitable-set.drop", 0u32, &[]),
        ("task.return", 0u32, &[]),
        ("thread.yield", 0u32, &[]),
        ("lift", 0u32, &["test:p3/api.run"]),
        ("lift", 0u32, &["test:p3/api.tick"]),
        ("callback", 0u32, &["test:p3/api.tick"]),
        ("lift", 0u32, &["test:p3/api.fetch"]),
        ("callback", 0u32, &["test:p3/api.fetch"]),
        ("lift", 0u32, &["test:p3/api.block"]),
        ("lift", 0u32, &["test:p3/api.spin"]),
        ("lift", 0u32, &["test:p3/api.peek"]),
        ("lift", 0u32, &["test:p3/api.keep"]),
        ("lift", 0u32, &["test:p3/api.fresh"]),
        ("lift", 0u32, &["test:p3/api.abort"]),
        ("lift", 0u32, &["test:p3/api.late"]),
    ];
    fn fail(message: &str) -> ! {
        proxy::util::debug::eprint(message);
        std::process::abort()
    }
    fn yield_now() {
        wit_bindgen::yield_blocking();
    }
    fn now() -> u64 {
        proxy::util::debug::now()
    }
    fn exit(code: i32) -> ! {
        proxy::util::debug::exit(code);
        std::process::abort()
    }
}
impl exports::proxy::abi::hooks::Guest for Stub {
    fn before(site: u32, thread: u32, a: u32, b: u32, c: u32) {
        abi_proxy::component::before::<Io>(site, thread, a, b, c)
    }
    fn after(site: u32, thread: u32, a: u32, b: u32, c: u32, result: u64) {
        abi_proxy::component::after::<Io>(site, thread, a, b, c, result)
    }
    fn event(site: u32, thread: u32, set: u32, code: u32, payload: Vec<(u32, u32)>) {
        abi_proxy::component::event::<Io>(site, thread, set, code, &payload)
    }
}
impl exports::proxy::conversion::conversion::Guest for Stub {
    fn get_mock_test_p3_host_counter() -> exports::proxy::conversion::conversion::TestP3HostCounter {
        exports::proxy::conversion::conversion::TestP3HostCounter::new(
            MockedResource::new(),
        )
    }
    fn get_id_test_p3_host_counter(
        x: exports::proxy::conversion::conversion::TestP3HostCounterBorrow<'_>,
    ) -> u32 {
        x.get::<MockedResource>().id
    }
}
impl exports::proxy::recorder::export_replay::Guest for Stub {
    async fn next_export() -> Option<
        exports::proxy::recorder::export_replay::ExportEvent,
    > {
        use exports::proxy::recorder::export_replay::{ExportCall, ExportEvent};
        Some(
            match abi_proxy::component::next_export::<Io>().await? {
                abi_proxy::ExportEvent::Call(export) => {
                    ExportEvent::Call(ExportCall {
                        task: export.task,
                        method: export.method,
                        args: export.args,
                        expected_ret: export.expected_ret,
                    })
                }
                abi_proxy::ExportEvent::Drop(handle) => ExportEvent::Drop(handle),
            },
        )
    }
    fn export_ret(task: String) {
        abi_proxy::component::replay_export_ret::<Io>(&task)
    }
    fn host_dropped() {
        abi_proxy::component::host_dropped::<Io>()
    }
    fn finish() {
        abi_proxy::component::finish::<Io>()
    }
}
impl exports::test::p3::host::Guest for Stub {
    type Counter = MockedResource;
    async fn get(x: u32) -> u32 {
        let __call = abi_proxy::component::replay_call::<Io>("test:p3/host.get");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}", "test:p3/host.get",
                    1usize, __args.len()
                ),
            );
        }
        Relate::check(&x, &__parse(&<u32 as ValueTyped>::value_type(), &__args[0usize]));
        let __ret = __call.ret().await;
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!("{} returns a value, the trace has none", "test:p3/host.get"),
                )
            });
        let __val = __parse(&<u32 as ValueTyped>::value_type(), &__wave);
        <u32 as Relate>::elab(&__val, None)
    }
    fn make(x: u32) -> exports::test::p3::host::Counter {
        let __call = abi_proxy::component::replay_call::<Io>("test:p3/host.make");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}", "test:p3/host.make",
                    1usize, __args.len()
                ),
            );
        }
        Relate::check(&x, &__parse(&<u32 as ValueTyped>::value_type(), &__args[0usize]));
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none", "test:p3/host.make"
                    ),
                )
            });
        let __val = __parse(
            &<exports::test::p3::host::Counter as ValueTyped>::value_type(),
            &__wave,
        );
        <exports::test::p3::host::Counter as Relate>::elab(&__val, None)
    }
    async fn read(c: exports::test::p3::host::CounterBorrow<'_>) -> u32 {
        let __call = abi_proxy::component::replay_call::<Io>("test:p3/host.read");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}", "test:p3/host.read",
                    1usize, __args.len()
                ),
            );
        }
        Relate::check(
            &c,
            &__parse(
                &<exports::test::p3::host::CounterBorrow<
                    '_,
                > as ValueTyped>::value_type(),
                &__args[0usize],
            ),
        );
        let __ret = __call.ret().await;
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none", "test:p3/host.read"
                    ),
                )
            });
        let __val = __parse(&<u32 as ValueTyped>::value_type(), &__wave);
        <u32 as Relate>::elab(&__val, None)
    }
}
impl exports::test::p3::host::GuestCounter for MockedResource {
    unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
        if let Some(res) = *unsafe { Box::from_raw(handle) } {
            if __gamma::label_of(
                    &__gamma::Kind::Resource(
                        __ty(__gamma::Owner::Host, "test:p3/host.counter"),
                    ),
                    __gamma::Location::ProxyHandle(res.id),
                )
                .is_some()
            {
                let __e = __parse(
                    &Type::handle("counter"),
                    &abi_proxy::component::replay_guest_drop::<Io>(),
                );
                __gamma::relate(
                    &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
                    res.id,
                    false,
                    Sender::Guest,
                    Some(&__e.unwrap_handle()),
                    None,
                );
            }
        }
        None
    }
}
impl ValueTyped for exports::test::p3::host::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for exports::test::p3::host::CounterBorrow<'a> {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for exports::test::p3::host::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for exports::test::p3::host::CounterBorrow<'a> {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
#[allow(unused_imports)]
use wasm_wave::{wasm::WasmValue, value::{Value, Type, convert::{ToValue, ValueTyped}}};
use std::cell::RefCell;
/// The resources the host side lends in the arguments Elab makes, each with
/// the task whose arguments it is in, until the call returned.
#[allow(dead_code)]
struct ScopedAlloc {
    ptrs: Vec<(Option<String>, *mut u8, fn(*mut u8))>,
}
thread_local! {
    static SCOPED_ALLOC : RefCell < ScopedAlloc > = RefCell::new(ScopedAlloc::new());
}
#[allow(dead_code)]
impl ScopedAlloc {
    fn new() -> Self {
        Self { ptrs: Vec::new() }
    }
    fn alloc<T>(&mut self, task: Option<&str>, value: T) -> &'static T {
        let ptr = Box::into_raw(Box::new(value));
        fn drop_ptr<T>(ptr: *mut u8) {
            drop(unsafe { Box::from_raw(ptr as *mut T) });
        }
        self.ptrs.push((task.map(str::to_string), ptr as *mut u8, drop_ptr::<T>));
        unsafe { &*ptr }
    }
    fn clear(&mut self) {
        for (_, ptr, drop_fn) in self.ptrs.drain(..) {
            drop_fn(ptr);
        }
    }
    /// Drops what was stored for `task`.
    fn clear_scope(&mut self, task: &str) {
        let (ended, live): (Vec<_>, Vec<_>) = std::mem::take(&mut self.ptrs)
            .into_iter()
            .partition(|(scope, ..)| scope.as_deref() == Some(task));
        self.ptrs = live;
        for (_, ptr, drop_fn) in ended {
            drop_fn(ptr);
        }
    }
}
impl Drop for ScopedAlloc {
    fn drop(&mut self) {
        self.clear();
    }
}
/// The representation of a host resource the host side mocks. The mock doesn't
/// carry its label or type: Γ binds its label to its identity `id`.
#[derive(Debug)]
#[allow(dead_code)]
struct MockedResource {
    /// Its identity: from a counter in the imports component, never reused.
    id: u32,
}
thread_local! {
    static LAST_MOCK_ID : std::cell::Cell < u32 > = const { std::cell::Cell::new(0) };
}
#[allow(dead_code)]
impl MockedResource {
    fn new() -> Self {
        let id = LAST_MOCK_ID
            .with(|last| {
                last.set(last.get() + 1);
                last.get()
            });
        Self { id }
    }
}
impl ValueTyped for MockedResource {
    fn value_type() -> Type {
        Type::handle("mocked-resource")
    }
}
impl Relate for exports::test::p3::host::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            self.get::<MockedResource>().id,
            false,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
    }
    #[allow(unreachable_code, unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        {
            let __gamma::Elaborated::New(__p) = __gamma::elab(
                &e.unwrap_handle(),
                &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
                false,
                task,
            ) else { unreachable!() };
            let __m = MockedResource::new();
            __expect(
                __gamma::attach(
                    &__p,
                    &__gamma::Kind::Resource(
                        __ty(__gamma::Owner::Host, "test:p3/host.counter"),
                    ),
                    __gamma::Location::ProxyHandle(__m.id),
                ),
            );
            exports::test::p3::host::Counter::new(__m)
        }
    }
}
impl<'a> Relate for exports::test::p3::host::CounterBorrow<'a> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            self.get::<MockedResource>().id,
            true,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
    }
    #[allow(unreachable_code, unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        unreachable!()
    }
}
/// The side that sends a value.
#[allow(unused_imports)]
use __gamma::Sender;
#[allow(dead_code)]
fn __ty(owner: __gamma::Owner, name: &str) -> __gamma::ResourceType {
    __gamma::ResourceType {
        owner,
        name: name.to_string(),
    }
}
/// Traps with `message`, which the component holding Γ prints: the generated
/// components' own panics have no message.
#[allow(dead_code)]
fn __fail(message: String) -> ! {
    __gamma::fail(&message);
    unreachable!()
}
#[allow(dead_code)]
fn __parse(ty: &Type, wave: &str) -> Value {
    wasm_wave::from_str(ty, wave)
        .unwrap_or_else(|err| __fail(format!("invalid value {wave}: {err}")))
}
/// A value without resources: Check requires it to equal the trace's, by WAVE text.
#[allow(dead_code)]
fn __leaf(actual: Value, e: Option<&Value>) -> Value {
    if let Some(e) = e {
        let actual = wasm_wave::to_string(&actual).unwrap();
        let expected = wasm_wave::to_string(e).unwrap();
        if actual != expected {
            __fail(format!("expected {expected}, the guest sent {actual}"));
        }
    }
    actual
}
/// The trace's field `name`, when there is a trace.
#[allow(dead_code)]
fn __field<'a>(
    fields: &'a Option<std::collections::BTreeMap<String, Value>>,
    name: &str,
) -> Option<&'a Value> {
    fields
        .as_ref()
        .map(|fields| {
            fields
                .get(name)
                .unwrap_or_else(|| __fail(format!("the trace has no field {name}")))
        })
}
/// The trace's payload of `case`, when there is a trace, which must have that case.
#[allow(dead_code)]
fn __case<'a>(
    ev: &'a Option<(String, Option<Value>)>,
    case: &str,
    payload: bool,
) -> Option<&'a Value> {
    let (c, p) = ev.as_ref()?;
    if c != case {
        __fail(format!("expected {c}, the guest sent {case}"));
    }
    match (p, payload) {
        (Some(p), true) => Some(p),
        (None, false) => None,
        _ => __fail(format!("the payloads of {case} differ")),
    }
}
/// The trace's element `i`, when there is a trace.
#[allow(dead_code)]
fn __item(items: &Option<Vec<Value>>, i: usize) -> Option<&Value> {
    items.as_ref().map(|items| &items[i])
}
#[allow(dead_code)]
fn __items(
    e: Option<&Value>,
    len: usize,
    items: impl Fn(&Value) -> Vec<Value>,
) -> Option<Vec<Value>> {
    let items = items(e?);
    if items.len() != len {
        __fail(format!("expected {} items, the guest sent {len}", items.len()));
    }
    Some(items)
}
/// Relates a value S sends to the trace, applying Γ's rules to its occurrences.
trait Relate: ToValue {
    /// Whether a value of the type can contain a resource. Without one, the value is a
    /// leaf.
    const HAS: bool = false;
    /// `task` is the scope of the host's lends in the value: the task whose export
    /// call it is an argument of, and `None` for any other value.
    fn relate(&self, _s: Sender, _task: Option<&str>, e: Option<&Value>) -> Value {
        __leaf(self.to_value(), e)
    }
    /// Check: the guest sent `self`, and the trace has `expected`.
    #[allow(dead_code)]
    fn check(&self, expected: &Value) {
        self.relate(Sender::Guest, None, Some(expected));
    }
    /// Synth: `s` sent `self`, in the scope `task`; returns its trace form.
    #[allow(dead_code)]
    fn synth(&self, s: Sender, task: Option<&str>) -> Value {
        self.relate(s, task, None)
    }
    /// Elab: the host sends the trace's value `e`, in the scope `task`; makes it.
    #[allow(dead_code, unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self
    where
        Self: Sized,
    {
        __fail(
            format!(
                "{} is never made from the trace here", std::any::type_name:: < Self > ()
            ),
        )
    }
}
macro_rules! impl_relate_leaf {
    ($($t:ty : $unwrap:ident),*) => {
        $(impl Relate for $t { fn elab(e : & Value, _task : Option < & str >) -> Self { e
        . $unwrap ().into() } })*
    };
}
impl_relate_leaf!(
    bool : unwrap_bool, u8 : unwrap_u8, u16 : unwrap_u16, u32 : unwrap_u32, u64 :
    unwrap_u64, i8 : unwrap_s8, i16 : unwrap_s16, i32 : unwrap_s32, i64 : unwrap_s64, f32
    : unwrap_f32, f64 : unwrap_f64, char : unwrap_char, String : unwrap_string
);
impl<'a> Relate for &'a str {}
impl<T: Relate + ValueTyped> Relate for Vec<T> {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        e.unwrap_list().map(|v| T::elab(&v, task)).collect()
    }
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            self.len(),
            |e| e.unwrap_list().map(|v| v.into_owned()).collect(),
        );
        let vals: Vec<Value> = self
            .iter()
            .enumerate()
            .map(|(i, x)| x.relate(s, task, __item(&items, i)))
            .collect();
        Value::make_list(&Self::value_type(), vals).unwrap()
    }
}
impl<T: Relate + ValueTyped> Relate for Option<T> {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        e.unwrap_option().map(|v| T::elab(&v, task))
    }
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let inner = e.map(|e| e.unwrap_option().map(|v| v.into_owned()));
        let val = match (self, &inner) {
            (Some(x), None) => Some(x.relate(s, task, None)),
            (Some(x), Some(Some(v))) => Some(x.relate(s, task, Some(v))),
            (None, None | Some(None)) => None,
            (Some(_), Some(None)) => {
                __fail("expected none, the guest sent some".to_string())
            }
            (None, Some(Some(_))) => {
                __fail("expected some, the guest sent none".to_string())
            }
        };
        Value::make_option(&Self::value_type(), val).unwrap()
    }
}
/// The trace's result, when there is a trace, which must have the same case.
#[allow(dead_code)]
fn __result(e: Option<&Value>, ok: bool) -> Option<Value> {
    let r = e?.unwrap_result();
    match (r, ok) {
        (Ok(v), true) | (Err(v), false) => v.map(|v| v.into_owned()),
        (Ok(_), false) => __fail("expected ok, the guest sent err".to_string()),
        (Err(_), true) => __fail("expected err, the guest sent ok".to_string()),
    }
}
/// The payload of the trace's result `e`, of a case that has one.
#[allow(dead_code)]
fn __payload(v: Option<std::borrow::Cow<'_, Value>>) -> Value {
    v.unwrap_or_else(|| __fail("the trace's result has no payload".to_string()))
        .into_owned()
}
impl<T: Relate + ValueTyped, U: Relate + ValueTyped> Relate for Result<T, U> {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        match e.unwrap_result() {
            Ok(v) => Ok(T::elab(&__payload(v), task)),
            Err(v) => Err(U::elab(&__payload(v), task)),
        }
    }
    const HAS: bool = T::HAS || U::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(x) => Ok(Some(x.relate(s, task, __result(e, true).as_ref()))),
            Err(x) => Err(Some(x.relate(s, task, __result(e, false).as_ref()))),
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl<U: Relate + ValueTyped> Relate for Result<(), U> {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        match e.unwrap_result() {
            Ok(_) => Ok(()),
            Err(v) => Err(U::elab(&__payload(v), task)),
        }
    }
    const HAS: bool = U::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(()) => {
                __result(e, true);
                Ok(None)
            }
            Err(x) => Err(Some(x.relate(s, task, __result(e, false).as_ref()))),
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl<T: Relate + ValueTyped> Relate for Result<T, ()> {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        match e.unwrap_result() {
            Ok(v) => Ok(T::elab(&__payload(v), task)),
            Err(_) => Err(()),
        }
    }
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(x) => Ok(Some(x.relate(s, task, __result(e, true).as_ref()))),
            Err(()) => {
                __result(e, false);
                Err(None)
            }
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl Relate for Result<(), ()> {
    fn elab(e: &Value, _task: Option<&str>) -> Self {
        e.unwrap_result().map(drop).map_err(drop)
    }
}
impl<T0: Relate + ValueTyped> Relate for (T0,) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 1usize {
            __fail(format!("expected {} items, the trace has {}", 1usize, items.len()));
        }
        (T0::elab(&items[0usize], task),)
    }
    const HAS: bool = false || T0::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            1usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![self.0.relate(s, task, __item(& items, 0usize))];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<T0: Relate + ValueTyped, T1: Relate + ValueTyped> Relate for (T0, T1) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 2usize {
            __fail(format!("expected {} items, the trace has {}", 2usize, items.len()));
        }
        (T0::elab(&items[0usize], task), T1::elab(&items[1usize], task))
    }
    const HAS: bool = false || T0::HAS || T1::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            2usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<T0: Relate + ValueTyped, T1: Relate + ValueTyped, T2: Relate + ValueTyped> Relate
for (T0, T1, T2) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 3usize {
            __fail(format!("expected {} items, the trace has {}", 3usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            3usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<
    T0: Relate + ValueTyped,
    T1: Relate + ValueTyped,
    T2: Relate + ValueTyped,
    T3: Relate + ValueTyped,
> Relate for (T0, T1, T2, T3) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 4usize {
            __fail(format!("expected {} items, the trace has {}", 4usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
            T3::elab(&items[3usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            4usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize)),
            self.3.relate(s, task, __item(& items, 3usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<
    T0: Relate + ValueTyped,
    T1: Relate + ValueTyped,
    T2: Relate + ValueTyped,
    T3: Relate + ValueTyped,
    T4: Relate + ValueTyped,
> Relate for (T0, T1, T2, T3, T4) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 5usize {
            __fail(format!("expected {} items, the trace has {}", 5usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
            T3::elab(&items[3usize], task),
            T4::elab(&items[4usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            5usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize)),
            self.3.relate(s, task, __item(& items, 3usize)), self.4.relate(s, task,
            __item(& items, 4usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<
    T0: Relate + ValueTyped,
    T1: Relate + ValueTyped,
    T2: Relate + ValueTyped,
    T3: Relate + ValueTyped,
    T4: Relate + ValueTyped,
    T5: Relate + ValueTyped,
> Relate for (T0, T1, T2, T3, T4, T5) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 6usize {
            __fail(format!("expected {} items, the trace has {}", 6usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
            T3::elab(&items[3usize], task),
            T4::elab(&items[4usize], task),
            T5::elab(&items[5usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            6usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize)),
            self.3.relate(s, task, __item(& items, 3usize)), self.4.relate(s, task,
            __item(& items, 4usize)), self.5.relate(s, task, __item(& items, 5usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<
    T0: Relate + ValueTyped,
    T1: Relate + ValueTyped,
    T2: Relate + ValueTyped,
    T3: Relate + ValueTyped,
    T4: Relate + ValueTyped,
    T5: Relate + ValueTyped,
    T6: Relate + ValueTyped,
> Relate for (T0, T1, T2, T3, T4, T5, T6) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 7usize {
            __fail(format!("expected {} items, the trace has {}", 7usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
            T3::elab(&items[3usize], task),
            T4::elab(&items[4usize], task),
            T5::elab(&items[5usize], task),
            T6::elab(&items[6usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS || T6::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            7usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize)),
            self.3.relate(s, task, __item(& items, 3usize)), self.4.relate(s, task,
            __item(& items, 4usize)), self.5.relate(s, task, __item(& items, 5usize)),
            self.6.relate(s, task, __item(& items, 6usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<
    T0: Relate + ValueTyped,
    T1: Relate + ValueTyped,
    T2: Relate + ValueTyped,
    T3: Relate + ValueTyped,
    T4: Relate + ValueTyped,
    T5: Relate + ValueTyped,
    T6: Relate + ValueTyped,
    T7: Relate + ValueTyped,
> Relate for (T0, T1, T2, T3, T4, T5, T6, T7) {
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let items: Vec<_> = e.unwrap_tuple().collect();
        if items.len() != 8usize {
            __fail(format!("expected {} items, the trace has {}", 8usize, items.len()));
        }
        (
            T0::elab(&items[0usize], task),
            T1::elab(&items[1usize], task),
            T2::elab(&items[2usize], task),
            T3::elab(&items[3usize], task),
            T4::elab(&items[4usize], task),
            T5::elab(&items[5usize], task),
            T6::elab(&items[6usize], task),
            T7::elab(&items[7usize], task),
        )
    }
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS || T6::HAS || T7::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            8usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, task, __item(& items, 0usize)), self.1.relate(s, task,
            __item(& items, 1usize)), self.2.relate(s, task, __item(& items, 2usize)),
            self.3.relate(s, task, __item(& items, 3usize)), self.4.relate(s, task,
            __item(& items, 4usize)), self.5.relate(s, task, __item(& items, 5usize)),
            self.6.relate(s, task, __item(& items, 6usize)), self.7.relate(s, task,
            __item(& items, 7usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
/// Check of an export's result against the trace's.
#[allow(dead_code)]
fn __check_ret<T: Relate + ValueTyped>(res: &T, wave: &str) {
    res.check(&__parse(&T::value_type(), wave));
}
