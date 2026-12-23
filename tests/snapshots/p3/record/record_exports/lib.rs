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
impl exports::test::p3::api::Guest for Stub {
    async fn run(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.run", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::run(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn tick(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.tick", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::tick(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn fetch(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.fetch", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::fetch(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn block(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.block", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::block(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn spin(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.spin", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::spin(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn peek(c: &exports::test::p3::api::Counter) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let c = c.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&c, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.peek", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::peek(&c).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn keep(c: exports::test::p3::api::Counter) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let c = c.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&c, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.keep", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::keep(c).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn fresh(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.fresh", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::fresh(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn abort(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.abort", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::abort(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
    async fn late(x: u32) -> u32 {
        let __call = proxy::recorder::export_record::open_export();
        let mut params: Vec<String> = Vec::new();
        let x = x.to_proxy(Sender::Host);
        params
            .push(
                wasm_wave::to_string(&Relate::synth(&x, Sender::Host, Some(&__call)))
                    .unwrap(),
            );
        proxy::recorder::export_record::export(&__call, "test:p3/api.late", &params);
        let __start = proxy::util::debug::now();
        let res = wrapped_test::p3::api::late(x).await;
        let __time = proxy::util::debug::now() - __start;
        let __ret = Some(
            wasm_wave::to_string(&Relate::synth(&res, Sender::Guest, None)).unwrap(),
        );
        let __out = res.to_proxy(Sender::Guest);
        proxy::recorder::export_record::export_ret(
            &__call,
            __ret.as_deref(),
            Some(__time),
        );
        __out
    }
}
impl ValueTyped for test::p3::host::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a test::p3::host::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for test::p3::host::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a test::p3::host::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for wrapped_test::p3::host::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a wrapped_test::p3::host::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for wrapped_test::p3::host::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a wrapped_test::p3::host::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
#[allow(unused_imports)]
use wasm_wave::{wasm::WasmValue, value::{Value, Type, convert::{ToValue, ValueTyped}}};
impl ToProxy for test::p3::host::Counter {
    type Output = wrapped_test::p3::host::Counter;
    fn to_proxy(self, _s: Sender) -> Self::Output {
        proxy::conversion::conversion::get_wrapped_test_p3_host_counter(self)
    }
}
impl<'a> ToProxy for &'a test::p3::host::Counter {
    type Output = &'a wrapped_test::p3::host::Counter;
    fn to_proxy(self, _s: Sender) -> Self::Output {
        unreachable!()
    }
}
impl ToProxy for wrapped_test::p3::host::Counter {
    type Output = test::p3::host::Counter;
    fn to_proxy(self, _s: Sender) -> Self::Output {
        proxy::conversion::conversion::get_host_test_p3_host_counter(self)
    }
}
impl<'a> ToProxy for &'a wrapped_test::p3::host::Counter {
    type Output = &'a test::p3::host::Counter;
    fn to_proxy(self, _s: Sender) -> Self::Output {
        unreachable!()
    }
}
trait ToProxy: Sized {
    type Output;
    fn to_proxy(self, s: Sender) -> Self::Output;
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
    fn to_proxy(self, _s: Sender) -> Self::Output {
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        match T::cast::<InVec<Id>>(self) {
            Ok(v) => v,
            Err(v) => v.into_iter().map(|x| x.to_proxy(s)).collect(),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        match self {
            Ok(ok) => Ok(ok.to_proxy(s)),
            Err(err) => Err(err.to_proxy(s)),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        self.map(|x| x.to_proxy(s))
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
        $(impl ToProxy for $t { type Output = $t; fn to_proxy(self, _s : Sender) ->
        Self::Output { self } const IS_ID : bool = true; fn cast < F : TypeCtor > (x :
        F::Apply < Self >) -> Result < F::Apply < Self::Output >, F::Apply < Self >> {
        Ok(x) } })*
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (self.0.to_proxy(s),)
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (self.0.to_proxy(s), self.1.to_proxy(s))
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (self.0.to_proxy(s), self.1.to_proxy(s), self.2.to_proxy(s))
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (self.0.to_proxy(s), self.1.to_proxy(s), self.2.to_proxy(s), self.3.to_proxy(s))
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (
            self.0.to_proxy(s),
            self.1.to_proxy(s),
            self.2.to_proxy(s),
            self.3.to_proxy(s),
            self.4.to_proxy(s),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (
            self.0.to_proxy(s),
            self.1.to_proxy(s),
            self.2.to_proxy(s),
            self.3.to_proxy(s),
            self.4.to_proxy(s),
            self.5.to_proxy(s),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (
            self.0.to_proxy(s),
            self.1.to_proxy(s),
            self.2.to_proxy(s),
            self.3.to_proxy(s),
            self.4.to_proxy(s),
            self.5.to_proxy(s),
            self.6.to_proxy(s),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (
            self.0.to_proxy(s),
            self.1.to_proxy(s),
            self.2.to_proxy(s),
            self.3.to_proxy(s),
            self.4.to_proxy(s),
            self.5.to_proxy(s),
            self.6.to_proxy(s),
            self.7.to_proxy(s),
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
    fn to_proxy(self, s: Sender) -> Self::Output {
        (
            self.0.to_proxy(s),
            self.1.to_proxy(s),
            self.2.to_proxy(s),
            self.3.to_proxy(s),
            self.4.to_proxy(s),
            self.5.to_proxy(s),
            self.6.to_proxy(s),
            self.7.to_proxy(s),
            self.8.to_proxy(s),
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
impl Relate for test::p3::host::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            self.handle(),
            false,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
    }
}
impl<'a> Relate for &'a test::p3::host::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            self.handle(),
            true,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
    }
}
impl Relate for wrapped_test::p3::host::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            proxy::conversion::conversion::get_id_wrapped_test_p3_host_counter(self),
            false,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
    }
}
impl<'a> Relate for &'a wrapped_test::p3::host::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:p3/host.counter"),
            proxy::conversion::conversion::get_id_wrapped_test_p3_host_counter(self),
            true,
            s,
            e.map(|e| e.unwrap_handle()).as_deref(),
            task,
        );
        Value::make_handle(handle.into())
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
