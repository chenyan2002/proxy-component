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
    const SITES: &'static [(&'static str, u32, &'static [&'static str])] = &[];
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
impl exports::test::host::types::Guest for Stub {
    type Counter = MockedResource;
    fn make_point(x: i32, y: i32) -> exports::test::host::types::Point {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types@0.1.0.make-point");
        let __args = &__call.args;
        if __args.len() != 2usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types@0.1.0.make-point", 2usize, __args.len()
                ),
            );
        }
        Relate::check(&x, &__parse(&<i32 as ValueTyped>::value_type(), &__args[0usize]));
        Relate::check(&y, &__parse(&<i32 as ValueTyped>::value_type(), &__args[1usize]));
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types@0.1.0.make-point"
                    ),
                )
            });
        let __val = __parse(
            &<exports::test::host::types::Point as ValueTyped>::value_type(),
            &__wave,
        );
        <exports::test::host::types::Point as Relate>::elab(&__val, None)
    }
    fn check(
        p: exports::test::host::types::Perms,
        c: exports::test::host::types::Color,
    ) -> ::core::result::Result<exports::test::host::types::Shape, String> {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types@0.1.0.check");
        let __args = &__call.args;
        if __args.len() != 2usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types@0.1.0.check", 2usize, __args.len()
                ),
            );
        }
        Relate::check(
            &p,
            &__parse(
                &<exports::test::host::types::Perms as ValueTyped>::value_type(),
                &__args[0usize],
            ),
        );
        Relate::check(
            &c,
            &__parse(
                &<exports::test::host::types::Color as ValueTyped>::value_type(),
                &__args[1usize],
            ),
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types@0.1.0.check"
                    ),
                )
            });
        let __val = __parse(
            &<::core::result::Result<
                exports::test::host::types::Shape,
                String,
            > as ValueTyped>::value_type(),
            &__wave,
        );
        <::core::result::Result<
            exports::test::host::types::Shape,
            String,
        > as Relate>::elab(&__val, None)
    }
    fn open(
        name: String,
    ) -> ::core::result::Result<exports::test::host::types::Counter, String> {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types@0.1.0.open");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types@0.1.0.open", 1usize, __args.len()
                ),
            );
        }
        Relate::check(
            &name,
            &__parse(&<String as ValueTyped>::value_type(), &__args[0usize]),
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types@0.1.0.open"
                    ),
                )
            });
        let __val = __parse(
            &<::core::result::Result<
                exports::test::host::types::Counter,
                String,
            > as ValueTyped>::value_type(),
            &__wave,
        );
        <::core::result::Result<
            exports::test::host::types::Counter,
            String,
        > as Relate>::elab(&__val, None)
    }
}
impl exports::test::host::types::GuestCounter for MockedResource {
    fn new(start: u32) -> Self {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("new test:host/types/counter@0.1.0");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "new test:host/types/counter@0.1.0", 1usize, __args.len()
                ),
            );
        }
        Relate::check(
            &start,
            &__parse(&<u32 as ValueTyped>::value_type(), &__args[0usize]),
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "new test:host/types/counter@0.1.0"
                    ),
                )
            });
        let __val = __parse(&<Self as ValueTyped>::value_type(), &__wave);
        {
            let __gamma::Elaborated::New(__p) = __gamma::elab(
                &__val.unwrap_handle(),
                &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                false,
                None,
            ) else { unreachable!() };
            let __m = MockedResource::new();
            __expect(
                __gamma::attach(
                    &__p,
                    &__gamma::Kind::Resource(
                        __ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                    ),
                    __gamma::Location::ProxyHandle(__m.id),
                ),
            );
            __m
        }
    }
    fn get(&self) -> u32 {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types/counter@0.1.0.get");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types/counter@0.1.0.get", 1usize, __args.len()
                ),
            );
        }
        let __e = __parse(&Type::handle("counter"), &__args[0]);
        __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            Some(&__e.unwrap_handle()),
            None,
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types/counter@0.1.0.get"
                    ),
                )
            });
        let __val = __parse(&<u32 as ValueTyped>::value_type(), &__wave);
        <u32 as Relate>::elab(&__val, None)
    }
    fn add(&self, n: u32) -> () {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types/counter@0.1.0.add");
        let __args = &__call.args;
        if __args.len() != 2usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types/counter@0.1.0.add", 2usize, __args.len()
                ),
            );
        }
        let __e = __parse(&Type::handle("counter"), &__args[0]);
        __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            Some(&__e.unwrap_handle()),
            None,
        );
        Relate::check(&n, &__parse(&<u32 as ValueTyped>::value_type(), &__args[1usize]));
        let __ret = __call.ret_sync();
        if let Some(wave) = __ret {
            __fail(
                format!(
                    "{} returns nothing, the trace has {wave}",
                    "test:host/types/counter@0.1.0.add"
                ),
            );
        }
    }
    fn merge(
        a: exports::test::host::types::CounterBorrow<'_>,
        b: exports::test::host::types::Counter,
    ) -> exports::test::host::types::Counter {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:host/types/counter@0.1.0.merge");
        let __args = &__call.args;
        if __args.len() != 2usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types/counter@0.1.0.merge", 2usize, __args.len()
                ),
            );
        }
        Relate::check(
            &a,
            &__parse(
                &<exports::test::host::types::CounterBorrow<
                    '_,
                > as ValueTyped>::value_type(),
                &__args[0usize],
            ),
        );
        Relate::check(
            &b,
            &__parse(
                &<exports::test::host::types::Counter as ValueTyped>::value_type(),
                &__args[1usize],
            ),
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types/counter@0.1.0.merge"
                    ),
                )
            });
        let __val = __parse(
            &<exports::test::host::types::Counter as ValueTyped>::value_type(),
            &__wave,
        );
        <exports::test::host::types::Counter as Relate>::elab(&__val, None)
    }
    unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
        if let Some(res) = *unsafe { Box::from_raw(handle) } {
            if __gamma::label_of(
                    &__gamma::Kind::Resource(
                        __ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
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
                    &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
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
impl exports::test::log0_1_0::sink::Guest for Stub {
    fn write(msg: String) -> () {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:log/sink@0.1.0.write");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:log/sink@0.1.0.write", 1usize, __args.len()
                ),
            );
        }
        Relate::check(
            &msg,
            &__parse(&<String as ValueTyped>::value_type(), &__args[0usize]),
        );
        let __ret = __call.ret_sync();
        if let Some(wave) = __ret {
            __fail(
                format!(
                    "{} returns nothing, the trace has {wave}",
                    "test:log/sink@0.1.0.write"
                ),
            );
        }
    }
}
impl exports::test::log0_2_0::sink::Guest for Stub {
    fn write(msg: String) -> bool {
        let __call = abi_proxy::component::replay_call::<
            Io,
        >("test:log/sink@0.2.0.write");
        let __args = &__call.args;
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:log/sink@0.2.0.write", 1usize, __args.len()
                ),
            );
        }
        Relate::check(
            &msg,
            &__parse(&<String as ValueTyped>::value_type(), &__args[0usize]),
        );
        let __ret = __call.ret_sync();
        let __wave = __ret
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:log/sink@0.2.0.write"
                    ),
                )
            });
        let __val = __parse(&<bool as ValueTyped>::value_type(), &__wave);
        <bool as Relate>::elab(&__val, None)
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
impl Relate for exports::test::host::types::Point {
    #[allow(unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let fields: std::collections::BTreeMap<_, _> = e.unwrap_record().collect();
        Self {
            x: <i32 as Relate>::elab(&fields["x"], task),
            y: <i32 as Relate>::elab(&fields["y"], task),
            label: <::core::option::Option<
                String,
            > as Relate>::elab(&fields["label"], task),
        }
    }
    const HAS: bool = false || <i32 as Relate>::HAS || <i32 as Relate>::HAS
        || <::core::option::Option<String> as Relate>::HAS;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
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
            ("x", self.x.relate(s, task, __field(& fields, "x"))), ("y", self.y.relate(s,
            task, __field(& fields, "y"))), ("label", self.label.relate(s, task,
            __field(& fields, "label")))
        ];
        Value::make_record(&ty, fields).unwrap()
    }
}
impl Relate for exports::test::host::types::Shape {
    #[allow(unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        match e.unwrap_variant() {
            (c, Some(p)) if c == "circle" => {
                Self::Circle(<u32 as Relate>::elab(&p, task))
            }
            (c, Some(p)) if c == "rect" => {
                Self::Rect(<exports::test::host::types::Point as Relate>::elab(&p, task))
            }
            (c, Some(p)) if c == "HTTP-error" => {
                Self::HttpError(<String as Relate>::elab(&p, task))
            }
            (c, None) if c == "empty" => Self::Empty,
            (c, _) => __fail(format!("the trace has case {c}, which the type has not")),
        }
    }
    const HAS: bool = false || <u32 as Relate>::HAS
        || <exports::test::host::types::Point as Relate>::HAS || <String as Relate>::HAS;
    #[allow(unused_variables)]
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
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
                Value::make_variant(&ty, "circle", Some(x.relate(s, task, p)))
            }
            Self::Rect(x) => {
                let p = __case(&ev, "rect", true);
                Value::make_variant(&ty, "rect", Some(x.relate(s, task, p)))
            }
            Self::HttpError(x) => {
                let p = __case(&ev, "HTTP-error", true);
                Value::make_variant(&ty, "HTTP-error", Some(x.relate(s, task, p)))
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
    #[allow(unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        match e.unwrap_variant() {
            (c, None) if c == "red" => Self::Red,
            (c, None) if c == "green" => Self::Green,
            (c, None) if c == "DNS-blue" => Self::DnsBlue,
            (c, _) => __fail(format!("the trace has case {c}, which the type has not")),
        }
    }
    const HAS: bool = false;
    #[allow(unused_variables)]
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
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
impl Relate for exports::test::host::types::Perms {
    #[allow(unused_variables)]
    fn elab(e: &Value, task: Option<&str>) -> Self {
        let flags: Vec<_> = e.unwrap_flags().map(|f| f.into_owned()).collect();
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
impl Relate for exports::test::host::types::Counter {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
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
                &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                false,
                task,
            ) else { unreachable!() };
            let __m = MockedResource::new();
            __expect(
                __gamma::attach(
                    &__p,
                    &__gamma::Kind::Resource(
                        __ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                    ),
                    __gamma::Location::ProxyHandle(__m.id),
                ),
            );
            exports::test::host::types::Counter::new(__m)
        }
    }
}
impl<'a> Relate for exports::test::host::types::CounterBorrow<'a> {
    const HAS: bool = true;
    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
        let handle = __gamma::relate(
            &__ty(__gamma::Owner::Host, "test:host/types@0.1.0.counter"),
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
