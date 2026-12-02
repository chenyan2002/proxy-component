mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
impl exports::proxy::conversion::conversion::Guest for Stub {
    fn get_mock_test_host_types_counter() -> exports::proxy::conversion::conversion::TestHostTypesCounter {
        exports::proxy::conversion::conversion::TestHostTypesCounter::new(
            MockedResource::new(),
        )
    }
    fn get_id_test_host_types_counter(
        x: exports::proxy::conversion::conversion::TestHostTypesCounterBorrow<'_>,
    ) -> u32 {
        x.get::<MockedResource>().id
    }
}
impl exports::proxy::conversion::executor::Guest for Stub {
    async fn run() -> () {
        static PANIC_HOOK: std::sync::Once = std::sync::Once::new();
        PANIC_HOOK
            .call_once(|| std::panic::set_hook(
                Box::new(|info| proxy::recorder::record::fail(&info.to_string())),
            ));
        run_executor().await
    }
    fn stop() -> () {
        stop_executor()
    }
    fn step() -> u32 {
        next_step()
    }
    fn current_step() -> u32 {
        current_step()
    }
    async fn wait_until_step(step: u32) -> () {
        wait_until_step(step).await
    }
    async fn step_after(step: u32) -> u32 {
        step_after(step).await
    }
}
impl exports::test::host::types::Guest for Stub {
    type Counter = MockedResource;
    #[allow(unused_variables)]
    fn make_point(x: i32, y: i32) -> exports::test::host::types::Point {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&x, trace_expected_arg(&__e, 0usize)));
        __params.push(guest_wave(&y, trace_expected_arg(&__e, 1usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types@0.1.0.make-point",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(
                &(__params.join(",") + "test:host/types@0.1.0.make-point"),
            );
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <exports::test::host::types::Point as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:host/types@0.1.0.make-point"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
    #[allow(unused_variables)]
    fn check(
        p: exports::test::host::types::Perms,
        c: exports::test::host::types::Color,
    ) -> ::core::result::Result<exports::test::host::types::Shape, String> {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&p, trace_expected_arg(&__e, 0usize)));
        __params.push(guest_wave(&c, trace_expected_arg(&__e, 1usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types@0.1.0.check",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(
                &(__params.join(",") + "test:host/types@0.1.0.check"),
            );
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <::core::result::Result<
                exports::test::host::types::Shape,
                String,
            > as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:host/types@0.1.0.check"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
    #[allow(unused_variables)]
    fn open(
        name: String,
    ) -> ::core::result::Result<exports::test::host::types::Counter, String> {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&name, trace_expected_arg(&__e, 0usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types@0.1.0.open",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(&(__params.join(",") + "test:host/types@0.1.0.open"));
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <::core::result::Result<
                exports::test::host::types::Counter,
                String,
            > as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:host/types@0.1.0.open"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
}
impl exports::test::host::types::GuestCounter for MockedResource {
    #[allow(unused_variables)]
    fn new(start: u32) -> Self {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&start, trace_expected_arg(&__e, 0usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "new test:host/types/counter@0.1.0",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = __handle_value(
            false,
            &proxy::util::gamma::fresh(
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            ),
        );
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        {
            let __m = MockedResource::new();
            proxy::util::gamma::bind(
                &__label(&__w, false),
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                __m.id,
                false,
            );
            __m
        }
    }
    #[allow(unused_variables)]
    fn get(&self) -> u32 {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        let __self = trace_expected_arg(&__e, 0)
            .map(|w| __parse(&Type::handle("counter"), &w));
        let __v = __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            __self.as_ref(),
        );
        __params.push(wasm_wave::to_string(&__v).unwrap());
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types/counter@0.1.0.get",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(
                &(__params.join(",") + "test:host/types/counter@0.1.0.get"),
            );
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <u32 as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:host/types/counter@0.1.0.get"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
    #[allow(unused_variables)]
    fn add(&self, n: u32) -> () {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        let __self = trace_expected_arg(&__e, 0)
            .map(|w| __parse(&Type::handle("counter"), &w));
        let __v = __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            __self.as_ref(),
        );
        __params.push(wasm_wave::to_string(&__v).unwrap());
        __params.push(guest_wave(&n, trace_expected_arg(&__e, 1usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types/counter@0.1.0.add",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, None)
            },
        );
    }
    #[allow(unused_variables)]
    fn merge(
        a: exports::test::host::types::CounterBorrow<'_>,
        b: exports::test::host::types::Counter,
    ) -> exports::test::host::types::Counter {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&a, trace_expected_arg(&__e, 0usize)));
        __params.push(guest_wave(&b, trace_expected_arg(&__e, 1usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:host/types/counter@0.1.0.merge",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(
                &(__params.join(",") + "test:host/types/counter@0.1.0.merge"),
            );
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <exports::test::host::types::Counter as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:host/types/counter@0.1.0.merge"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
    unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
        if let Some(res) = *unsafe { Box::from_raw(handle) } {
            if proxy::util::gamma::label_of(
                    &__ty(
                        proxy::util::gamma::Owner::Host,
                        "test:host/types@0.1.0.counter",
                    ),
                    res.id,
                )
                .is_some()
            {
                let __v = __relate_resource(
                    &__ty(
                        proxy::util::gamma::Owner::Host,
                        "test:host/types@0.1.0.counter",
                    ),
                    res.id,
                    false,
                    Sender::Guest,
                    None,
                );
                let __name = format!("#{}", __v.unwrap_handle());
                proxy::recorder::record::record(
                    &trace_drop(Party::Guest, Table::Imports, __name),
                );
            }
        }
        None
    }
}
impl exports::test::log0_1_0::sink::Guest for Stub {
    #[allow(unused_variables)]
    fn write(msg: String) -> () {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&msg, trace_expected_arg(&__e, 0usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:log/sink@0.1.0.write",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, None)
            },
        );
    }
}
impl exports::test::log0_2_0::sink::Guest for Stub {
    #[allow(unused_variables)]
    fn write(msg: String) -> bool {
        let __id = trace_task_id(Table::Imports);
        let __e = trace_expected(LineKey::Task(__id));
        let mut __params: Vec<String> = Vec::new();
        __params.push(guest_wave(&msg, trace_expected_arg(&__e, 0usize)));
        proxy::recorder::record::record(
            &trace_call(
                Party::Guest,
                __id,
                "test:log/sink@0.2.0.write",
                false,
                __params.clone(),
            ),
        );
        let __at: Option<u32> = None;
        let __w: Value = {
            let __data = fuzz_data(&(__params.join(",") + "test:log/sink@0.2.0.write"));
            let mut __u = Unstructured::new(&__data);
            let mut __g = Generator {
                u: &mut __u,
                used: Vec::new(),
            };
            <bool as Generate>::generate(&mut __g)
                .unwrap_or_else(|_| __fail(
                    format!("no result for {}", "test:log/sink@0.2.0.write"),
                ))
        };
        let __ret = wasm_wave::to_string(&__w).unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Host, __id, Some(__ret))
            },
        );
        Replay::replay(&__w)
    }
}
impl ValueTyped for exports::test::host::types::Point {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let fields = vec![
            ("x", < i32 as ValueTyped > ::value_type()), ("y", < i32 as ValueTyped >
            ::value_type()), ("label", < ::core::option::Option < String > as ValueTyped
            > ::value_type())
        ];
        Type::record(fields).unwrap()
    }
}
impl ToValue for exports::test::host::types::Point {
    fn to_value(&self) -> Value {
        let ty = exports::test::host::types::Point::value_type();
        let fields = vec![
            ("x", self.x.to_value()), ("y", self.y.to_value()), ("label", self.label
            .to_value())
        ];
        Value::make_record(&ty, fields).unwrap()
    }
}
impl ValueTyped for exports::test::host::types::Shape {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let cases = vec![
            ("circle", Some(< u32 as ValueTyped > ::value_type())), ("rect", Some(<
            exports::test::host::types::Point as ValueTyped > ::value_type())),
            ("HTTP-error", Some(< String as ValueTyped > ::value_type())), ("empty",
            None)
        ];
        Type::variant(cases).unwrap()
    }
}
impl ToValue for exports::test::host::types::Shape {
    fn to_value(&self) -> Value {
        let ty = exports::test::host::types::Shape::value_type();
        match self {
            Self::Circle(e) => Value::make_variant(&ty, "circle", Some(e.to_value())),
            Self::Rect(e) => Value::make_variant(&ty, "rect", Some(e.to_value())),
            Self::HttpError(e) => {
                Value::make_variant(&ty, "HTTP-error", Some(e.to_value()))
            }
            Self::Empty => Value::make_variant(&ty, "empty", None),
        }
            .unwrap()
    }
}
impl ValueTyped for exports::test::host::types::Color {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let cases = vec![("red", None), ("green", None), ("DNS-blue", None)];
        Type::variant(cases).unwrap()
    }
}
impl ToValue for exports::test::host::types::Color {
    fn to_value(&self) -> Value {
        let ty = exports::test::host::types::Color::value_type();
        match self {
            Self::Red => Value::make_variant(&ty, "red", None),
            Self::Green => Value::make_variant(&ty, "green", None),
            Self::DnsBlue => Value::make_variant(&ty, "DNS-blue", None),
        }
            .unwrap()
    }
}
impl ValueTyped for exports::test::host::types::Perms {
    fn value_type() -> Type {
        Type::flags(vec!["read", "write", "exec"]).unwrap()
    }
}
impl ToValue for exports::test::host::types::Perms {
    fn to_value(&self) -> Value {
        let ty = Self::value_type();
        let mut flags = Vec::new();
        if *self & Self::READ != Self::empty() {
            flags.push("read");
        }
        if *self & Self::WRITE != Self::empty() {
            flags.push("write");
        }
        if *self & Self::EXEC != Self::empty() {
            flags.push("exec");
        }
        Value::make_flags(&ty, flags).unwrap()
    }
}
impl ValueTyped for exports::test::host::types::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for exports::test::host::types::CounterBorrow<'a> {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for exports::test::host::types::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for exports::test::host::types::CounterBorrow<'a> {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
#[allow(unused_imports)]
use wasm_wave::{
    wasm::WasmValue, value::{Value, Type, convert::{ToRust, ToValue, ValueTyped}},
};
use std::{alloc::Layout, cell::RefCell};
#[allow(dead_code)]
struct ScopedAlloc {
    ptrs: Vec<(*mut u8, Layout, fn(*mut u8))>,
}
thread_local! {
    static SCOPED_ALLOC : RefCell < ScopedAlloc > = RefCell::new(ScopedAlloc::new());
}
#[allow(dead_code)]
impl ScopedAlloc {
    fn new() -> Self {
        Self { ptrs: Vec::new() }
    }
    fn alloc<T>(&mut self, value: T) -> &'static T {
        let boxed = Box::new(value);
        let ptr = Box::into_raw(boxed);
        fn drop_ptr<T>(ptr: *mut u8) {
            drop(unsafe { Box::from_raw(ptr as *mut T) });
        }
        self.ptrs.push((ptr as *mut u8, Layout::new::<T>(), drop_ptr::<T>));
        unsafe { &*ptr }
    }
    fn clear(&mut self) {
        for (ptr, _layout, drop_fn) in self.ptrs.drain(..) {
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
impl Generate for exports::test::host::types::Point {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let fields = vec![
            ("x", < i32 as Generate > ::generate(g) ?), ("y", < i32 as Generate >
            ::generate(g) ?), ("label", < ::core::option::Option < String > as Generate >
            ::generate(g) ?)
        ];
        Ok(Value::make_record(&Self::value_type(), fields).unwrap())
    }
}
impl Generate for exports::test::host::types::Shape {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let cases = ["circle", "rect", "HTTP-error", "empty"];
        let idx = g.u.choose_index(4usize)?;
        let payload = match idx {
            0usize => Some(<u32 as Generate>::generate(g)?),
            1usize => Some(<exports::test::host::types::Point as Generate>::generate(g)?),
            2usize => Some(<String as Generate>::generate(g)?),
            3usize => None,
            _ => unreachable!(),
        };
        Ok(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
    }
}
impl Generate for exports::test::host::types::Color {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let cases = ["red", "green", "DNS-blue"];
        let idx = g.u.choose_index(3usize)?;
        let payload = match idx {
            0usize => None,
            1usize => None,
            2usize => None,
            _ => unreachable!(),
        };
        Ok(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
    }
}
impl Generate for exports::test::host::types::Perms {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let mut flags = Vec::new();
        for name in ["read", "write", "exec"] {
            if g.u.arbitrary::<bool>()? {
                flags.push(name);
            }
        }
        Ok(Value::make_flags(&Self::value_type(), flags).unwrap())
    }
}
impl Generate for exports::test::host::types::Counter {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        Ok(
            __handle_value(
                false,
                &proxy::util::gamma::fresh(
                    &__ty(
                        proxy::util::gamma::Owner::Host,
                        "test:host/types@0.1.0.counter",
                    ),
                ),
            ),
        )
    }
}
impl<'a> Generate for exports::test::host::types::CounterBorrow<'a> {
    fn generate(_g: &mut Generator<'_, '_>) -> Result<Value> {
        unreachable!()
    }
}
#[allow(unused_imports)]
use arbitrary::{Arbitrary, Unstructured, Result};
/// The random data a fuzz call's values come from, and the guest resources they
/// already use, so that a call doesn't pass one twice.
struct Generator<'a, 'b> {
    u: &'b mut Unstructured<'a>,
    used: Vec<String>,
}
impl Generator<'_, '_> {
    /// A live label of the guest's `ty` the call hasn't used.
    #[allow(dead_code)]
    fn live(
        &mut self,
        ty: &proxy::util::gamma::ResourceType,
        borrow: bool,
    ) -> Result<Value> {
        let live: Vec<String> = proxy::util::gamma::live(ty)
            .into_iter()
            .filter(|label| !self.used.contains(label))
            .collect();
        if live.is_empty() {
            return Err(arbitrary::Error::NotEnoughData);
        }
        let label = self.u.choose(&live)?.clone();
        self.used.push(label.clone());
        Ok(__handle_value(borrow, &label))
    }
}
thread_local! {
    static FUZZ_SEED : u64 = { let random = proxy::util::debug::get_random();
    u64::from_le_bytes(random[..8].try_into().unwrap()) };
}
/// Fuzz data drawn from `text`, e.g. a call's arguments: the same for the same text
/// in a run, so that the host answers alike, and different in another run. The
/// text's hash seeds splitmix64, which makes as much data as `get-random` gives.
#[allow(dead_code)]
fn fuzz_data(text: &str) -> Vec<u8> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    FUZZ_SEED.with(|seed| seed.hash(&mut hasher));
    text.hash(&mut hasher);
    let mut state = hasher.finish();
    (0..128)
        .flat_map(|_| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (z ^ (z >> 31)).to_le_bytes()
        })
        .collect()
}
/// Generates a value of the type in trace form. Its labels are chosen, not yet bound:
/// Γ changes only when the call elaborates the value.
trait Generate: ValueTyped {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value>;
}
macro_rules! impl_generate_leaf {
    ($($t:ty),*) => {
        $(impl Generate for $t { fn generate(g : & mut Generator < '_, '_ >) -> Result <
        Value > { Ok(g.u.arbitrary:: < $t > () ? .to_value()) } })*
    };
}
impl_generate_leaf!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String);
impl<T: Generate> Generate for Vec<T> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let len = g.u.int_in_range(0..=8usize)?;
        let items = (0..len).map(|_| T::generate(g)).collect::<Result<Vec<_>>>()?;
        Ok(Value::make_list(&Self::value_type(), items).unwrap())
    }
}
impl<T: Generate> Generate for Option<T> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let val = if g.u.arbitrary::<bool>()? { Some(T::generate(g)?) } else { None };
        Ok(Value::make_option(&Self::value_type(), val).unwrap())
    }
}
impl<T: Generate, U: Generate> Generate for core::result::Result<T, U> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let val = if g.u.arbitrary::<bool>()? {
            Ok(Some(T::generate(g)?))
        } else {
            Err(Some(U::generate(g)?))
        };
        Ok(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl<U: Generate> Generate for core::result::Result<(), U> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let val = if g.u.arbitrary::<bool>()? {
            Ok(None)
        } else {
            Err(Some(U::generate(g)?))
        };
        Ok(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl<T: Generate> Generate for core::result::Result<T, ()> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let val = if g.u.arbitrary::<bool>()? {
            Ok(Some(T::generate(g)?))
        } else {
            Err(None)
        };
        Ok(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl Generate for core::result::Result<(), ()> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let val = if g.u.arbitrary::<bool>()? { Ok(None) } else { Err(None) };
        Ok(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl Generate for wit_bindgen::rt::async_support::ErrorContext {
    fn generate(_g: &mut Generator<'_, '_>) -> Result<Value> {
        Ok(Value::make_handle("error-context".into()))
    }
}
impl<T0: Generate> Generate for (T0,) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![T0::generate(g) ?];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Generate, T1: Generate> Generate for (T0, T1) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![T0::generate(g) ?, T1::generate(g) ?];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Generate, T1: Generate, T2: Generate> Generate for (T0, T1, T2) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Generate, T1: Generate, T2: Generate, T3: Generate> Generate
for (T0, T1, T2, T3) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![
            T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?, T3::generate(g) ?
        ];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Generate, T1: Generate, T2: Generate, T3: Generate, T4: Generate> Generate
for (T0, T1, T2, T3, T4) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![
            T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?, T3::generate(g) ?,
            T4::generate(g) ?
        ];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<
    T0: Generate,
    T1: Generate,
    T2: Generate,
    T3: Generate,
    T4: Generate,
    T5: Generate,
> Generate for (T0, T1, T2, T3, T4, T5) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![
            T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?, T3::generate(g) ?,
            T4::generate(g) ?, T5::generate(g) ?
        ];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<
    T0: Generate,
    T1: Generate,
    T2: Generate,
    T3: Generate,
    T4: Generate,
    T5: Generate,
    T6: Generate,
> Generate for (T0, T1, T2, T3, T4, T5, T6) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![
            T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?, T3::generate(g) ?,
            T4::generate(g) ?, T5::generate(g) ?, T6::generate(g) ?
        ];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<
    T0: Generate,
    T1: Generate,
    T2: Generate,
    T3: Generate,
    T4: Generate,
    T5: Generate,
    T6: Generate,
    T7: Generate,
> Generate for (T0, T1, T2, T3, T4, T5, T6, T7) {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let vals = vec![
            T0::generate(g) ?, T1::generate(g) ?, T2::generate(g) ?, T3::generate(g) ?,
            T4::generate(g) ?, T5::generate(g) ?, T6::generate(g) ?, T7::generate(g) ?
        ];
        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl Replay for exports::test::host::types::Point {
    #[allow(unused_variables)]
    fn replay(value: &Value) -> Self {
        let fields: std::collections::BTreeMap<_, _> = value.unwrap_record().collect();
        exports::test::host::types::Point {
            x: Replay::replay(&fields["x"]),
            y: Replay::replay(&fields["y"]),
            label: Replay::replay(&fields["label"]),
        }
    }
    #[allow(unused_variables)]
    fn consume(self) {
        Replay::consume(self.x);
        Replay::consume(self.y);
        Replay::consume(self.label);
    }
}
impl Replay for exports::test::host::types::Shape {
    fn replay(value: &Value) -> Self {
        match value.unwrap_variant() {
            (ref case, Some(val)) if case == "circle" => {
                exports::test::host::types::Shape::Circle(Replay::replay(&val))
            }
            (ref case, Some(val)) if case == "rect" => {
                exports::test::host::types::Shape::Rect(Replay::replay(&val))
            }
            (ref case, Some(val)) if case == "HTTP-error" => {
                exports::test::host::types::Shape::HttpError(Replay::replay(&val))
            }
            (ref case, None) if case == "empty" => {
                exports::test::host::types::Shape::Empty
            }
            _ => unreachable!(),
        }
    }
    fn consume(self) {
        match self {
            exports::test::host::types::Shape::Circle(x) => Replay::consume(x),
            exports::test::host::types::Shape::Rect(x) => Replay::consume(x),
            exports::test::host::types::Shape::HttpError(x) => Replay::consume(x),
            exports::test::host::types::Shape::Empty => {}
        }
    }
}
impl Replay for exports::test::host::types::Color {
    fn replay(value: &Value) -> Self {
        match value.unwrap_variant() {
            (ref case, None) if case == "red" => exports::test::host::types::Color::Red,
            (ref case, None) if case == "green" => {
                exports::test::host::types::Color::Green
            }
            (ref case, None) if case == "DNS-blue" => {
                exports::test::host::types::Color::DnsBlue
            }
            _ => unreachable!(),
        }
    }
    fn consume(self) {
        match self {
            exports::test::host::types::Color::Red => {}
            exports::test::host::types::Color::Green => {}
            exports::test::host::types::Color::DnsBlue => {}
        }
    }
}
impl Replay for exports::test::host::types::Perms {
    fn replay(value: &Value) -> Self {
        let flags: Vec<_> = value.unwrap_flags().map(|f| f.into_owned()).collect();
        let mut res = exports::test::host::types::Perms::empty();
        if flags.iter().any(|flag| flag == "read") {
            res |= exports::test::host::types::Perms::READ;
        }
        if flags.iter().any(|flag| flag == "write") {
            res |= exports::test::host::types::Perms::WRITE;
        }
        if flags.iter().any(|flag| flag == "exec") {
            res |= exports::test::host::types::Perms::EXEC;
        }
        res
    }
}
impl Replay for exports::test::host::types::Counter {
    fn replay(value: &Value) -> Self {
        let label = __label(value, false);
        {
            let __m = MockedResource::new();
            proxy::util::gamma::bind(
                &label,
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                __m.id,
                false,
            );
            exports::test::host::types::Counter::new(__m)
        }
    }
}
impl<'a> Replay for exports::test::host::types::CounterBorrow<'a> {
    #[allow(unreachable_code, unused_variables)]
    fn replay(value: &Value) -> Self {
        let label = __label(value, true);
        unreachable!()
    }
}
#[allow(dead_code)]
trait Replay: Sized {
    fn replay(value: &Value) -> Self;
    fn replay_payload(value: Option<&Value>) -> Self {
        Self::replay(value.expect("the case has a payload"))
    }
    #[allow(dead_code)]
    fn consume(self) {}
}
/// The WAVE value of `text`, of type `T`.
#[allow(dead_code)]
fn wave_value<T: ValueTyped>(text: &str) -> Value {
    __parse(&T::value_type(), text)
}
macro_rules! impl_replay_primitive {
    ($($t:ty),*) => {
        $(impl Replay for $t { fn replay(value : & Value) -> Self { value.to_rust() } })*
    };
}
impl_replay_primitive!(
    bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String
);
impl Replay for () {
    fn replay(_value: &Value) -> Self {}
    fn replay_payload(_value: Option<&Value>) -> Self {}
}
impl<T: Replay> Replay for Vec<T> {
    fn replay(value: &Value) -> Self {
        value.unwrap_list().map(|x| T::replay(&x)).collect()
    }
    fn consume(self) {
        self.into_iter().for_each(Replay::consume);
    }
}
impl<T: Replay> Replay for Option<T> {
    fn replay(value: &Value) -> Self {
        value.unwrap_option().map(|x| T::replay(&x))
    }
    fn consume(self) {
        self.into_iter().for_each(Replay::consume);
    }
}
impl<T: Replay, E: Replay> Replay for core::result::Result<T, E> {
    fn replay(value: &Value) -> Self {
        match value.unwrap_result() {
            Ok(x) => Ok(T::replay_payload(x.as_deref())),
            Err(x) => Err(E::replay_payload(x.as_deref())),
        }
    }
    fn consume(self) {
        match self {
            Ok(x) => x.consume(),
            Err(x) => x.consume(),
        }
    }
}
macro_rules! impl_replay_tuple {
    ($($T:ident),+) => {
        impl < $($T : Replay),+ > Replay for ($($T,)+) { fn replay(value : & Value) ->
        Self { let mut items = value.unwrap_tuple(); ($($T ::replay(& items.next()
        .unwrap()),)+) } #[allow(non_snake_case)] fn consume(self) { let ($($T,)+) =
        self; $($T .consume();)+ } }
    };
}
impl_replay_tuple!(T1);
impl_replay_tuple!(T1, T2);
impl_replay_tuple!(T1, T2, T3);
impl_replay_tuple!(T1, T2, T3, T4);
impl_replay_tuple!(T1, T2, T3, T4, T5);
impl_replay_tuple!(T1, T2, T3, T4, T5, T6);
impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7);
impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7, T8);
impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9);
impl Replay for wit_bindgen::rt::async_support::ErrorContext {
    fn replay(_value: &Value) -> Self {
        Self::new("")
    }
}
impl Relate for exports::test::host::types::Point {
    const HAS: bool = false || <i32 as Relate>::HAS || <i32 as Relate>::HAS
        || <::core::option::Option<String> as Relate>::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let fields = e
            .map(|e| {
                e.unwrap_record()
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect::<std::collections::BTreeMap<_, _>>()
            });
        let ty = Self::value_type();
        let fields = vec![
            ("x", self.x.relate(s, __field(& fields, "x"))), ("y", self.y.relate(s,
            __field(& fields, "y"))), ("label", self.label.relate(s, __field(& fields,
            "label")))
        ];
        Value::make_record(&ty, fields).unwrap()
    }
}
impl Relate for exports::test::host::types::Shape {
    const HAS: bool = false || <u32 as Relate>::HAS
        || <exports::test::host::types::Point as Relate>::HAS || <String as Relate>::HAS;
    #[allow(unused_variables)]
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let ty = Self::value_type();
        let ev = e
            .map(|e| {
                let (case, p) = e.unwrap_variant();
                (case.into_owned(), p.map(|p| p.into_owned()))
            });
        match self {
            Self::Circle(x) => {
                let p = __case(&ev, "circle", true);
                Value::make_variant(&ty, "circle", Some(x.relate(s, p)))
            }
            Self::Rect(x) => {
                let p = __case(&ev, "rect", true);
                Value::make_variant(&ty, "rect", Some(x.relate(s, p)))
            }
            Self::HttpError(x) => {
                let p = __case(&ev, "HTTP-error", true);
                Value::make_variant(&ty, "HTTP-error", Some(x.relate(s, p)))
            }
            Self::Empty => {
                __case(&ev, "empty", false);
                Value::make_variant(&ty, "empty", None)
            }
        }
            .unwrap()
    }
}
impl Relate for exports::test::host::types::Color {
    const HAS: bool = false;
    #[allow(unused_variables)]
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let ty = Self::value_type();
        let ev = e
            .map(|e| {
                let (case, p) = e.unwrap_variant();
                (case.into_owned(), p.map(|p| p.into_owned()))
            });
        match self {
            Self::Red => {
                __case(&ev, "red", false);
                Value::make_variant(&ty, "red", None)
            }
            Self::Green => {
                __case(&ev, "green", false);
                Value::make_variant(&ty, "green", None)
            }
            Self::DnsBlue => {
                __case(&ev, "DNS-blue", false);
                Value::make_variant(&ty, "DNS-blue", None)
            }
        }
            .unwrap()
    }
}
impl Relate for exports::test::host::types::Perms {}
impl Relate for exports::test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.get::<MockedResource>().id,
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for exports::test::host::types::CounterBorrow<'a> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.get::<MockedResource>().id,
            true,
            s,
            e,
        )
    }
}
/// The side that sends a value.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sender {
    Guest,
    Host,
}
#[allow(dead_code)]
fn __ty(
    owner: proxy::util::gamma::Owner,
    name: &str,
) -> proxy::util::gamma::ResourceType {
    proxy::util::gamma::ResourceType {
        owner,
        name: name.to_string(),
    }
}
/// Traps with `message`, which the component holding Γ prints: the generated
/// components' own panics have no message.
#[allow(dead_code)]
fn __fail(message: String) -> ! {
    proxy::util::gamma::fail(&message);
    unreachable!()
}
#[allow(dead_code)]
fn __parse(ty: &Type, wave: &str) -> Value {
    wasm_wave::from_str(ty, wave)
        .unwrap_or_else(|err| __fail(format!("invalid value {wave}: {err}")))
}
#[allow(dead_code)]
fn __handle_value(borrow: bool, label: &str) -> Value {
    let label = if borrow { format!("borrow-{label}") } else { label.to_string() };
    Value::make_handle(label.into())
}
/// The label of a handle value in the trace, which must be own or a borrow.
#[allow(dead_code)]
fn __label(e: &Value, borrow: bool) -> String {
    let label = e.unwrap_handle();
    let (is_borrow, label) = match label.strip_prefix("borrow-") {
        Some(label) => (true, label.to_string()),
        None => (false, label.to_string()),
    };
    if is_borrow != borrow {
        let kind = |b| if b { "a borrow" } else { "an own handle" };
        __fail(
            format!(
                "the trace has {} #{label}, where the guest has {}", kind(is_borrow),
                kind(borrow)
            ),
        );
    }
    label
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
/// The resource rules (Bind, Lend, Move, Borrow) for an occurrence of the resource
/// `id` of type `ty`, sent by `s`. With `e`, the trace's value, the label comes from
/// it (Check); otherwise from Γ (Synth). Returns the occurrence's handle value.
#[allow(dead_code)]
fn __relate_resource(
    ty: &proxy::util::gamma::ResourceType,
    id: u32,
    borrow: bool,
    s: Sender,
    e: Option<&Value>,
) -> Value {
    use proxy::util::gamma::Owner;
    let owner_sends = matches!(
        (ty.owner, s), (Owner::Host, Sender::Host) | (Owner::Guest, Sender::Guest)
    );
    let label = match e {
        Some(e) => __label(e, borrow),
        None if owner_sends => proxy::util::gamma::fresh(ty),
        None => {
            proxy::util::gamma::label_of(ty, id)
                .unwrap_or_else(|| {
                    __fail(format!("the guest sent a {} that has no label", ty.name))
                })
        }
    };
    let check = |found: u32| {
        if found != id {
            let sent = proxy::util::gamma::label_of(ty, id)
                .map(|l| format!("#{l}"))
                .unwrap_or_else(|| "a resource without a label".to_string());
            __fail(format!("the trace has #{label}, the guest sent {sent}"));
        }
    };
    match (owner_sends, borrow) {
        (true, false) => proxy::util::gamma::bind(&label, ty, id, false),
        (true, true) if s == Sender::Host => {
            proxy::util::gamma::bind(&label, ty, id, true)
        }
        (true, true) => {
            __fail(format!("the guest lends its own #{label}, which WIT can't express"))
        }
        (false, false) => check(proxy::util::gamma::consume(&label, ty)),
        (false, true) => check(proxy::util::gamma::lookup(&label, ty)),
    }
    __handle_value(borrow, &label)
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
/// The guest's value in trace form: checked against `expected`, the trace's WAVE text
/// of it, which gives it the trace's labels (Check), or, without, with labels from Γ
/// (Synth).
#[allow(dead_code)]
fn guest_wave<T: Relate + ValueTyped>(value: &T, expected: Option<String>) -> String {
    let expected = expected.map(|wave| __parse(&T::value_type(), &wave));
    wasm_wave::to_string(&value.relate(Sender::Guest, expected.as_ref())).unwrap()
}
/// Relates a value S sends to the trace, applying Γ's rules to its occurrences.
trait Relate: ToValue {
    /// Whether a value of the type can contain a resource. Without one, the value is a
    /// leaf.
    const HAS: bool = false;
    fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
        __leaf(self.to_value(), e)
    }
    /// Check: the guest sent `self`, and the trace has `expected`.
    #[allow(dead_code)]
    fn check(&self, expected: &Value) {
        self.relate(Sender::Guest, Some(expected));
    }
    /// Synth: `s` sent `self`; returns its trace form.
    #[allow(dead_code)]
    fn synth(&self, s: Sender) -> Value {
        self.relate(s, None)
    }
}
macro_rules! impl_relate_leaf {
    ($($t:ty),*) => {
        $(impl Relate for $t {})*
    };
}
impl_relate_leaf!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String);
impl<'a> Relate for &'a str {}
impl<T: Relate + ValueTyped> Relate for Vec<T> {
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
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
            .map(|(i, x)| x.relate(s, __item(&items, i)))
            .collect();
        Value::make_list(&Self::value_type(), vals).unwrap()
    }
}
impl<T: Relate + ValueTyped> Relate for Option<T> {
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let inner = e.map(|e| e.unwrap_option().map(|v| v.into_owned()));
        let val = match (self, &inner) {
            (Some(x), None) => Some(x.relate(s, None)),
            (Some(x), Some(Some(v))) => Some(x.relate(s, Some(v))),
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
impl<T: Relate + ValueTyped, U: Relate + ValueTyped> Relate for Result<T, U> {
    const HAS: bool = T::HAS || U::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(x) => Ok(Some(x.relate(s, __result(e, true).as_ref()))),
            Err(x) => Err(Some(x.relate(s, __result(e, false).as_ref()))),
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl<U: Relate + ValueTyped> Relate for Result<(), U> {
    const HAS: bool = U::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(()) => {
                __result(e, true);
                Ok(None)
            }
            Err(x) => Err(Some(x.relate(s, __result(e, false).as_ref()))),
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl<T: Relate + ValueTyped> Relate for Result<T, ()> {
    const HAS: bool = T::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let val = match self {
            Ok(x) => Ok(Some(x.relate(s, __result(e, true).as_ref()))),
            Err(()) => {
                __result(e, false);
                Err(None)
            }
        };
        Value::make_result(&Self::value_type(), val).unwrap()
    }
}
impl Relate for Result<(), ()> {}
impl<T0: Relate + ValueTyped> Relate for (T0,) {
    const HAS: bool = false || T0::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            1usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![self.0.relate(s, __item(& items, 0usize))];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<T0: Relate + ValueTyped, T1: Relate + ValueTyped> Relate for (T0, T1) {
    const HAS: bool = false || T0::HAS || T1::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            2usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl<T0: Relate + ValueTyped, T1: Relate + ValueTyped, T2: Relate + ValueTyped> Relate
for (T0, T1, T2) {
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            3usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize))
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
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            4usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize)), self.3.relate(s,
            __item(& items, 3usize))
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
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            5usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize)), self.3.relate(s,
            __item(& items, 3usize)), self.4.relate(s, __item(& items, 4usize))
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
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            6usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize)), self.3.relate(s,
            __item(& items, 3usize)), self.4.relate(s, __item(& items, 4usize)), self.5
            .relate(s, __item(& items, 5usize))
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
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS || T6::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            7usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize)), self.3.relate(s,
            __item(& items, 3usize)), self.4.relate(s, __item(& items, 4usize)), self.5
            .relate(s, __item(& items, 5usize)), self.6.relate(s, __item(& items,
            6usize))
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
    const HAS: bool = false || T0::HAS || T1::HAS || T2::HAS || T3::HAS || T4::HAS
        || T5::HAS || T6::HAS || T7::HAS;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        if !Self::HAS {
            return __leaf(self.to_value(), e);
        }
        let items = __items(
            e,
            8usize,
            |e| e.unwrap_tuple().map(|v| v.into_owned()).collect(),
        );
        let vals = vec![
            self.0.relate(s, __item(& items, 0usize)), self.1.relate(s, __item(& items,
            1usize)), self.2.relate(s, __item(& items, 2usize)), self.3.relate(s,
            __item(& items, 3usize)), self.4.relate(s, __item(& items, 4usize)), self.5
            .relate(s, __item(& items, 5usize)), self.6.relate(s, __item(& items,
            6usize)), self.7.relate(s, __item(& items, 7usize))
        ];
        Value::make_tuple(&Self::value_type(), vals).unwrap()
    }
}
impl Relate for wit_bindgen::rt::async_support::ErrorContext {
    const HAS: bool = true;
    fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
        __leaf(Value::make_handle("error-context".into()), e)
    }
}
/// The trace's line that the guest's line about `key` must match, in replay.
#[allow(dead_code)]
fn trace_expected(key: LineKey) -> Option<Line> {
    {
        let _ = key;
        None
    }
}
/// The trace's WAVE text of argument `idx` of the call `expected`, if it is a call.
#[allow(dead_code)]
fn trace_expected_arg(expected: &Option<Line>, idx: usize) -> Option<String> {
    match expected {
        Some(Line { event: Event::Call(call), .. }) => call.args.get(idx).cloned(),
        _ => None,
    }
}
/// The trace's WAVE text of the value of `expected`: a `return`'s, or a future's.
#[allow(dead_code)]
fn trace_expected_value(expected: &Option<Line>) -> Option<String> {
    match expected {
        Some(Line { event: Event::Return(ret), .. }) => ret.value.clone(),
        Some(Line { event: Event::Value(value), .. }) => Some(value.value.clone()),
        _ => None,
    }
}
use bindings::proxy::recorder::types::*;
thread_local! {
    static TASK_ID : std::cell::Cell < u32 > = const { std::cell::Cell::new(0) };
}
#[allow(dead_code)]
fn trace_task_id(table: Table) -> TaskId {
    let id = TASK_ID
        .with(|id| {
            id.set(id.get() + 1);
            id.get()
        });
    TaskId { table, id }
}
#[allow(dead_code)]
fn trace_call(
    by: Party,
    id: TaskId,
    func: &str,
    is_async: bool,
    args: Vec<String>,
) -> Line {
    let call = Call {
        id,
        is_async,
        func: func.to_string(),
        args,
    };
    Line {
        by,
        at: None,
        event: Event::Call(call),
    }
}
#[allow(dead_code)]
fn trace_return(by: Party, id: TaskId, value: Option<String>) -> Line {
    let ret = ReturnValue { id, value };
    Line {
        by,
        at: None,
        event: Event::Return(ret),
    }
}
#[allow(dead_code)]
fn trace_drop(by: Party, table: Table, name: String) -> Line {
    let label = Label { table, name };
    Line {
        by,
        at: None,
        event: Event::Drop(label),
    }
}
/// The value of the `return` among the host's answers to a call.
#[allow(dead_code)]
fn trace_return_value(answers: Vec<Line>) -> Option<String> {
    answers
        .into_iter()
        .find_map(|line| match line.event {
            Event::Return(ret) => Some(ret.value),
            _ => None,
        })
        .expect("the trace doesn't answer the call")
}
/// The guard over an async import call while its wrapper waits (see `cancel_defs` in the
/// generator); `done` once it returns.
#[allow(dead_code)]
struct TraceCancel(Option<TaskId>);
impl TraceCancel {
    #[allow(dead_code)]
    fn done(mut self) {
        self.0 = None;
    }
}
impl Drop for TraceCancel {
    fn drop(&mut self) {
        if let Some(id) = self.0 {
            proxy::recorder::record::record(
                &Line {
                    by: Party::Guest,
                    at: None,
                    event: Event::Cancel(id),
                },
            );
            proxy::recorder::record::record(
                &Line {
                    by: Party::Host,
                    at: None,
                    event: Event::Cancelled(id),
                },
            );
        }
    }
}
#[allow(dead_code)]
const TRACE_TABLE: Table = Table::Imports;
#[allow(dead_code)]
fn trace_at() -> u32 {
    current_step()
}
#[allow(dead_code)]
async fn trace_reach(at: Option<u32>) {
    if let Some(at) = at {
        reach_step(at).await;
    }
}
/// The label of the own handle value a drop has, e.g. `#session-2`.
#[allow(dead_code)]
fn __drop_label(handle: &str) -> String {
    let label = handle.strip_prefix('#').unwrap_or(handle);
    if label.starts_with("borrow-") {
        __fail(format!("the trace drops a borrow, {handle}"));
    }
    label.to_string()
}
type Job = std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>;
#[derive(Default)]
struct Executor {
    queue: Vec<Job>,
    stopped: bool,
    waker: Option<std::task::Waker>,
}
thread_local! {
    static EXECUTOR : std::cell::RefCell < Executor > =
    std::cell::RefCell::new(Executor::default()); static STEP : std::cell::Cell < u32 > =
    const { std::cell::Cell::new(0) }; static WAKE_AGAIN : std::cell::Cell < bool > =
    const { std::cell::Cell::new(false) }; static HELD : std::cell::Cell < u32 > = const
    { std::cell::Cell::new(0) }; static WOKEN_WHILE_HELD : std::cell::Cell < bool > =
    const { std::cell::Cell::new(false) }; static PROBE : std::cell::Cell < bool > =
    const { std::cell::Cell::new(false) }; static PROBED : std::cell::Cell < bool > =
    const { std::cell::Cell::new(false) };
}
/// Counts a step, and returns it.
#[allow(dead_code)]
fn next_step() -> u32 {
    STEP.set(STEP.get() + 1);
    STEP.get()
}
/// The step a job runs in.
#[allow(dead_code)]
fn current_step() -> u32 {
    STEP.get()
}
/// Waits, from any task, until the executor has run `runs` more times, and returns the step of
/// the last run.
#[allow(dead_code)]
async fn wait_for_runs(runs: u32) -> u32 {
    let mut left = runs;
    wait_for_run(move || {
            if left == 0 {
                return true;
            }
            left -= 1;
            false
        })
        .await
}
/// Waits, from any task, until a run of the executor in `step` or later, or returns at once if
/// the count is already there, e.g. replay's for a host line recorded in that step, which checks
/// that it came in that step.
#[allow(dead_code)]
async fn wait_until_step(step: u32) {
    if current_step() >= step {
        return;
    }
    wait_for_run(move || current_step() >= step).await;
}
/// Waits, from any task, as `wait_until_step` does, and takes the next step, of a host line
/// `start` makes, e.g. an export call's arrival, which it returns: the one after the run it
/// waited for, as the executor doesn't run in between (see `wait_for_run`).
#[allow(dead_code)]
async fn step_after(step: u32) -> u32 {
    wait_until_step(step).await;
    next_step()
}
/// Waits, in a job of the executor, until its run in `step`, waking the executor itself until
/// then, e.g. replay's job for a copy recorded in that step.
///
/// Panics if the count passed `step`: replay diverged from the recording.
#[allow(dead_code)]
async fn reach_step(step: u32) {
    std::future::poll_fn(|_| {
            let now = current_step();
            assert!(
                now <= step, "replay reached step {now} before the run in step {step}"
            );
            if now == step {
                std::task::Poll::Ready(())
            } else {
                WAKE_AGAIN.set(true);
                std::task::Poll::Pending
            }
        })
        .await
}
/// Waits until a run of the executor in which `done` returns true, and returns its step. A job
/// asks in each run, waking the executor itself in between, as no host event would.
async fn wait_for_run(mut done: impl FnMut() -> bool + 'static) -> u32 {
    let job = std::future::poll_fn(move |_| {
        if done() {
            return std::task::Poll::Ready(());
        }
        WAKE_AGAIN.set(true);
        std::task::Poll::Pending
    });
    wait_for_job(job).await.1
}
/// Runs `job` in the executor, from any task, and returns its value, and the step of the run it
/// completed in, e.g. record mode's host call that blocked, whose completion wakes the executor.
///
/// The executor doesn't run again until the waiting task resumes, e.g. for a guest's event, so
/// that what the task does next, e.g. return a STARTED call, or take an export call's step,
/// follows the run it waited for, in record and replay alike: replay knows only the step.
///
/// `job` may borrow from the waiting task, e.g. a host call on the resource the guest passed: it
/// is only polled while the waiting task waits, and dropped if the task is dropped first, e.g.
/// the guest cancelled its call, which cancels the host's call too.
#[allow(dead_code)]
async fn wait_for_job<'a, T: 'static>(
    job: impl std::future::Future<Output = T> + 'a,
) -> (T, u32) {
    type Job<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + 'a>>;
    struct Done<T> {
        job: Option<Job<'static, T>>,
        value: Option<(T, u32)>,
        waker: Option<std::task::Waker>,
        held: bool,
    }
    /// The waiting task's side, which drops the job if it is still pending, and releases the
    /// executor once the task resumes, or is dropped first.
    struct Waiter<T>(std::rc::Rc<std::cell::RefCell<Done<T>>>);
    impl<T> Drop for Waiter<T> {
        fn drop(&mut self) {
            let mut done = self.0.borrow_mut();
            drop(done.job.take());
            if std::mem::take(&mut done.held) {
                HELD.set(HELD.get() - 1);
                if HELD.get() == 0 && WOKEN_WHILE_HELD.replace(false) {
                    wake_executor();
                }
            }
        }
    }
    let job: Job<'a, T> = Box::pin(job);
    let job: Job<'static, T> = unsafe { std::mem::transmute(job) };
    let done = Done {
        job: Some(job),
        value: None,
        waker: None,
        held: false,
    };
    let waiter = Waiter(std::rc::Rc::new(std::cell::RefCell::new(done)));
    let job_shared = waiter.0.clone();
    spawn(
        std::future::poll_fn(move |cx| {
            let mut shared = job_shared.borrow_mut();
            let Some(job) = shared.job.as_mut() else {
                return std::task::Poll::Ready(());
            };
            let std::task::Poll::Ready(value) = job.as_mut().poll(cx) else {
                return std::task::Poll::Pending;
            };
            shared.job = None;
            HELD.set(HELD.get() + 1);
            shared.value = Some((value, current_step()));
            shared.held = true;
            if let Some(waker) = shared.waker.take() {
                waker.wake();
            }
            std::task::Poll::Ready(())
        }),
    );
    let value = std::future::poll_fn(|cx| {
            let mut shared = waiter.0.borrow_mut();
            match shared.value.take() {
                Some(value) => std::task::Poll::Ready(value),
                None => {
                    shared.waker = Some(cx.waker().clone());
                    std::task::Poll::Pending
                }
            }
        })
        .await;
    drop(waiter);
    value
}
/// Queues `job`, from any function, sync or async.
#[allow(dead_code)]
fn spawn(job: impl std::future::Future<Output = ()> + 'static) {
    EXECUTOR
        .with_borrow_mut(|e| {
            e.queue.push(Box::pin(job));
        });
    wake_executor();
}
/// Wakes `run_executor` from another task, with wit-bindgen's `inter-task-wakeup`.
fn wake_executor() {
    let waker = EXECUTOR.with_borrow_mut(|e| e.waker.take());
    if let Some(waker) = waker {
        waker.wake();
    }
}
/// Polls the queued jobs until `stop_executor` is called and they are all done.
#[allow(dead_code)]
async fn run_executor() {
    let mut running: Vec<Job> = Vec::new();
    std::future::poll_fn(|cx| {
            if PROBE.replace(false) {
                PROBED.set(true);
                cx.waker().wake_by_ref();
                return std::task::Poll::Pending;
            }
            PROBED.set(false);
            if HELD.get() > 0 {
                WOKEN_WHILE_HELD.set(true);
                EXECUTOR.with_borrow_mut(|e| e.waker = Some(cx.waker().clone()));
                return std::task::Poll::Pending;
            }
            next_step();
            WAKE_AGAIN.set(false);
            running.retain_mut(|job| job.as_mut().poll(cx).is_pending());
            loop {
                let mut queued = EXECUTOR
                    .with_borrow_mut(|e| std::mem::take(&mut e.queue));
                if queued.is_empty() {
                    break;
                }
                queued.retain_mut(|job| job.as_mut().poll(cx).is_pending());
                running.append(&mut queued);
            }
            EXECUTOR
                .with_borrow_mut(|e| {
                    if e.stopped && running.is_empty() {
                        std::task::Poll::Ready(())
                    } else {
                        e.waker = Some(cx.waker().clone());
                        if WAKE_AGAIN.get() {
                            cx.waker().wake_by_ref();
                        }
                        std::task::Poll::Pending
                    }
                })
        })
        .await
}
/// The callback of the executor's task, which `run` exports, in place of wit-bindgen's (see
/// `patch_bindings` in the generator). Resumed after a yield, e.g. by a job waiting for a later
/// step, the executor first takes an event that came meanwhile, as a waiting executor woken by
/// that event does, e.g. in record mode: wit-bindgen would only take it after a poll, in the
/// next run. So its first poll is a probe, which only wakes it: wit-bindgen then takes a
/// pending event, if any, and polls it again. If there was none, wit-bindgen yields, and the
/// callback runs it at once instead.
#[allow(dead_code)]
unsafe fn executor_callback(event0: u32, event1: u32, event2: u32) -> u32 {
    const EVENT_NONE: u32 = 0;
    if event0 == EVENT_NONE {
        PROBE.set(true);
    }
    let code = unsafe {
        wit_bindgen::rt::async_support::callback(event0, event1, event2)
    };
    if PROBED.replace(false) {
        return unsafe { wit_bindgen::rt::async_support::callback(EVENT_NONE, 0, 0) };
    }
    code
}
#[allow(dead_code)]
fn stop_executor() {
    EXECUTOR.with_borrow_mut(|e| e.stopped = true);
    wake_executor();
}
