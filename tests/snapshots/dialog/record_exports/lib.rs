mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
impl exports::proxy::recorder::start_replay::Guest for Stub {
    async fn start() -> () {
        let mut __executor = wit_bindgen::spawn_local(
            proxy::conversion::executor::run(),
        );
        let display_names = [
            "All done".to_string(),
            "test:guest/api@0.1.0.run".to_string(),
            "test:guest/api@0.1.0.classify".to_string(),
            "test:guest/api@0.1.0.begin".to_string(),
            "test:guest/api@0.1.0.end".to_string(),
            "test:guest/api@0.1.0.peek".to_string(),
            "new test:guest/api/session@0.1.0".to_string(),
            "test:guest/api/session@0.1.0.name".to_string(),
            "new test:guest/tally/counter@0.1.0".to_string(),
            "test:guest/tally/counter@0.1.0.get".to_string(),
            "Drop a resource".to_string(),
        ];
        'dialog: loop {
            let idx = proxy::util::dialog::read_select(
                0,
                "Select an export function to call",
                &display_names,
            ) as usize;
            'call: {
                match idx {
                    0 => break 'dialog,
                    1usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.run"),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(p),
                            "point")); match < test::guest::api::Point as Dialog >
                            ::read_value(0, & mut __used) { Some(w) => w, None => break
                            'call, } }, { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(c),
                            "borrow<counter>")); match < & test::guest::api::Counter as
                            Dialog > ::read_value(0, & mut __used) { Some(w) => w, None
                            => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.run", __params
                                .join(", ")
                            ),
                        );
                        let res = {
                            let p: test::guest::api::Point = Replay::replay(
                                &__w[0usize],
                            );
                            let c: &test::guest::api::Counter = Replay::replay(
                                &__w[1usize],
                            );
                            test::guest::api::run(&p, c)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    2usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/api@0.1.0.classify"
                            ),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(s),
                            "shape")); match < test::guest::api::Shape as Dialog >
                            ::read_value(0, & mut __used) { Some(w) => w, None => break
                            'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.classify", __params
                                .join(", ")
                            ),
                        );
                        let res = {
                            let s: test::guest::api::Shape = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::api::classify(&s)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    3usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.begin"),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(c),
                            "counter")); match < test::guest::api::Counter as Dialog >
                            ::read_value(0, & mut __used) { Some(w) => w, None => break
                            'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.begin", __params
                                .join(", ")
                            ),
                        );
                        let res = {
                            let c: test::guest::api::Counter = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::api::begin(c)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    4usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.end"),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(s),
                            "session")); match < test::guest::api::Session as Dialog >
                            ::read_value(0, & mut __used) { Some(w) => w, None => break
                            'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.end", __params
                                .join(", ")
                            ),
                        );
                        let res = {
                            let s: test::guest::api::Session = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::api::end(s)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    5usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.peek"),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(s),
                            "borrow<session>")); match < & test::guest::api::Session as
                            Dialog > ::read_value(0, & mut __used) { Some(w) => w, None
                            => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.peek", __params
                                .join(", ")
                            ),
                        );
                        let res = {
                            let s: &test::guest::api::Session = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::api::peek(s)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    6usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "new test:guest/api/session@0.1.0"
                            ),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(name),
                            "string")); match < String as Dialog > ::read_value(0, & mut
                            __used) { Some(w) => w, None => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "new test:guest/api/session@0.1.0",
                                __params.join(", ")
                            ),
                        );
                        let res = {
                            let name: String = Replay::replay(&__w[0usize]);
                            test::guest::api::Session::new(&name)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    7usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/api/session@0.1.0.name"
                            ),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(self_),
                            "borrow<session>")); match < & test::guest::api::Session as
                            Dialog > ::read_value(0, & mut __used) { Some(w) => w, None
                            => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api/session@0.1.0.name",
                                __params.join(", ")
                            ),
                        );
                        let res = {
                            let self_: &test::guest::api::Session = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::api::Session::name(self_)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    8usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "new test:guest/tally/counter@0.1.0"
                            ),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(start),
                            "u32")); match < u32 as Dialog > ::read_value(0, & mut
                            __used) { Some(w) => w, None => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "new test:guest/tally/counter@0.1.0",
                                __params.join(", ")
                            ),
                        );
                        let res = {
                            let start: u32 = Replay::replay(&__w[0usize]);
                            test::guest::tally::Counter::new(start)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    9usize => {
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/tally/counter@0.1.0.get"
                            ),
                        );
                        let mut __used = Vec::new();
                        let __w: Vec<Value> = vec![
                            { proxy::util::dialog::print(0, &
                            format!("provide argument for {}: {}", stringify!(self_),
                            "borrow<counter>")); match < & test::guest::tally::Counter as
                            Dialog > ::read_value(0, & mut __used) { Some(w) => w, None
                            => break 'call, } }
                        ];
                        let __params: Vec<String> = __w
                            .iter()
                            .map(|w| wasm_wave::to_string(w).unwrap())
                            .collect();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/tally/counter@0.1.0.get",
                                __params.join(", ")
                            ),
                        );
                        let res = {
                            let self_: &test::guest::tally::Counter = Replay::replay(
                                &__w[0usize],
                            );
                            test::guest::tally::Counter::get(self_)
                        };
                        let __ret = wasm_wave::to_string(
                                &Relate::synth(&res, Sender::Guest),
                            )
                            .unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                        Replay::consume(res);
                    }
                    10usize => {
                        let mut __live: Vec<String> = Vec::new();
                        __live
                            .extend(
                                proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/api@0.1.0.session",
                                    ),
                                ),
                            );
                        __live
                            .extend(
                                proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/tally@0.1.0.counter",
                                    ),
                                ),
                            );
                        if __live.is_empty() {
                            proxy::util::dialog::print(
                                0,
                                "No resource of the guest is live",
                            );
                            break 'call;
                        }
                        let i = proxy::util::dialog::read_select(
                            0,
                            "Select a resource to drop",
                            &__live,
                        ) as usize;
                        let __label = __live[i].clone();
                        proxy::util::dialog::print(0, &format!("drop #{__label}"));
                        {
                            let (__ty, __id) = proxy::util::gamma::take(&__label);
                            #[allow(unreachable_patterns)]
                            match __ty.name.as_str() {
                                "test:guest/api@0.1.0.session" if matches!(
                                    __ty.owner, proxy::util::gamma::Owner::Guest
                                ) => {
                                    drop(unsafe {
                                        test::guest::api::Session::from_handle(__id)
                                    })
                                }
                                "test:guest/tally@0.1.0.counter" if matches!(
                                    __ty.owner, proxy::util::gamma::Owner::Guest
                                ) => {
                                    drop(unsafe {
                                        test::guest::tally::Counter::from_handle(__id)
                                    })
                                }
                                _ => {
                                    __fail(
                                        format!(
                                            "#{} is a {}, which the host can't drop", & __label, __ty
                                            .name
                                        ),
                                    )
                                }
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            }
            proxy::util::gamma::end_scope();
            SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
            join_spawned().await;
            proxy::conversion::executor::stop();
            __executor.await;
            __executor = wit_bindgen::spawn_local(proxy::conversion::executor::run());
        }
        join_spawned().await;
        proxy::conversion::executor::stop();
        __executor.await;
    }
}
impl ValueTyped for test::guest::api::Session {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl<'a> ValueTyped for &'a test::guest::api::Session {
    fn value_type() -> Type {
        Type::handle("session")
    }
}
impl ToValue for test::guest::api::Session {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a test::guest::api::Session {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl ValueTyped for test::guest::tally::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl<'a> ValueTyped for &'a test::guest::tally::Counter {
    fn value_type() -> Type {
        Type::handle("counter")
    }
}
impl ToValue for test::guest::tally::Counter {
    fn to_value(&self) -> Value {
        unreachable!("a resource's trace form comes from Γ's rules")
    }
}
impl<'a> ToValue for &'a test::guest::tally::Counter {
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
impl Dialog for test::guest::api::Session {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        __select_live(
            dep,
            used,
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            "session",
            false,
        )
    }
}
impl<'a> Dialog for &'a test::guest::api::Session {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        __select_live(
            dep,
            used,
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            "session",
            true,
        )
    }
}
impl Dialog for test::guest::tally::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        __select_live(
            dep,
            used,
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            "counter",
            false,
        )
    }
}
impl<'a> Dialog for &'a test::guest::tally::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        __select_live(
            dep,
            used,
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            "counter",
            true,
        )
    }
}
impl Dialog for test::host::types::Point {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        proxy::util::dialog::print(
            dep,
            &format!("provide value for struct {}", "test:host/types@0.1.0.point"),
        );
        let mut fields = Vec::new();
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "x", "s32"),
        );
        fields.push(("x", <i32 as Dialog>::read_value(dep + 1, used)?));
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "y", "s32"),
        );
        fields.push(("y", <i32 as Dialog>::read_value(dep + 1, used)?));
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "label", "option<string>"),
        );
        fields
            .push((
                "label",
                <::core::option::Option<String> as Dialog>::read_value(dep + 1, used)?,
            ));
        Some(Value::make_record(&Self::value_type(), fields).unwrap())
    }
}
impl Dialog for test::host::types::Shape {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let cases = ["circle", "rect", "HTTP-error", "empty"];
        let names: Vec<String> = cases.iter().map(|c| c.to_string()).collect();
        let idx = proxy::util::dialog::read_select(
            dep,
            &format!("Select a variant for {}", "test:host/types@0.1.0.shape"),
            &names,
        ) as usize;
        let payload = match idx {
            0usize => Some(<u32 as Dialog>::read_value(dep + 1, used)?),
            1usize => {
                Some(<test::host::types::Point as Dialog>::read_value(dep + 1, used)?)
            }
            2usize => Some(<String as Dialog>::read_value(dep + 1, used)?),
            3usize => None,
            _ => unreachable!(),
        };
        Some(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
    }
}
impl Dialog for test::host::types::Color {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let cases = ["red", "green", "DNS-blue"];
        let names: Vec<String> = cases.iter().map(|c| c.to_string()).collect();
        let idx = proxy::util::dialog::read_select(
            dep,
            &format!("Select a variant for {}", "test:host/types@0.1.0.color"),
            &names,
        ) as usize;
        let payload = match idx {
            0usize => None,
            1usize => None,
            2usize => None,
            _ => unreachable!(),
        };
        Some(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
    }
}
impl Dialog for test::host::types::Perms {
    fn read_value(dep: u32, _used: &mut Vec<String>) -> Option<Value> {
        let names = ["read", "write", "exec"];
        let items: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let selections = proxy::util::dialog::read_multi_select(
            dep,
            &format!("Select flags for {}", "test:host/types@0.1.0.perms"),
            &items,
        );
        let flags: Vec<&str> = selections.iter().map(|i| names[*i as usize]).collect();
        Some(Value::make_flags(&Self::value_type(), flags).unwrap())
    }
}
impl Dialog for test::host::types::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        Some(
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
impl<'a> Dialog for &'a test::host::types::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        Some(
            __handle_value(
                true,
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
/// Reads a value of the type from the user, in trace form. Its labels are chosen, not
/// yet bound: Γ changes only when the call elaborates the value. `used` holds the
/// guest resources the call already uses, so that it doesn't pass one twice. `None`
/// if a guest resource it needs isn't live: the call is then skipped.
trait Dialog: ValueTyped {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value>;
}
/// The user picks a live label of the guest's `ty` that the call hasn't used.
#[allow(dead_code)]
fn __select_live(
    dep: u32,
    used: &mut Vec<String>,
    ty: &proxy::util::gamma::ResourceType,
    name: &str,
    borrow: bool,
) -> Option<Value> {
    let live: Vec<String> = proxy::util::gamma::live(ty)
        .into_iter()
        .filter(|label| !used.contains(label))
        .collect();
    if live.is_empty() {
        proxy::util::dialog::print(
            dep,
            &format!("No {name} is live that the call doesn't use already"),
        );
        return None;
    }
    let i = proxy::util::dialog::read_select(dep, &format!("Select a {name}"), &live)
        as usize;
    used.push(live[i].clone());
    Some(__handle_value(borrow, &live[i]))
}
impl<T: Dialog> Dialog for Option<T> {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let selection = proxy::util::dialog::read_select(
            dep,
            "Select an option tag",
            &["none".to_string(), "some".to_string()],
        );
        let val = if selection != 0 {
            Some(T::read_value(dep + 1, used)?)
        } else {
            None
        };
        Some(Value::make_option(&Self::value_type(), val).unwrap())
    }
}
impl<T: Dialog + 'static> Dialog for Vec<T> {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        use std::any::TypeId;
        if TypeId::of::<T>() == TypeId::of::<u8>() {
            let text = proxy::util::dialog::read_raw_string(
                dep,
                "Enter a string as list<u8>",
            );
            Some(text.into_bytes().to_value())
        } else {
            let len = proxy::util::dialog::read_num(dep, "Enter the length of the list");
            let items = (0..len)
                .map(|_| T::read_value(dep + 1, used))
                .collect::<Option<Vec<_>>>()?;
            Some(Value::make_list(&Self::value_type(), items).unwrap())
        }
    }
}
#[allow(dead_code)]
fn __read_result_case(dep: u32) -> bool {
    proxy::util::dialog::read_select(
        dep,
        "Select result",
        &["ok".to_string(), "err".to_string()],
    ) == 0
}
impl<T: Dialog, U: Dialog> Dialog for core::result::Result<T, U> {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let val = if __read_result_case(dep) {
            Ok(Some(T::read_value(dep + 1, used)?))
        } else {
            Err(Some(U::read_value(dep + 1, used)?))
        };
        Some(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl<U: Dialog> Dialog for core::result::Result<(), U> {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let val = if __read_result_case(dep) {
            Ok(None)
        } else {
            Err(Some(U::read_value(dep + 1, used)?))
        };
        Some(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl<T: Dialog> Dialog for core::result::Result<T, ()> {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let val = if __read_result_case(dep) {
            Ok(Some(T::read_value(dep + 1, used)?))
        } else {
            Err(None)
        };
        Some(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
impl Dialog for core::result::Result<(), ()> {
    fn read_value(dep: u32, _used: &mut Vec<String>) -> Option<Value> {
        let val = if __read_result_case(dep) { Ok(None) } else { Err(None) };
        Some(Value::make_result(&Self::value_type(), val).unwrap())
    }
}
macro_rules! impl_dialog_primitive {
    ($($ty:ty => $read_fn:ident),* $(,)?) => {
        $(impl Dialog for $ty { fn read_value(dep : u32, _used : & mut Vec < String >) ->
        Option < Value > { Some(__parse(& < Self as ValueTyped > ::value_type(), &
        proxy::util::dialog:: $read_fn (dep))) } })*
    };
}
impl_dialog_primitive! {
    bool => read_bool, u8 => read_u8, u16 => read_u16, u32 => read_u32, u64 => read_u64,
    i8 => read_s8, i16 => read_s16, i32 => read_s32, i64 => read_s64, f32 => read_f32,
    f64 => read_f64, char => read_char, String => read_string,
}
impl Dialog for wit_bindgen::rt::async_support::ErrorContext {
    fn read_value(_dep: u32, _used: &mut Vec<String>) -> Option<Value> {
        Some(Value::make_handle("error-context".into()))
    }
}
impl<T0: Dialog> Dialog for (T0,) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![T0::read_value(dep + 1, used) ?];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Dialog, T1: Dialog> Dialog for (T0, T1) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Dialog, T1: Dialog, T2: Dialog> Dialog for (T0, T1, T2) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Dialog, T1: Dialog, T2: Dialog, T3: Dialog> Dialog for (T0, T1, T2, T3) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?, T3::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Dialog, T1: Dialog, T2: Dialog, T3: Dialog, T4: Dialog> Dialog
for (T0, T1, T2, T3, T4) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?, T3::read_value(dep + 1, used) ?,
            T4::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<T0: Dialog, T1: Dialog, T2: Dialog, T3: Dialog, T4: Dialog, T5: Dialog> Dialog
for (T0, T1, T2, T3, T4, T5) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?, T3::read_value(dep + 1, used) ?,
            T4::read_value(dep + 1, used) ?, T5::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<
    T0: Dialog,
    T1: Dialog,
    T2: Dialog,
    T3: Dialog,
    T4: Dialog,
    T5: Dialog,
    T6: Dialog,
> Dialog for (T0, T1, T2, T3, T4, T5, T6) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?, T3::read_value(dep + 1, used) ?,
            T4::read_value(dep + 1, used) ?, T5::read_value(dep + 1, used) ?,
            T6::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl<
    T0: Dialog,
    T1: Dialog,
    T2: Dialog,
    T3: Dialog,
    T4: Dialog,
    T5: Dialog,
    T6: Dialog,
    T7: Dialog,
> Dialog for (T0, T1, T2, T3, T4, T5, T6, T7) {
    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
        let vals = vec![
            T0::read_value(dep + 1, used) ?, T1::read_value(dep + 1, used) ?,
            T2::read_value(dep + 1, used) ?, T3::read_value(dep + 1, used) ?,
            T4::read_value(dep + 1, used) ?, T5::read_value(dep + 1, used) ?,
            T6::read_value(dep + 1, used) ?, T7::read_value(dep + 1, used) ?
        ];
        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
    }
}
impl Replay for test::guest::api::Session {
    fn replay(value: &Value) -> Self {
        let label = __label(value, false);
        unsafe {
            test::guest::api::Session::from_handle(
                proxy::util::gamma::consume(
                    &label,
                    &__ty(
                        proxy::util::gamma::Owner::Guest,
                        "test:guest/api@0.1.0.session",
                    ),
                ),
            )
        }
    }
    fn consume(self) {
        std::mem::forget(self);
    }
}
impl<'a> Replay for &'a test::guest::api::Session {
    #[allow(unreachable_code, unused_variables)]
    fn replay(value: &Value) -> Self {
        let label = __label(value, true);
        {
            let __r = unsafe {
                test::guest::api::Session::from_handle(
                    proxy::util::gamma::lookup(
                        &label,
                        &__ty(
                            proxy::util::gamma::Owner::Guest,
                            "test:guest/api@0.1.0.session",
                        ),
                    ),
                )
            };
            &**SCOPED_ALLOC
                .with(|alloc| alloc.borrow_mut().alloc(std::mem::ManuallyDrop::new(__r)))
        }
    }
}
impl Replay for test::guest::tally::Counter {
    fn replay(value: &Value) -> Self {
        let label = __label(value, false);
        unsafe {
            test::guest::tally::Counter::from_handle(
                proxy::util::gamma::consume(
                    &label,
                    &__ty(
                        proxy::util::gamma::Owner::Guest,
                        "test:guest/tally@0.1.0.counter",
                    ),
                ),
            )
        }
    }
    fn consume(self) {
        std::mem::forget(self);
    }
}
impl<'a> Replay for &'a test::guest::tally::Counter {
    #[allow(unreachable_code, unused_variables)]
    fn replay(value: &Value) -> Self {
        let label = __label(value, true);
        {
            let __r = unsafe {
                test::guest::tally::Counter::from_handle(
                    proxy::util::gamma::lookup(
                        &label,
                        &__ty(
                            proxy::util::gamma::Owner::Guest,
                            "test:guest/tally@0.1.0.counter",
                        ),
                    ),
                )
            };
            &**SCOPED_ALLOC
                .with(|alloc| alloc.borrow_mut().alloc(std::mem::ManuallyDrop::new(__r)))
        }
    }
}
impl Replay for test::host::types::Point {
    #[allow(unused_variables)]
    fn replay(value: &Value) -> Self {
        let fields: std::collections::BTreeMap<_, _> = value.unwrap_record().collect();
        test::host::types::Point {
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
impl Replay for test::host::types::Shape {
    fn replay(value: &Value) -> Self {
        match value.unwrap_variant() {
            (ref case, Some(val)) if case == "circle" => {
                test::host::types::Shape::Circle(Replay::replay(&val))
            }
            (ref case, Some(val)) if case == "rect" => {
                test::host::types::Shape::Rect(Replay::replay(&val))
            }
            (ref case, Some(val)) if case == "HTTP-error" => {
                test::host::types::Shape::HttpError(Replay::replay(&val))
            }
            (ref case, None) if case == "empty" => test::host::types::Shape::Empty,
            _ => unreachable!(),
        }
    }
    fn consume(self) {
        match self {
            test::host::types::Shape::Circle(x) => Replay::consume(x),
            test::host::types::Shape::Rect(x) => Replay::consume(x),
            test::host::types::Shape::HttpError(x) => Replay::consume(x),
            test::host::types::Shape::Empty => {}
        }
    }
}
impl Replay for test::host::types::Color {
    fn replay(value: &Value) -> Self {
        match value.unwrap_variant() {
            (ref case, None) if case == "red" => test::host::types::Color::Red,
            (ref case, None) if case == "green" => test::host::types::Color::Green,
            (ref case, None) if case == "DNS-blue" => test::host::types::Color::DnsBlue,
            _ => unreachable!(),
        }
    }
    fn consume(self) {
        match self {
            test::host::types::Color::Red => {}
            test::host::types::Color::Green => {}
            test::host::types::Color::DnsBlue => {}
        }
    }
}
impl Replay for test::host::types::Perms {
    fn replay(value: &Value) -> Self {
        let flags: Vec<_> = value.unwrap_flags().map(|f| f.into_owned()).collect();
        let mut res = test::host::types::Perms::empty();
        if flags.iter().any(|flag| flag == "read") {
            res |= test::host::types::Perms::READ;
        }
        if flags.iter().any(|flag| flag == "write") {
            res |= test::host::types::Perms::WRITE;
        }
        if flags.iter().any(|flag| flag == "exec") {
            res |= test::host::types::Perms::EXEC;
        }
        res
    }
}
impl Replay for test::host::types::Counter {
    fn replay(value: &Value) -> Self {
        let label = __label(value, false);
        {
            let __r = proxy::conversion::conversion::get_mock_test_host_types_counter();
            proxy::util::gamma::bind(
                &label,
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                proxy::conversion::conversion::get_id_test_host_types_counter(&__r),
                false,
            );
            __r
        }
    }
}
impl<'a> Replay for &'a test::host::types::Counter {
    #[allow(unreachable_code, unused_variables)]
    fn replay(value: &Value) -> Self {
        let label = __label(value, true);
        {
            let __r = proxy::conversion::conversion::get_mock_test_host_types_counter();
            proxy::util::gamma::bind(
                &label,
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                proxy::conversion::conversion::get_id_test_host_types_counter(&__r),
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
impl Relate for test::guest::api::Session {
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
impl<'a> Relate for &'a test::guest::api::Session {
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
impl Relate for test::guest::tally::Counter {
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
impl<'a> Relate for &'a test::guest::tally::Counter {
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
            proxy::conversion::conversion::get_id_test_host_types_counter(self),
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
            proxy::conversion::conversion::get_id_test_host_types_counter(self),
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
