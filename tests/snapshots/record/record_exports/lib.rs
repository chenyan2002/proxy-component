mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
impl exports::test::guest::api::Guest for Stub {
    type Session = wrapped_test::guest::api::Session;
    fn run(
        p: exports::test::guest::api::Point,
        c: &exports::test::guest::api::Counter,
    ) -> Vec<u8> {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let p = p.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&p, Sender::Host)).unwrap());
        let c = c.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&c, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api@0.1.0.run",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (wrapped_test::guest::api::run(&p, &c), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    fn classify(
        s: exports::test::guest::api::Shape,
    ) -> ::core::option::Option<exports::test::guest::api::Point> {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let s = s.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&s, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api@0.1.0.classify",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (wrapped_test::guest::api::classify(&s), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    fn begin(
        c: exports::test::guest::api::Counter,
    ) -> exports::test::guest::api::Session {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let c = c.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&c, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api@0.1.0.begin",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (wrapped_test::guest::api::begin(c), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    fn end(s: exports::test::guest::api::Session) -> String {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let s = s.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&s, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api@0.1.0.end",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (wrapped_test::guest::api::end(s), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    fn peek(s: exports::test::guest::api::SessionBorrow<'_>) -> String {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let s = s.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&s, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api@0.1.0.peek",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (wrapped_test::guest::api::peek(&s), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
}
impl exports::test::guest::api::GuestSession for wrapped_test::guest::api::Session {
    fn new(name: String) -> Self {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let name = name.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&name, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "new test:guest/api/session@0.1.0",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (Self::new(&name), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res
    }
    fn name(&self) -> String {
        let __id = trace_task_id(Table::Exports);
        let params: Vec<String> = vec![
            wasm_wave::to_string(& Relate::synth(& self, Sender::Host)).unwrap()
        ];
        SENDER.set(Party::Host);
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/api/session@0.1.0.name",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (self.name(), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
        if let Some(res) = *unsafe { Box::from_raw(handle) } {
            let name = format!(
                "#{}", Relate::synth(& res, Sender::Host).unwrap_handle()
            );
            proxy::recorder::record::record(
                &trace_drop(Party::Host, Table::Exports, name),
            );
            drop(res);
        }
        None
    }
}
impl exports::test::guest::tally::Guest for Stub {
    type Counter = wrapped_test::guest::tally::Counter;
}
impl exports::test::guest::tally::GuestCounter for wrapped_test::guest::tally::Counter {
    fn new(start: u32) -> Self {
        let __id = trace_task_id(Table::Exports);
        let mut params: Vec<String> = Vec::new();
        SENDER.set(Party::Host);
        let start = start.to_proxy();
        params.push(wasm_wave::to_string(&Relate::synth(&start, Sender::Host)).unwrap());
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "new test:guest/tally/counter@0.1.0",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (Self::new(start), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res
    }
    fn get(&self) -> u32 {
        let __id = trace_task_id(Table::Exports);
        let params: Vec<String> = vec![
            wasm_wave::to_string(& Relate::synth(& self, Sender::Host)).unwrap()
        ];
        SENDER.set(Party::Host);
        let __at: Option<u32> = Some(proxy::conversion::executor::step());
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_call(
                    Party::Host,
                    __id,
                    "test:guest/tally/counter@0.1.0.get",
                    false,
                    params,
                )
            },
        );
        let (res, __at) = (self.get(), None);
        let wave_res = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest))
            .unwrap();
        proxy::recorder::record::record(
            &Line {
                at: __at,
                ..trace_return(Party::Guest, __id, Some(wave_res))
            },
        );
        SENDER.set(Party::Guest);
        res.to_proxy()
    }
    unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
        if let Some(res) = *unsafe { Box::from_raw(handle) } {
            let name = format!(
                "#{}", Relate::synth(& res, Sender::Host).unwrap_handle()
            );
            proxy::recorder::record::record(
                &trace_drop(Party::Host, Table::Exports, name),
            );
            drop(res);
        }
        None
    }
}
impl ValueTyped for exports::test::guest::api::Session {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl<'a> ValueTyped for exports::test::guest::api::SessionBorrow<'a> {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl ToValue for exports::test::guest::api::Session {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for exports::test::guest::api::SessionBorrow<'a> {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for exports::test::guest::tally::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for exports::test::guest::tally::CounterBorrow<'a> {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for exports::test::guest::tally::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for exports::test::guest::tally::CounterBorrow<'a> {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for test::host::types::Point {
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
impl ToValue for test::host::types::Point {
    fn to_value(&self) -> Value {
        let ty = test::host::types::Point::value_type();
        let fields = vec![
            ("x", self.x.to_value()), ("y", self.y.to_value()), ("label", self.label
            .to_value())
        ];
        Value::make_record(&ty, fields).unwrap()
    }
}
impl ValueTyped for test::host::types::Shape {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let cases = vec![
            ("circle", Some(< u32 as ValueTyped > ::value_type())), ("rect", Some(<
            test::host::types::Point as ValueTyped > ::value_type())), ("HTTP-error",
            Some(< String as ValueTyped > ::value_type())), ("empty", None)
        ];
        Type::variant(cases).unwrap()
    }
}
impl ToValue for test::host::types::Shape {
    fn to_value(&self) -> Value {
        let ty = test::host::types::Shape::value_type();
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
impl ValueTyped for test::host::types::Color {
    #[allow(unused_imports)]
    fn value_type() -> Type {
        let cases = vec![("red", None), ("green", None), ("DNS-blue", None)];
        Type::variant(cases).unwrap()
    }
}
impl ToValue for test::host::types::Color {
    fn to_value(&self) -> Value {
        let ty = test::host::types::Color::value_type();
        match self {
            Self::Red => Value::make_variant(&ty, "red", None),
            Self::Green => Value::make_variant(&ty, "green", None),
            Self::DnsBlue => Value::make_variant(&ty, "DNS-blue", None),
        }
            .unwrap()
    }
}
impl ValueTyped for test::host::types::Perms {
    fn value_type() -> Type {
        Type::flags(vec!["read", "write", "exec"]).unwrap()
    }
}
impl ToValue for test::host::types::Perms {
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
impl ValueTyped for test::host::types::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a test::host::types::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for test::host::types::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a test::host::types::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for wrapped_test::guest::api::Session {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl<'a> ValueTyped for &'a wrapped_test::guest::api::Session {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl ToValue for wrapped_test::guest::api::Session {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a wrapped_test::guest::api::Session {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for wrapped_test::guest::tally::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a wrapped_test::guest::tally::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for wrapped_test::guest::tally::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a wrapped_test::guest::tally::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for wrapped_test::host::types::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a wrapped_test::host::types::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for wrapped_test::host::types::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a wrapped_test::host::types::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
#[allow(unused_imports)]
use wasm_wave::{
    wasm::WasmValue, value::{Value, Type, convert::{ToRust, ToValue, ValueTyped}},
};
impl ToProxy for exports::test::guest::api::Session {
    type Output = wrapped_test::guest::api::Session;
    fn to_proxy(self) -> Self::Output {
        self.into_inner()
    }
}
impl<'a> ToProxy for exports::test::guest::api::SessionBorrow<'a> {
    type Output = &'a wrapped_test::guest::api::Session;
    fn to_proxy(self) -> Self::Output {
        type T = wrapped_test::guest::api::Session;
        self.get::<T>()
    }
}
impl ToProxy for exports::test::guest::tally::Counter {
    type Output = wrapped_test::guest::tally::Counter;
    fn to_proxy(self) -> Self::Output {
        self.into_inner()
    }
}
impl<'a> ToProxy for exports::test::guest::tally::CounterBorrow<'a> {
    type Output = &'a wrapped_test::guest::tally::Counter;
    fn to_proxy(self) -> Self::Output {
        type T = wrapped_test::guest::tally::Counter;
        self.get::<T>()
    }
}
impl ToProxy for test::host::types::Point {
    type Output = test::host::types::Point;
    fn to_proxy(self) -> Self::Output {
        self
    }
    const IS_ID: bool = true;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Ok(x)
    }
}
impl ToProxy for test::host::types::Shape {
    type Output = test::host::types::Shape;
    fn to_proxy(self) -> Self::Output {
        self
    }
    const IS_ID: bool = true;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Ok(x)
    }
}
impl ToProxy for test::host::types::Color {
    type Output = test::host::types::Color;
    fn to_proxy(self) -> Self::Output {
        self
    }
    const IS_ID: bool = true;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Ok(x)
    }
}
impl ToProxy for test::host::types::Perms {
    type Output = test::host::types::Perms;
    fn to_proxy(self) -> Self::Output {
        self
    }
    const IS_ID: bool = true;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Ok(x)
    }
}
impl ToProxy for test::host::types::Counter {
    type Output = wrapped_test::host::types::Counter;
    fn to_proxy(self) -> Self::Output {
        proxy::conversion::conversion::get_wrapped_test_host_types_counter(self)
    }
}
impl<'a> ToProxy for &'a test::host::types::Counter {
    type Output = &'a wrapped_test::host::types::Counter;
    fn to_proxy(self) -> Self::Output {
        unreachable!()
    }
}
impl ToProxy for wrapped_test::guest::api::Session {
    type Output = exports::test::guest::api::Session;
    fn to_proxy(self) -> Self::Output {
        Self::Output::new(self)
    }
}
impl<'a> ToProxy for &'a wrapped_test::guest::api::Session {
    type Output = exports::test::guest::api::SessionBorrow<'a>;
    fn to_proxy(self) -> Self::Output {
        unsafe { Self::Output::lift(self as *const _ as *const u8) }
    }
}
impl ToProxy for wrapped_test::guest::tally::Counter {
    type Output = exports::test::guest::tally::Counter;
    fn to_proxy(self) -> Self::Output {
        Self::Output::new(self)
    }
}
impl<'a> ToProxy for &'a wrapped_test::guest::tally::Counter {
    type Output = exports::test::guest::tally::CounterBorrow<'a>;
    fn to_proxy(self) -> Self::Output {
        unsafe { Self::Output::lift(self as *const _ as *const u8) }
    }
}
impl ToProxy for wrapped_test::host::types::Counter {
    type Output = test::host::types::Counter;
    fn to_proxy(self) -> Self::Output {
        proxy::conversion::conversion::get_host_test_host_types_counter(self)
    }
}
impl<'a> ToProxy for &'a wrapped_test::host::types::Counter {
    type Output = &'a test::host::types::Counter;
    fn to_proxy(self) -> Self::Output {
        unreachable!()
    }
}
trait ToProxy: Sized {
    type Output;
    fn to_proxy(self) -> Self::Output;
    const IS_ID: bool = false;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Err(x)
    }
}
trait TypeCtor {
    type Apply<X>;
}
#[allow(dead_code)]
struct Id;
impl TypeCtor for Id {
    type Apply<X> = X;
}
#[allow(dead_code)]
struct InVec<F>(core::marker::PhantomData<F>);
impl<F: TypeCtor> TypeCtor for InVec<F> {
    type Apply<X> = F::Apply<Vec<X>>;
}
#[allow(dead_code)]
struct InOption<F>(core::marker::PhantomData<F>);
impl<F: TypeCtor> TypeCtor for InOption<F> {
    type Apply<X> = F::Apply<Option<X>>;
}
#[allow(dead_code)]
struct InResultOk<F, E>(core::marker::PhantomData<(F, E)>);
impl<F: TypeCtor, E> TypeCtor for InResultOk<F, E> {
    type Apply<X> = F::Apply<Result<X, E>>;
}
#[allow(dead_code)]
struct InResultErr<F, T>(core::marker::PhantomData<(F, T)>);
impl<F: TypeCtor, T> TypeCtor for InResultErr<F, T> {
    type Apply<X> = F::Apply<Result<T, X>>;
}
impl crate::ToProxy for String {
    type Output = String;
    fn to_proxy(self) -> Self::Output {
        self
    }
    const IS_ID: bool = true;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Ok(x)
    }
}
impl<T: crate::ToProxy> crate::ToProxy for Vec<T> {
    type Output = Vec<T::Output>;
    fn to_proxy(self) -> Self::Output {
        match T::cast::<InVec<Id>>(self) {
            Ok(v) => v,
            Err(v) => v.into_iter().map(|x| x.to_proxy()).collect(),
        }
    }
    const IS_ID: bool = T::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        T::cast::<InVec<F>>(x)
    }
}
impl<T, E> ToProxy for Result<T, E>
where
    T: ToProxy,
    E: ToProxy,
{
    type Output = Result<T::Output, E::Output>;
    fn to_proxy(self) -> Self::Output {
        match self {
            Ok(ok) => Ok(ok.to_proxy()),
            Err(err) => Err(err.to_proxy()),
        }
    }
    const IS_ID: bool = T::IS_ID && E::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T::cast::<InResultOk<F, E>>(x) else { unreachable!() };
        let Ok(x) = E::cast::<InResultErr<F, T::Output>>(x) else { unreachable!() };
        Ok(x)
    }
}
impl<Inner> ToProxy for Option<Inner>
where
    Inner: ToProxy,
{
    type Output = Option<Inner::Output>;
    fn to_proxy(self) -> Self::Output {
        self.map(|x| x.to_proxy())
    }
    const IS_ID: bool = Inner::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        Inner::cast::<InOption<F>>(x)
    }
}
macro_rules! impl_to_import_export_for_primitive {
    ($($t:ty),*) => {
        $(impl ToProxy for $t { type Output = $t; fn to_proxy(self) -> Self::Output {
        self } const IS_ID : bool = true; fn cast < F : TypeCtor > (x : F::Apply < Self
        >) -> Result < F::Apply < Self::Output >, F::Apply < Self >> { Ok(x) } })*
    };
}
impl_to_import_export_for_primitive!(
    u8, u16, u32, u64, i8, i16, i32, i64, usize, isize, f32, f64, (), bool, char
);
#[allow(dead_code, non_camel_case_types)]
struct InTuple1_0<F>(core::marker::PhantomData<(F,)>);
impl<F: TypeCtor> TypeCtor for InTuple1_0<F> {
    type Apply<X> = F::Apply<(X,)>;
}
impl<T0: ToProxy> ToProxy for (T0,) {
    type Output = (T0::Output,);
    fn to_proxy(self) -> Self::Output {
        (self.0.to_proxy(),)
    }
    const IS_ID: bool = T0::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple1_0<F>>(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple2_0<F, A1>(core::marker::PhantomData<(F, A1)>);
impl<F: TypeCtor, A1> TypeCtor for InTuple2_0<F, A1> {
    type Apply<X> = F::Apply<(X, A1)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple2_1<F, A0>(core::marker::PhantomData<(F, A0)>);
impl<F: TypeCtor, A0> TypeCtor for InTuple2_1<F, A0> {
    type Apply<X> = F::Apply<(A0, X)>;
}
impl<T0: ToProxy, T1: ToProxy> ToProxy for (T0, T1) {
    type Output = (T0::Output, T1::Output);
    fn to_proxy(self) -> Self::Output {
        (self.0.to_proxy(), self.1.to_proxy())
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple2_0<F, T1>>(x) else { unreachable!() };
        let Ok(x) = T1::cast::<InTuple2_1<F, T0::Output>>(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple3_0<F, A1, A2>(core::marker::PhantomData<(F, A1, A2)>);
impl<F: TypeCtor, A1, A2> TypeCtor for InTuple3_0<F, A1, A2> {
    type Apply<X> = F::Apply<(X, A1, A2)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple3_1<F, A0, A2>(core::marker::PhantomData<(F, A0, A2)>);
impl<F: TypeCtor, A0, A2> TypeCtor for InTuple3_1<F, A0, A2> {
    type Apply<X> = F::Apply<(A0, X, A2)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple3_2<F, A0, A1>(core::marker::PhantomData<(F, A0, A1)>);
impl<F: TypeCtor, A0, A1> TypeCtor for InTuple3_2<F, A0, A1> {
    type Apply<X> = F::Apply<(A0, A1, X)>;
}
impl<T0: ToProxy, T1: ToProxy, T2: ToProxy> ToProxy for (T0, T1, T2) {
    type Output = (T0::Output, T1::Output, T2::Output);
    fn to_proxy(self) -> Self::Output {
        (self.0.to_proxy(), self.1.to_proxy(), self.2.to_proxy())
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple3_0<F, T1, T2>>(x) else { unreachable!() };
        let Ok(x) = T1::cast::<InTuple3_1<F, T0::Output, T2>>(x) else { unreachable!() };
        let Ok(x) = T2::cast::<InTuple3_2<F, T0::Output, T1::Output>>(x) else {
            unreachable!()
        };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple4_0<F, A1, A2, A3>(core::marker::PhantomData<(F, A1, A2, A3)>);
impl<F: TypeCtor, A1, A2, A3> TypeCtor for InTuple4_0<F, A1, A2, A3> {
    type Apply<X> = F::Apply<(X, A1, A2, A3)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple4_1<F, A0, A2, A3>(core::marker::PhantomData<(F, A0, A2, A3)>);
impl<F: TypeCtor, A0, A2, A3> TypeCtor for InTuple4_1<F, A0, A2, A3> {
    type Apply<X> = F::Apply<(A0, X, A2, A3)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple4_2<F, A0, A1, A3>(core::marker::PhantomData<(F, A0, A1, A3)>);
impl<F: TypeCtor, A0, A1, A3> TypeCtor for InTuple4_2<F, A0, A1, A3> {
    type Apply<X> = F::Apply<(A0, A1, X, A3)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple4_3<F, A0, A1, A2>(core::marker::PhantomData<(F, A0, A1, A2)>);
impl<F: TypeCtor, A0, A1, A2> TypeCtor for InTuple4_3<F, A0, A1, A2> {
    type Apply<X> = F::Apply<(A0, A1, A2, X)>;
}
impl<T0: ToProxy, T1: ToProxy, T2: ToProxy, T3: ToProxy> ToProxy for (T0, T1, T2, T3) {
    type Output = (T0::Output, T1::Output, T2::Output, T3::Output);
    fn to_proxy(self) -> Self::Output {
        (self.0.to_proxy(), self.1.to_proxy(), self.2.to_proxy(), self.3.to_proxy())
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple4_0<F, T1, T2, T3>>(x) else { unreachable!() };
        let Ok(x) = T1::cast::<InTuple4_1<F, T0::Output, T2, T3>>(x) else {
            unreachable!()
        };
        let Ok(x) = T2::cast::<InTuple4_2<F, T0::Output, T1::Output, T3>>(x) else {
            unreachable!()
        };
        let Ok(x) = T3::cast::<InTuple4_3<F, T0::Output, T1::Output, T2::Output>>(x)
        else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple5_0<F, A1, A2, A3, A4>(core::marker::PhantomData<(F, A1, A2, A3, A4)>);
impl<F: TypeCtor, A1, A2, A3, A4> TypeCtor for InTuple5_0<F, A1, A2, A3, A4> {
    type Apply<X> = F::Apply<(X, A1, A2, A3, A4)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple5_1<F, A0, A2, A3, A4>(core::marker::PhantomData<(F, A0, A2, A3, A4)>);
impl<F: TypeCtor, A0, A2, A3, A4> TypeCtor for InTuple5_1<F, A0, A2, A3, A4> {
    type Apply<X> = F::Apply<(A0, X, A2, A3, A4)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple5_2<F, A0, A1, A3, A4>(core::marker::PhantomData<(F, A0, A1, A3, A4)>);
impl<F: TypeCtor, A0, A1, A3, A4> TypeCtor for InTuple5_2<F, A0, A1, A3, A4> {
    type Apply<X> = F::Apply<(A0, A1, X, A3, A4)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple5_3<F, A0, A1, A2, A4>(core::marker::PhantomData<(F, A0, A1, A2, A4)>);
impl<F: TypeCtor, A0, A1, A2, A4> TypeCtor for InTuple5_3<F, A0, A1, A2, A4> {
    type Apply<X> = F::Apply<(A0, A1, A2, X, A4)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple5_4<F, A0, A1, A2, A3>(core::marker::PhantomData<(F, A0, A1, A2, A3)>);
impl<F: TypeCtor, A0, A1, A2, A3> TypeCtor for InTuple5_4<F, A0, A1, A2, A3> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, X)>;
}
impl<T0: ToProxy, T1: ToProxy, T2: ToProxy, T3: ToProxy, T4: ToProxy> ToProxy
for (T0, T1, T2, T3, T4) {
    type Output = (T0::Output, T1::Output, T2::Output, T3::Output, T4::Output);
    fn to_proxy(self) -> Self::Output {
        (
            self.0.to_proxy(),
            self.1.to_proxy(),
            self.2.to_proxy(),
            self.3.to_proxy(),
            self.4.to_proxy(),
        )
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID && T4::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple5_0<F, T1, T2, T3, T4>>(x) else { unreachable!() };
        let Ok(x) = T1::cast::<InTuple5_1<F, T0::Output, T2, T3, T4>>(x) else {
            unreachable!()
        };
        let Ok(x) = T2::cast::<InTuple5_2<F, T0::Output, T1::Output, T3, T4>>(x) else {
            unreachable!()
        };
        let Ok(x) = T3::cast::<InTuple5_3<F, T0::Output, T1::Output, T2::Output, T4>>(x)
        else { unreachable!() };
        let Ok(x) = T4::cast::<
            InTuple5_4<F, T0::Output, T1::Output, T2::Output, T3::Output>,
        >(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_0<F, A1, A2, A3, A4, A5>(
    core::marker::PhantomData<(F, A1, A2, A3, A4, A5)>,
);
impl<F: TypeCtor, A1, A2, A3, A4, A5> TypeCtor for InTuple6_0<F, A1, A2, A3, A4, A5> {
    type Apply<X> = F::Apply<(X, A1, A2, A3, A4, A5)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_1<F, A0, A2, A3, A4, A5>(
    core::marker::PhantomData<(F, A0, A2, A3, A4, A5)>,
);
impl<F: TypeCtor, A0, A2, A3, A4, A5> TypeCtor for InTuple6_1<F, A0, A2, A3, A4, A5> {
    type Apply<X> = F::Apply<(A0, X, A2, A3, A4, A5)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_2<F, A0, A1, A3, A4, A5>(
    core::marker::PhantomData<(F, A0, A1, A3, A4, A5)>,
);
impl<F: TypeCtor, A0, A1, A3, A4, A5> TypeCtor for InTuple6_2<F, A0, A1, A3, A4, A5> {
    type Apply<X> = F::Apply<(A0, A1, X, A3, A4, A5)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_3<F, A0, A1, A2, A4, A5>(
    core::marker::PhantomData<(F, A0, A1, A2, A4, A5)>,
);
impl<F: TypeCtor, A0, A1, A2, A4, A5> TypeCtor for InTuple6_3<F, A0, A1, A2, A4, A5> {
    type Apply<X> = F::Apply<(A0, A1, A2, X, A4, A5)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_4<F, A0, A1, A2, A3, A5>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A5)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A5> TypeCtor for InTuple6_4<F, A0, A1, A2, A3, A5> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, X, A5)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple6_5<F, A0, A1, A2, A3, A4>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4> TypeCtor for InTuple6_5<F, A0, A1, A2, A3, A4> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, X)>;
}
impl<
    T0: ToProxy,
    T1: ToProxy,
    T2: ToProxy,
    T3: ToProxy,
    T4: ToProxy,
    T5: ToProxy,
> ToProxy for (T0, T1, T2, T3, T4, T5) {
    type Output = (
        T0::Output,
        T1::Output,
        T2::Output,
        T3::Output,
        T4::Output,
        T5::Output,
    );
    fn to_proxy(self) -> Self::Output {
        (
            self.0.to_proxy(),
            self.1.to_proxy(),
            self.2.to_proxy(),
            self.3.to_proxy(),
            self.4.to_proxy(),
            self.5.to_proxy(),
        )
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID && T4::IS_ID
        && T5::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple6_0<F, T1, T2, T3, T4, T5>>(x) else {
            unreachable!()
        };
        let Ok(x) = T1::cast::<InTuple6_1<F, T0::Output, T2, T3, T4, T5>>(x) else {
            unreachable!()
        };
        let Ok(x) = T2::cast::<InTuple6_2<F, T0::Output, T1::Output, T3, T4, T5>>(x)
        else { unreachable!() };
        let Ok(x) = T3::cast::<
            InTuple6_3<F, T0::Output, T1::Output, T2::Output, T4, T5>,
        >(x) else { unreachable!() };
        let Ok(x) = T4::cast::<
            InTuple6_4<F, T0::Output, T1::Output, T2::Output, T3::Output, T5>,
        >(x) else { unreachable!() };
        let Ok(x) = T5::cast::<
            InTuple6_5<F, T0::Output, T1::Output, T2::Output, T3::Output, T4::Output>,
        >(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_0<F, A1, A2, A3, A4, A5, A6>(
    core::marker::PhantomData<(F, A1, A2, A3, A4, A5, A6)>,
);
impl<F: TypeCtor, A1, A2, A3, A4, A5, A6> TypeCtor
for InTuple7_0<F, A1, A2, A3, A4, A5, A6> {
    type Apply<X> = F::Apply<(X, A1, A2, A3, A4, A5, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_1<F, A0, A2, A3, A4, A5, A6>(
    core::marker::PhantomData<(F, A0, A2, A3, A4, A5, A6)>,
);
impl<F: TypeCtor, A0, A2, A3, A4, A5, A6> TypeCtor
for InTuple7_1<F, A0, A2, A3, A4, A5, A6> {
    type Apply<X> = F::Apply<(A0, X, A2, A3, A4, A5, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_2<F, A0, A1, A3, A4, A5, A6>(
    core::marker::PhantomData<(F, A0, A1, A3, A4, A5, A6)>,
);
impl<F: TypeCtor, A0, A1, A3, A4, A5, A6> TypeCtor
for InTuple7_2<F, A0, A1, A3, A4, A5, A6> {
    type Apply<X> = F::Apply<(A0, A1, X, A3, A4, A5, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_3<F, A0, A1, A2, A4, A5, A6>(
    core::marker::PhantomData<(F, A0, A1, A2, A4, A5, A6)>,
);
impl<F: TypeCtor, A0, A1, A2, A4, A5, A6> TypeCtor
for InTuple7_3<F, A0, A1, A2, A4, A5, A6> {
    type Apply<X> = F::Apply<(A0, A1, A2, X, A4, A5, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_4<F, A0, A1, A2, A3, A5, A6>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A5, A6)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A5, A6> TypeCtor
for InTuple7_4<F, A0, A1, A2, A3, A5, A6> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, X, A5, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_5<F, A0, A1, A2, A3, A4, A6>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A6)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A6> TypeCtor
for InTuple7_5<F, A0, A1, A2, A3, A4, A6> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, X, A6)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple7_6<F, A0, A1, A2, A3, A4, A5>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5> TypeCtor
for InTuple7_6<F, A0, A1, A2, A3, A4, A5> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, X)>;
}
impl<
    T0: ToProxy,
    T1: ToProxy,
    T2: ToProxy,
    T3: ToProxy,
    T4: ToProxy,
    T5: ToProxy,
    T6: ToProxy,
> ToProxy for (T0, T1, T2, T3, T4, T5, T6) {
    type Output = (
        T0::Output,
        T1::Output,
        T2::Output,
        T3::Output,
        T4::Output,
        T5::Output,
        T6::Output,
    );
    fn to_proxy(self) -> Self::Output {
        (
            self.0.to_proxy(),
            self.1.to_proxy(),
            self.2.to_proxy(),
            self.3.to_proxy(),
            self.4.to_proxy(),
            self.5.to_proxy(),
            self.6.to_proxy(),
        )
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID && T4::IS_ID
        && T5::IS_ID && T6::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple7_0<F, T1, T2, T3, T4, T5, T6>>(x) else {
            unreachable!()
        };
        let Ok(x) = T1::cast::<InTuple7_1<F, T0::Output, T2, T3, T4, T5, T6>>(x) else {
            unreachable!()
        };
        let Ok(x) = T2::cast::<InTuple7_2<F, T0::Output, T1::Output, T3, T4, T5, T6>>(x)
        else { unreachable!() };
        let Ok(x) = T3::cast::<
            InTuple7_3<F, T0::Output, T1::Output, T2::Output, T4, T5, T6>,
        >(x) else { unreachable!() };
        let Ok(x) = T4::cast::<
            InTuple7_4<F, T0::Output, T1::Output, T2::Output, T3::Output, T5, T6>,
        >(x) else { unreachable!() };
        let Ok(x) = T5::cast::<
            InTuple7_5<F, T0::Output, T1::Output, T2::Output, T3::Output, T4::Output, T6>,
        >(x) else { unreachable!() };
        let Ok(x) = T6::cast::<
            InTuple7_6<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
            >,
        >(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_0<F, A1, A2, A3, A4, A5, A6, A7>(
    core::marker::PhantomData<(F, A1, A2, A3, A4, A5, A6, A7)>,
);
impl<F: TypeCtor, A1, A2, A3, A4, A5, A6, A7> TypeCtor
for InTuple8_0<F, A1, A2, A3, A4, A5, A6, A7> {
    type Apply<X> = F::Apply<(X, A1, A2, A3, A4, A5, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_1<F, A0, A2, A3, A4, A5, A6, A7>(
    core::marker::PhantomData<(F, A0, A2, A3, A4, A5, A6, A7)>,
);
impl<F: TypeCtor, A0, A2, A3, A4, A5, A6, A7> TypeCtor
for InTuple8_1<F, A0, A2, A3, A4, A5, A6, A7> {
    type Apply<X> = F::Apply<(A0, X, A2, A3, A4, A5, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_2<F, A0, A1, A3, A4, A5, A6, A7>(
    core::marker::PhantomData<(F, A0, A1, A3, A4, A5, A6, A7)>,
);
impl<F: TypeCtor, A0, A1, A3, A4, A5, A6, A7> TypeCtor
for InTuple8_2<F, A0, A1, A3, A4, A5, A6, A7> {
    type Apply<X> = F::Apply<(A0, A1, X, A3, A4, A5, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_3<F, A0, A1, A2, A4, A5, A6, A7>(
    core::marker::PhantomData<(F, A0, A1, A2, A4, A5, A6, A7)>,
);
impl<F: TypeCtor, A0, A1, A2, A4, A5, A6, A7> TypeCtor
for InTuple8_3<F, A0, A1, A2, A4, A5, A6, A7> {
    type Apply<X> = F::Apply<(A0, A1, A2, X, A4, A5, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_4<F, A0, A1, A2, A3, A5, A6, A7>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A5, A6, A7)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A5, A6, A7> TypeCtor
for InTuple8_4<F, A0, A1, A2, A3, A5, A6, A7> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, X, A5, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_5<F, A0, A1, A2, A3, A4, A6, A7>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A6, A7)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A6, A7> TypeCtor
for InTuple8_5<F, A0, A1, A2, A3, A4, A6, A7> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, X, A6, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_6<F, A0, A1, A2, A3, A4, A5, A7>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5, A7)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5, A7> TypeCtor
for InTuple8_6<F, A0, A1, A2, A3, A4, A5, A7> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, X, A7)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple8_7<F, A0, A1, A2, A3, A4, A5, A6>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5, A6)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5, A6> TypeCtor
for InTuple8_7<F, A0, A1, A2, A3, A4, A5, A6> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, A6, X)>;
}
impl<
    T0: ToProxy,
    T1: ToProxy,
    T2: ToProxy,
    T3: ToProxy,
    T4: ToProxy,
    T5: ToProxy,
    T6: ToProxy,
    T7: ToProxy,
> ToProxy for (T0, T1, T2, T3, T4, T5, T6, T7) {
    type Output = (
        T0::Output,
        T1::Output,
        T2::Output,
        T3::Output,
        T4::Output,
        T5::Output,
        T6::Output,
        T7::Output,
    );
    fn to_proxy(self) -> Self::Output {
        (
            self.0.to_proxy(),
            self.1.to_proxy(),
            self.2.to_proxy(),
            self.3.to_proxy(),
            self.4.to_proxy(),
            self.5.to_proxy(),
            self.6.to_proxy(),
            self.7.to_proxy(),
        )
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID && T4::IS_ID
        && T5::IS_ID && T6::IS_ID && T7::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple8_0<F, T1, T2, T3, T4, T5, T6, T7>>(x) else {
            unreachable!()
        };
        let Ok(x) = T1::cast::<InTuple8_1<F, T0::Output, T2, T3, T4, T5, T6, T7>>(x)
        else { unreachable!() };
        let Ok(x) = T2::cast::<
            InTuple8_2<F, T0::Output, T1::Output, T3, T4, T5, T6, T7>,
        >(x) else { unreachable!() };
        let Ok(x) = T3::cast::<
            InTuple8_3<F, T0::Output, T1::Output, T2::Output, T4, T5, T6, T7>,
        >(x) else { unreachable!() };
        let Ok(x) = T4::cast::<
            InTuple8_4<F, T0::Output, T1::Output, T2::Output, T3::Output, T5, T6, T7>,
        >(x) else { unreachable!() };
        let Ok(x) = T5::cast::<
            InTuple8_5<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T6,
                T7,
            >,
        >(x) else { unreachable!() };
        let Ok(x) = T6::cast::<
            InTuple8_6<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
                T7,
            >,
        >(x) else { unreachable!() };
        let Ok(x) = T7::cast::<
            InTuple8_7<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
                T6::Output,
            >,
        >(x) else { unreachable!() };
        Ok(x)
    }
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_0<F, A1, A2, A3, A4, A5, A6, A7, A8>(
    core::marker::PhantomData<(F, A1, A2, A3, A4, A5, A6, A7, A8)>,
);
impl<F: TypeCtor, A1, A2, A3, A4, A5, A6, A7, A8> TypeCtor
for InTuple9_0<F, A1, A2, A3, A4, A5, A6, A7, A8> {
    type Apply<X> = F::Apply<(X, A1, A2, A3, A4, A5, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_1<F, A0, A2, A3, A4, A5, A6, A7, A8>(
    core::marker::PhantomData<(F, A0, A2, A3, A4, A5, A6, A7, A8)>,
);
impl<F: TypeCtor, A0, A2, A3, A4, A5, A6, A7, A8> TypeCtor
for InTuple9_1<F, A0, A2, A3, A4, A5, A6, A7, A8> {
    type Apply<X> = F::Apply<(A0, X, A2, A3, A4, A5, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_2<F, A0, A1, A3, A4, A5, A6, A7, A8>(
    core::marker::PhantomData<(F, A0, A1, A3, A4, A5, A6, A7, A8)>,
);
impl<F: TypeCtor, A0, A1, A3, A4, A5, A6, A7, A8> TypeCtor
for InTuple9_2<F, A0, A1, A3, A4, A5, A6, A7, A8> {
    type Apply<X> = F::Apply<(A0, A1, X, A3, A4, A5, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_3<F, A0, A1, A2, A4, A5, A6, A7, A8>(
    core::marker::PhantomData<(F, A0, A1, A2, A4, A5, A6, A7, A8)>,
);
impl<F: TypeCtor, A0, A1, A2, A4, A5, A6, A7, A8> TypeCtor
for InTuple9_3<F, A0, A1, A2, A4, A5, A6, A7, A8> {
    type Apply<X> = F::Apply<(A0, A1, A2, X, A4, A5, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_4<F, A0, A1, A2, A3, A5, A6, A7, A8>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A5, A6, A7, A8)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A5, A6, A7, A8> TypeCtor
for InTuple9_4<F, A0, A1, A2, A3, A5, A6, A7, A8> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, X, A5, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_5<F, A0, A1, A2, A3, A4, A6, A7, A8>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A6, A7, A8)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A6, A7, A8> TypeCtor
for InTuple9_5<F, A0, A1, A2, A3, A4, A6, A7, A8> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, X, A6, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_6<F, A0, A1, A2, A3, A4, A5, A7, A8>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5, A7, A8)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5, A7, A8> TypeCtor
for InTuple9_6<F, A0, A1, A2, A3, A4, A5, A7, A8> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, X, A7, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_7<F, A0, A1, A2, A3, A4, A5, A6, A8>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5, A6, A8)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5, A6, A8> TypeCtor
for InTuple9_7<F, A0, A1, A2, A3, A4, A5, A6, A8> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, A6, X, A8)>;
}
#[allow(dead_code, non_camel_case_types)]
struct InTuple9_8<F, A0, A1, A2, A3, A4, A5, A6, A7>(
    core::marker::PhantomData<(F, A0, A1, A2, A3, A4, A5, A6, A7)>,
);
impl<F: TypeCtor, A0, A1, A2, A3, A4, A5, A6, A7> TypeCtor
for InTuple9_8<F, A0, A1, A2, A3, A4, A5, A6, A7> {
    type Apply<X> = F::Apply<(A0, A1, A2, A3, A4, A5, A6, A7, X)>;
}
impl<
    T0: ToProxy,
    T1: ToProxy,
    T2: ToProxy,
    T3: ToProxy,
    T4: ToProxy,
    T5: ToProxy,
    T6: ToProxy,
    T7: ToProxy,
    T8: ToProxy,
> ToProxy for (T0, T1, T2, T3, T4, T5, T6, T7, T8) {
    type Output = (
        T0::Output,
        T1::Output,
        T2::Output,
        T3::Output,
        T4::Output,
        T5::Output,
        T6::Output,
        T7::Output,
        T8::Output,
    );
    fn to_proxy(self) -> Self::Output {
        (
            self.0.to_proxy(),
            self.1.to_proxy(),
            self.2.to_proxy(),
            self.3.to_proxy(),
            self.4.to_proxy(),
            self.5.to_proxy(),
            self.6.to_proxy(),
            self.7.to_proxy(),
            self.8.to_proxy(),
        )
    }
    const IS_ID: bool = T0::IS_ID && T1::IS_ID && T2::IS_ID && T3::IS_ID && T4::IS_ID
        && T5::IS_ID && T6::IS_ID && T7::IS_ID && T8::IS_ID;
    fn cast<F: TypeCtor>(
        x: F::Apply<Self>,
    ) -> Result<F::Apply<Self::Output>, F::Apply<Self>> {
        if !Self::IS_ID {
            return Err(x);
        }
        let Ok(x) = T0::cast::<InTuple9_0<F, T1, T2, T3, T4, T5, T6, T7, T8>>(x) else {
            unreachable!()
        };
        let Ok(x) = T1::cast::<InTuple9_1<F, T0::Output, T2, T3, T4, T5, T6, T7, T8>>(x)
        else { unreachable!() };
        let Ok(x) = T2::cast::<
            InTuple9_2<F, T0::Output, T1::Output, T3, T4, T5, T6, T7, T8>,
        >(x) else { unreachable!() };
        let Ok(x) = T3::cast::<
            InTuple9_3<F, T0::Output, T1::Output, T2::Output, T4, T5, T6, T7, T8>,
        >(x) else { unreachable!() };
        let Ok(x) = T4::cast::<
            InTuple9_4<F, T0::Output, T1::Output, T2::Output, T3::Output, T5, T6, T7, T8>,
        >(x) else { unreachable!() };
        let Ok(x) = T5::cast::<
            InTuple9_5<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T6,
                T7,
                T8,
            >,
        >(x) else { unreachable!() };
        let Ok(x) = T6::cast::<
            InTuple9_6<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
                T7,
                T8,
            >,
        >(x) else { unreachable!() };
        let Ok(x) = T7::cast::<
            InTuple9_7<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
                T6::Output,
                T8,
            >,
        >(x) else { unreachable!() };
        let Ok(x) = T8::cast::<
            InTuple9_8<
                F,
                T0::Output,
                T1::Output,
                T2::Output,
                T3::Output,
                T4::Output,
                T5::Output,
                T6::Output,
                T7::Output,
            >,
        >(x) else { unreachable!() };
        Ok(x)
    }
}
impl Relate for exports::test::guest::api::Session {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.get::<wrapped_test::guest::api::Session>().handle(),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for exports::test::guest::api::SessionBorrow<'a> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.get::<wrapped_test::guest::api::Session>().handle(),
            true,
            s,
            e,
        )
    }
}
impl Relate for exports::test::guest::tally::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.get::<wrapped_test::guest::tally::Counter>().handle(),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for exports::test::guest::tally::CounterBorrow<'a> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.get::<wrapped_test::guest::tally::Counter>().handle(),
            true,
            s,
            e,
        )
    }
}
impl Relate for test::host::types::Point {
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
impl Relate for test::host::types::Shape {
    const HAS: bool = false || <u32 as Relate>::HAS
        || <test::host::types::Point as Relate>::HAS || <String as Relate>::HAS;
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
impl Relate for test::host::types::Color {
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
impl Relate for test::host::types::Perms {}
impl Relate for test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.handle(),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for &'a test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.handle(),
            true,
            s,
            e,
        )
    }
}
impl Relate for wrapped_test::guest::api::Session {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.handle(),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for &'a wrapped_test::guest::api::Session {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.handle(),
            true,
            s,
            e,
        )
    }
}
impl Relate for wrapped_test::guest::tally::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.handle(),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for &'a wrapped_test::guest::tally::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.handle(),
            true,
            s,
            e,
        )
    }
}
impl Relate for wrapped_test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            proxy::conversion::conversion::get_id_wrapped_test_host_types_counter(self),
            false,
            s,
            e,
        )
    }
}
impl<'a> Relate for &'a wrapped_test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            proxy::conversion::conversion::get_id_wrapped_test_host_types_counter(self),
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
thread_local! {
    static SENDER : std::cell::Cell < Party > = const { std::cell::Cell::new(Party::Host)
    };
}
#[allow(dead_code)]
const TRACE_TABLE: Table = Table::Exports;
#[allow(dead_code)]
fn trace_at() -> u32 {
    proxy::conversion::executor::current_step()
}
thread_local! {
    static PENDING_CALLS : std::cell::Cell < u32 > = const { std::cell::Cell::new(0) };
}
/// Calls an async export, as `call_export` does, running the executor until the last
/// pending call returns, then stopping it, which lets it finish its jobs and return.
#[allow(dead_code)]
async fn call_export_recorded<T>(
    id: TaskId,
    call: impl std::future::Future<Output = T>,
) -> T {
    PENDING_CALLS.set(PENDING_CALLS.get() + 1);
    spawn(proxy::conversion::executor::run());
    let res = call_export(id, call).await;
    PENDING_CALLS.set(PENDING_CALLS.get() - 1);
    if PENDING_CALLS.get() == 0 {
        proxy::conversion::executor::stop();
    }
    res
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
