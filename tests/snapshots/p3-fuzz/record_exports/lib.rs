mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
impl exports::proxy::recorder::start_replay::Guest for Stub {
    async fn start() -> () {
        static PANIC_HOOK: std::sync::Once = std::sync::Once::new();
        PANIC_HOOK
            .call_once(|| std::panic::set_hook(
                Box::new(|info| proxy::recorder::record::fail(&info.to_string())),
            ));
        let __executor = wit_bindgen::spawn_local(proxy::conversion::executor::run());
        let __buf = proxy::util::debug::get_random();
        let mut u = Unstructured::new(&__buf);
        for _ in 0..10 {
            let idx = u.int_in_range(1..=3usize).unwrap();
            'call: {
                match idx {
                    1usize => {
                        let __w: Vec<Value> = {
                            let mut __g = Generator {
                                u: &mut u,
                                used: Vec::new(),
                            };
                            vec![
                                match < String as Generate > ::generate(& mut __g) { Ok(w)
                                => w, Err(_) => break 'call, }
                            ]
                        };
                        let __runs = u.int_in_range(0..=3u8).unwrap() as u32;
                        let __at = proxy::conversion::executor::step_after(
                                proxy::conversion::executor::current_step() + __runs,
                            )
                            .await;
                        let res = {
                            let url: String = Replay::replay(&__w[0usize]);
                            let __id = trace_task_id(Table::Exports);
                            let __params: Vec<String> = __w
                                .iter()
                                .map(|w| wasm_wave::to_string(w).unwrap())
                                .collect();
                            proxy::recorder::record::record(
                                &Line {
                                    at: Some(__at),
                                    ..trace_call(
                                        Party::Host,
                                        __id,
                                        "test:p3/api@0.1.0.handle",
                                        true,
                                        __params,
                                    )
                                },
                            );
                            let res = call_export(__id, test::p3::api::handle(url))
                                .await;
                            trace_guest(
                                &trace_return(
                                    Party::Guest,
                                    __id,
                                    Some(
                                        guest_wave(
                                            &res,
                                            trace_expected_value(&trace_expected(LineKey::Task(__id))),
                                        ),
                                    ),
                                ),
                            );
                            res
                        };
                        Replay::consume(res);
                        proxy::util::gamma::end_scope();
                        SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                    }
                    2usize => {
                        let __w: Vec<Value> = {
                            let mut __g = Generator {
                                u: &mut u,
                                used: Vec::new(),
                            };
                            vec![
                                match < u16 as Generate > ::generate(& mut __g) { Ok(w) =>
                                w, Err(_) => break 'call, }
                            ]
                        };
                        let __runs = u.int_in_range(0..=3u8).unwrap() as u32;
                        let __at = proxy::conversion::executor::step_after(
                                proxy::conversion::executor::current_step() + __runs,
                            )
                            .await;
                        let res = {
                            let port: u16 = Replay::replay(&__w[0usize]);
                            let __id = trace_task_id(Table::Exports);
                            let __params: Vec<String> = __w
                                .iter()
                                .map(|w| wasm_wave::to_string(w).unwrap())
                                .collect();
                            proxy::recorder::record::record(
                                &Line {
                                    at: Some(__at),
                                    ..trace_call(
                                        Party::Host,
                                        __id,
                                        "test:p3/api@0.1.0.serve",
                                        true,
                                        __params,
                                    )
                                },
                            );
                            let res = call_export(__id, test::p3::api::serve(port))
                                .await;
                            trace_guest(
                                &trace_return(
                                    Party::Guest,
                                    __id,
                                    Some(
                                        guest_wave(
                                            &res,
                                            trace_expected_value(&trace_expected(LineKey::Task(__id))),
                                        ),
                                    ),
                                ),
                            );
                            res
                        };
                        Replay::consume(res);
                        proxy::util::gamma::end_scope();
                        SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                    }
                    3usize => {
                        let __w: Vec<Value> = {
                            let mut __g = Generator {
                                u: &mut u,
                                used: Vec::new(),
                            };
                            vec![
                                match < wit_bindgen::rt::async_support::StreamReader < u8 >
                                as Generate > ::generate(& mut __g) { Ok(w) => w, Err(_) =>
                                break 'call, }
                            ]
                        };
                        let __runs = u.int_in_range(0..=3u8).unwrap() as u32;
                        let __at = proxy::conversion::executor::step_after(
                                proxy::conversion::executor::current_step() + __runs,
                            )
                            .await;
                        let res = {
                            let s: wit_bindgen::rt::async_support::StreamReader<u8> = Replay::replay(
                                &__w[0usize],
                            );
                            let __id = trace_task_id(Table::Exports);
                            let __params: Vec<String> = __w
                                .iter()
                                .map(|w| wasm_wave::to_string(w).unwrap())
                                .collect();
                            proxy::recorder::record::record(
                                &Line {
                                    at: Some(__at),
                                    ..trace_call(
                                        Party::Host,
                                        __id,
                                        "test:p3/api@0.1.0.echo",
                                        false,
                                        __params,
                                    )
                                },
                            );
                            let res = test::p3::api::echo(s);
                            trace_guest(
                                &trace_return(
                                    Party::Guest,
                                    __id,
                                    Some(
                                        guest_wave(
                                            &res,
                                            trace_expected_value(&trace_expected(LineKey::Task(__id))),
                                        ),
                                    ),
                                ),
                            );
                            res
                        };
                        Replay::consume(res);
                        proxy::util::gamma::end_scope();
                        SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                    }
                    _ => unreachable!(),
                }
            }
        }
        join_spawned().await;
        proxy::conversion::executor::stop();
        __executor.await;
    }
}
impl ValueTyped for test::p3::host::ErrorCode {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let cases = vec![
            ("timeout", None), ("other", Some(< ::core::option::Option < String > as
            ValueTyped > ::value_type()))
        ];
        Type::variant(cases).unwrap()
    }
}
impl ToValue for test::p3::host::ErrorCode {
    fn to_value(&self) -> Value {
        let ty = test::p3::host::ErrorCode::value_type();
        match self {
            Self::Timeout => Value::make_variant(&ty, "timeout", None),
            Self::Other(e) => Value::make_variant(&ty, "other", Some(e.to_value())),
        }
            .unwrap()
    }
}
impl ValueTyped for test::p3::host::Body {
    fn value_type() -> Type {
        Type::handle("body")
    }
}
impl<'a> ValueTyped for &'a test::p3::host::Body {
    fn value_type() -> Type {
        Type::handle("body")
    }
}
impl ToValue for test::p3::host::Body {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a test::p3::host::Body {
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
impl Generate for test::p3::host::ErrorCode {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let cases = ["timeout", "other"];
        let idx = g.u.choose_index(2usize)?;
        let payload = match idx {
            0usize => None,
            1usize => Some(<::core::option::Option<String> as Generate>::generate(g)?),
            _ => unreachable!(),
        };
        Ok(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
    }
}
impl Generate for test::p3::host::Body {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        Ok(
            __handle_value(
                false,
                &proxy::util::gamma::fresh(
                    &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
                ),
            ),
        )
    }
}
impl<'a> Generate for &'a test::p3::host::Body {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        Ok(
            __handle_value(
                true,
                &proxy::util::gamma::fresh(
                    &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
                ),
            ),
        )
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
thread_local! {
    static FUZZ_CHUNKS : std::cell::RefCell < std::collections::HashMap < String, Vec <
    Vec < Value >> >> = std::cell::RefCell::new(std::collections::HashMap::new());
}
impl<T: Generate + 'static> Generate for wit_bindgen::StreamReader<T> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let label = proxy::util::gamma::fresh(&__end_ty("stream", Sender::Host));
        let len = g.u.int_in_range(0..=4usize)?;
        let chunks = (0..len)
            .map(|_| {
                let len = g.u.int_in_range(0..=8usize)?;
                (0..len).map(|_| T::generate(g)).collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        FUZZ_CHUNKS.with_borrow_mut(|all| all.insert(label.clone(), chunks));
        Ok(__handle_value(false, &label))
    }
}
thread_local! {
    static FUZZ_VALUES : std::cell::RefCell < std::collections::HashMap < String, Value
    >> = std::cell::RefCell::new(std::collections::HashMap::new());
}
impl<T: Generate + 'static> Generate for wit_bindgen::FutureReader<T> {
    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
        let value = T::generate(g)?;
        let label = proxy::util::gamma::fresh(&__end_ty("future", Sender::Host));
        FUZZ_VALUES.with_borrow_mut(|all| all.insert(label.clone(), value));
        Ok(__handle_value(false, &label))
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
impl Replay for test::p3::host::ErrorCode {
    fn replay(value: &Value) -> Self {
        match value.unwrap_variant() {
            (ref case, None) if case == "timeout" => test::p3::host::ErrorCode::Timeout,
            (ref case, Some(val)) if case == "other" => {
                test::p3::host::ErrorCode::Other(Replay::replay(&val))
            }
            _ => unreachable!(),
        }
    }
    fn consume(self) {
        match self {
            test::p3::host::ErrorCode::Timeout => {}
            test::p3::host::ErrorCode::Other(x) => Replay::consume(x),
        }
    }
}
impl Replay for test::p3::host::Body {
    fn replay(value: &Value) -> Self {
        let label = __label(value, false);
        {
            let __r = proxy::conversion::conversion::get_mock_test_p3_host_body();
            proxy::util::gamma::bind(
                &label,
                &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
                proxy::conversion::conversion::get_id_test_p3_host_body(&__r),
                false,
            );
            __r
        }
    }
}
impl<'a> Replay for &'a test::p3::host::Body {
    #[allow(unreachable_code, unused_variables)]
    fn replay(value: &Value) -> Self {
        let label = __label(value, true);
        {
            let __r = proxy::conversion::conversion::get_mock_test_p3_host_body();
            proxy::util::gamma::bind(
                &label,
                &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
                proxy::conversion::conversion::get_id_test_p3_host_body(&__r),
                true,
            );
            SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().alloc(__r))
        }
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
/// Bind of a stream or future `kind` the host makes, as the trace form `value` labels
/// it, whose writer `writer` it keeps: its label, and τ.
#[allow(dead_code)]
fn host_end(
    kind: &str,
    value: &Value,
    writer: u32,
) -> (String, proxy::util::gamma::ResourceType) {
    let label = __label(value, false);
    let ty = __end_ty(kind, Sender::Host);
    proxy::util::gamma::bind(&label, &ty, writer, false);
    (label, ty)
}
/// The label of a stream or future `kind` the guest sends, of `handle`, which `Relate`
/// bound as the value that has it was related: its label, and τ.
#[allow(dead_code)]
fn guest_end(kind: &str, handle: u32) -> (String, proxy::util::gamma::ResourceType) {
    let label = end_label(
        handle,
        || __fail(format!("a {kind} the guest sent has no label")),
    );
    (label, __end_ty(kind, Sender::Guest))
}
#[allow(dead_code)]
fn trace_label(label: &str) -> Label {
    Label {
        table: TRACE_TABLE,
        name: format!("#{label}"),
    }
}
/// A host line, in step `at`, in which its job made it, e.g. issued the write the guest
/// read; or, by default, in the current one.
#[allow(dead_code)]
fn host_line_at(at: u32, event: Event) -> Line {
    Line {
        by: Party::Host,
        at: Some(at),
        event,
    }
}
#[allow(dead_code)]
fn host_line(event: Event) -> Line {
    host_line_at(trace_at(), event)
}
#[allow(dead_code)]
fn guest_line(event: Event) -> Line {
    Line {
        by: Party::Guest,
        at: None,
        event,
    }
}
impl<T> Replay for wit_bindgen::StreamReader<T>
where
    T: Replay + Relate + ValueTyped + wit_stream::StreamPayload,
{
    fn replay(value: &Value) -> Self {
        let (mut writer, reader) = wit_stream::new::<T>();
        let (label, ty) = host_end("stream", value, writer.handle());
        let chunks = FUZZ_CHUNKS
            .with_borrow_mut(|chunks| chunks.remove(&label))
            .unwrap_or_default();
        let line_label = trace_label(&label);
        spawn(
            __end_job(
                label,
                ty,
                async move {
                    let label = line_label;
                    let mut chunks = chunks
                        .into_iter()
                        .filter(|chunk| !chunk.is_empty());
                    while let Some(chunk) = chunks.next() {
                        let waves: Vec<String> = chunk
                            .iter()
                            .map(|item| wasm_wave::to_string(item).unwrap())
                            .collect();
                        let (mut items, mut offset): (Vec<T>, usize) = (
                            chunk.iter().map(Replay::replay).collect(),
                            0,
                        );
                        while !items.is_empty() {
                            let (ready, _) = writer.write(Vec::new()).await;
                            if let wit_bindgen::StreamResult::Dropped = ready {
                                proxy::recorder::record::record(
                                    &guest_line(Event::Drop(label)),
                                );
                                return;
                            }
                            let (at, count) = (trace_at(), items.len());
                            let (result, rest) = writer.write(items).await;
                            let rest = rest.into_vec();
                            let written = count - rest.len();
                            if written > 0 {
                                let items = format!(
                                    "[{}]", waves[offset..offset + written].join(", ")
                                );
                                let chunk = Chunk {
                                    stream: label.clone(),
                                    items,
                                };
                                proxy::recorder::record::record(
                                    &host_line_at(at, Event::Write(chunk)),
                                );
                                offset += written;
                            }
                            if let wit_bindgen::StreamResult::Dropped = result {
                                proxy::recorder::record::record(
                                    &guest_line(Event::Drop(label)),
                                );
                                return;
                            }
                            items = rest;
                        }
                    }
                    drop(writer);
                    proxy::recorder::record::record(&host_line(Event::Drop(label)));
                },
            ),
        );
        reader
    }
    fn consume(mut self) {
        let (label, ty) = guest_end("stream", self.handle());
        let data = fuzz_data(&label);
        let mut u = Unstructured::new(&data);
        let reads: Option<u32> = match u.int_in_range(0..=9u8).unwrap_or(0) {
            8 => Some(u.int_in_range(1..=4).unwrap_or(1)),
            9 => Some(0),
            _ => None,
        };
        let capacity = u.int_in_range(1..=4096usize).unwrap_or(4096);
        let line_label = trace_label(&label);
        spawn(
            __end_job(
                label,
                ty,
                async move {
                    let label = line_label;
                    let mut count = 0;
                    while reads != Some(count) {
                        let (ready, _) = self.read(Vec::new()).await;
                        if let wit_bindgen::StreamResult::Dropped = ready {
                            proxy::recorder::record::record(
                                &guest_line(Event::Drop(label)),
                            );
                            return;
                        }
                        let at = trace_at();
                        let (result, items) = self
                            .read(Vec::with_capacity(capacity))
                            .await;
                        if !items.is_empty() {
                            let wave = wasm_wave::to_string(
                                    &items.relate(Sender::Guest, None),
                                )
                                .unwrap();
                            let chunk = Chunk {
                                stream: label.clone(),
                                items: wave,
                            };
                            proxy::recorder::record::record(
                                &host_line_at(at, Event::Read(chunk)),
                            );
                        }
                        if let wit_bindgen::StreamResult::Dropped = result {
                            proxy::recorder::record::record(
                                &guest_line(Event::Drop(label)),
                            );
                            return;
                        }
                        count += 1;
                    }
                    drop(self);
                    proxy::recorder::record::record(&host_line(Event::Drop(label)));
                },
            ),
        );
    }
}
impl<T> Replay for wit_bindgen::FutureReader<T>
where
    T: Replay + Relate + ValueTyped + wit_future::FuturePayload,
{
    fn replay(value: &Value) -> Self {
        let (writer, reader) = wit_future::new::<
            T,
        >(|| unreachable!("the value is always written"));
        let (label, ty) = host_end("future", value, 0);
        let generated = FUZZ_VALUES
            .with_borrow_mut(|values| values.remove(&label))
            .unwrap_or_else(|| __fail(format!("no value for #{label}")));
        let line_label = trace_label(&label);
        spawn(
            __end_job(
                label,
                ty,
                async move {
                    let label = line_label;
                    let wave = wasm_wave::to_string(&generated).unwrap();
                    let line = FutureValue {
                        future: label.clone(),
                        value: wave,
                    };
                    proxy::recorder::record::record(&host_line(Event::Value(line)));
                    drop(writer.write(T::replay(&generated)).await);
                },
            ),
        );
        reader
    }
    fn consume(self) {
        let (label, ty) = guest_end("future", self.handle());
        let read = Unstructured::new(&fuzz_data(&label))
            .int_in_range(0..=9u8)
            .unwrap_or(0) != 9;
        let line_label = trace_label(&label);
        spawn(
            __end_job(
                label,
                ty,
                async move {
                    let label = line_label;
                    if read {
                        let value = self.await;
                        let wave = wasm_wave::to_string(
                                &value.relate(Sender::Guest, None),
                            )
                            .unwrap();
                        let line = guest_line(
                            Event::Value(FutureValue {
                                future: label,
                                value: wave,
                            }),
                        );
                        proxy::recorder::record::record(&line);
                    } else {
                        drop(self);
                        proxy::recorder::record::record(&host_line(Event::Drop(label)));
                    }
                },
            ),
        );
    }
}
impl Relate for test::p3::host::ErrorCode {
    const HAS: bool = false || <::core::option::Option<String> as Relate>::HAS;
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
            Self::Timeout => {
                __case(&ev, "timeout", false);
                Value::make_variant(&ty, "timeout", None)
            }
            Self::Other(x) => {
                let p = __case(&ev, "other", true);
                Value::make_variant(&ty, "other", Some(x.relate(s, p)))
            }
        }
            .unwrap()
    }
}
impl Relate for test::p3::host::Body {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
            proxy::conversion::conversion::get_id_test_p3_host_body(self),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for &'a test::p3::host::Body {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:p3/host@0.1.0.body"),
            proxy::conversion::conversion::get_id_test_p3_host_body(self),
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
thread_local! {
    static END_LABELS : std::cell::RefCell < std::collections::HashMap < u32, String >> =
    std::cell::RefCell::new(std::collections::HashMap::new());
}
/// The label of the stream or future of `handle`, which crosses now: the one
/// left for it, or, if none was, the one `bind` binds, which is left for the
/// other place that needs it (see `END_LABELS`).
#[allow(dead_code)]
fn end_label(handle: u32, bind: impl FnOnce() -> String) -> String {
    if let Some(label) = END_LABELS.with_borrow_mut(|labels| labels.remove(&handle)) {
        return label;
    }
    let label = bind();
    END_LABELS.with_borrow_mut(|labels| labels.insert(handle, label.clone()));
    label
}
/// τ of a stream or future, `kind`, that `owner` made: its writer's side.
#[allow(dead_code)]
fn __end_ty(kind: &str, owner: Sender) -> proxy::util::gamma::ResourceType {
    let owner = match owner {
        Sender::Host => proxy::util::gamma::Owner::Host,
        Sender::Guest => proxy::util::gamma::Owner::Guest,
    };
    __ty(owner, kind)
}
/// Bind of the stream or future `kind` of `handle`, which `s` sends: with the
/// trace's label in `e` (Check), or a fresh one (Synth).
#[allow(dead_code)]
fn __relate_end(kind: &str, handle: u32, s: Sender, e: Option<&Value>) -> Value {
    let expected = e.map(|e| __label(e, false));
    let label = end_label(
        handle,
        || {
            let ty = __end_ty(kind, s);
            let label = expected
                .clone()
                .unwrap_or_else(|| proxy::util::gamma::fresh(&ty));
            proxy::util::gamma::bind(&label, &ty, handle, false);
            label
        },
    );
    if let Some(expected) = expected {
        if expected != label {
            __fail(format!("the trace has #{expected}, the guest sent #{label}"));
        }
    }
    __handle_value(false, &label)
}
/// A job's end of the stream or future `label`, of type `ty`: runs `job`, then
/// consumes the label, as both ends are gone.
#[allow(dead_code)]
async fn __end_job(
    label: String,
    ty: proxy::util::gamma::ResourceType,
    job: impl std::future::Future<Output = ()>,
) {
    job.await;
    proxy::util::gamma::consume(&label, &ty);
}
impl<T: 'static> Relate for wit_bindgen::StreamReader<T> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_end("stream", self.handle(), s, e)
    }
}
impl<T: 'static> Relate for wit_bindgen::FutureReader<T> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_end("future", self.handle(), s, e)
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
const TRACE_TABLE: Table = Table::Exports;
#[allow(dead_code)]
fn trace_at() -> u32 {
    proxy::conversion::executor::current_step()
}
#[allow(dead_code)]
async fn trace_reach(at: Option<u32>) {
    if let Some(at) = at {
        proxy::conversion::executor::wait_until_step(at).await;
    }
}
/// A line of the guest, which record and fuzz modes record, and replay checks.
#[allow(dead_code)]
fn trace_guest(line: &Line) {
    proxy::recorder::record::record(line);
}
/// Calls an async export, and reports that the guest started it, if it blocks.
#[allow(dead_code)]
async fn call_export<T>(id: TaskId, call: impl std::future::Future<Output = T>) -> T {
    let mut call = std::pin::pin!(call);
    let mut started = false;
    std::future::poll_fn(|cx| {
            let poll = call.as_mut().poll(cx);
            if poll.is_pending() && !started {
                started = true;
                trace_guest(
                    &Line {
                        by: Party::Guest,
                        at: None,
                        event: Event::Started(id),
                    },
                );
            }
            poll
        })
        .await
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
thread_local! {
    static SPAWNED : std::cell::RefCell < Vec < wit_bindgen::JoinHandle < () >> > = const
    { std::cell::RefCell::new(Vec::new()) };
}
#[allow(dead_code)]
fn spawn(job: impl std::future::Future<Output = ()> + 'static) {
    let handle = wit_bindgen::spawn_local(job);
    SPAWNED.with_borrow_mut(|spawned| spawned.push(handle));
}
#[allow(dead_code)]
async fn join_spawned() {
    loop {
        let spawned = SPAWNED.with_borrow_mut(std::mem::take);
        if spawned.is_empty() {
            break;
        }
        for handle in spawned {
            handle.await;
        }
    }
}
