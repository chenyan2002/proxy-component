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
impl exports::test::host::types::Guest for Stub {
    type Counter = MockedResource;
    fn make_point(x: i32, y: i32) -> exports::test::host::types::Point {
        let __args = proxy::recorder::replay::import_args(
            "test:host/types@0.1.0.make-point",
        );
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
        let __wave = proxy::recorder::replay::import_ret()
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
        __val.to_rust()
    }
    fn check(
        p: exports::test::host::types::Perms,
        c: exports::test::host::types::Color,
    ) -> ::core::result::Result<exports::test::host::types::Shape, String> {
        let __args = proxy::recorder::replay::import_args("test:host/types@0.1.0.check");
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
        let __wave = proxy::recorder::replay::import_ret()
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
        __val.to_rust()
    }
    fn open(
        name: String,
    ) -> ::core::result::Result<exports::test::host::types::Counter, String> {
        let __args = proxy::recorder::replay::import_args("test:host/types@0.1.0.open");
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
        let __wave = proxy::recorder::replay::import_ret()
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
        __val.to_rust()
    }
}
impl exports::test::host::types::GuestCounter for MockedResource {
    fn new(start: u32) -> Self {
        let __args = proxy::recorder::replay::import_args(
            "new test:host/types/counter@0.1.0",
        );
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
        let __wave = proxy::recorder::replay::import_ret()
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
            let __m = MockedResource::new();
            proxy::util::gamma::bind(
                &__label(&__val, false),
                &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
                __m.id,
                false,
            );
            __m
        }
    }
    fn get(&self) -> u32 {
        let __args = proxy::recorder::replay::import_args(
            "test:host/types/counter@0.1.0.get",
        );
        if __args.len() != 1usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types/counter@0.1.0.get", 1usize, __args.len()
                ),
            );
        }
        let __e = __parse(&Type::handle("counter"), &__args[0]);
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            Some(&__e),
        );
        let __wave = proxy::recorder::replay::import_ret()
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:host/types/counter@0.1.0.get"
                    ),
                )
            });
        let __val = __parse(&<u32 as ValueTyped>::value_type(), &__wave);
        __val.to_rust()
    }
    fn add(&self, n: u32) -> () {
        let __args = proxy::recorder::replay::import_args(
            "test:host/types/counter@0.1.0.add",
        );
        if __args.len() != 2usize {
            __fail(
                format!(
                    "{} takes {} arguments, the trace has {}",
                    "test:host/types/counter@0.1.0.add", 2usize, __args.len()
                ),
            );
        }
        let __e = __parse(&Type::handle("counter"), &__args[0]);
        __relate_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.id,
            true,
            Sender::Guest,
            Some(&__e),
        );
        Relate::check(&n, &__parse(&<u32 as ValueTyped>::value_type(), &__args[1usize]));
        if let Some(wave) = proxy::recorder::replay::import_ret() {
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
        let __args = proxy::recorder::replay::import_args(
            "test:host/types/counter@0.1.0.merge",
        );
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
        let __wave = proxy::recorder::replay::import_ret()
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
        __val.to_rust()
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
                let __e = __parse(
                    &Type::handle("counter"),
                    &proxy::recorder::replay::import_drop(),
                );
                __relate_resource(
                    &__ty(
                        proxy::util::gamma::Owner::Host,
                        "test:host/types@0.1.0.counter",
                    ),
                    res.id,
                    false,
                    Sender::Guest,
                    Some(&__e),
                );
            }
        }
        None
    }
}
impl exports::test::log0_1_0::sink::Guest for Stub {
    fn write(msg: String) -> () {
        let __args = proxy::recorder::replay::import_args("test:log/sink@0.1.0.write");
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
        if let Some(wave) = proxy::recorder::replay::import_ret() {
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
        let __args = proxy::recorder::replay::import_args("test:log/sink@0.2.0.write");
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
        let __wave = proxy::recorder::replay::import_ret()
            .unwrap_or_else(|| {
                __fail(
                    format!(
                        "{} returns a value, the trace has none",
                        "test:log/sink@0.2.0.write"
                    ),
                )
            });
        let __val = __parse(&<bool as ValueTyped>::value_type(), &__wave);
        __val.to_rust()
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
impl ToRust<exports::test::host::types::Point> for Value {
    fn to_rust(&self) -> exports::test::host::types::Point {
        let fields: std::collections::BTreeMap<_, _> = self.unwrap_record().collect();
        exports::test::host::types::Point {
            x: fields["x"].to_rust(),
            y: fields["y"].to_rust(),
            label: fields["label"].to_rust(),
        }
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
impl ToRust<exports::test::host::types::Shape> for Value {
    fn to_rust(&self) -> exports::test::host::types::Shape {
        match self.unwrap_variant() {
            (ref case, Some(val)) if case == "circle" => {
                exports::test::host::types::Shape::Circle(val.to_rust())
            }
            (ref case, Some(val)) if case == "rect" => {
                exports::test::host::types::Shape::Rect(val.to_rust())
            }
            (ref case, Some(val)) if case == "HTTP-error" => {
                exports::test::host::types::Shape::HttpError(val.to_rust())
            }
            (ref case, None) if case == "empty" => {
                exports::test::host::types::Shape::Empty
            }
            _ => unreachable!(),
        }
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
impl ToRust<exports::test::host::types::Color> for Value {
    fn to_rust(&self) -> exports::test::host::types::Color {
        match self.unwrap_variant() {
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
impl ToRust<exports::test::host::types::Perms> for Value {
    fn to_rust(&self) -> exports::test::host::types::Perms {
        let flags: Vec<_> = self.unwrap_flags().map(|f| f.into_owned()).collect();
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
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.get::<MockedResource>().id,
            false,
        )
    }
}
impl<'a> ToValue for exports::test::host::types::CounterBorrow<'a> {
    fn to_value(&self) -> Value {
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            self.get::<MockedResource>().id,
            true,
        )
    }
}
impl ToRust<exports::test::host::types::Counter> for Value {
    fn to_rust(&self) -> exports::test::host::types::Counter {
        let label = __label(self, false);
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
impl<'a> ToRust<exports::test::host::types::CounterBorrow<'a>> for Value {
    #[allow(unreachable_code, unused_variables)]
    fn to_rust(&self) -> exports::test::host::types::CounterBorrow<'a> {
        let label = __label(self, true);
        unreachable!()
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
/// Whether a handle value's label is a borrow, and the label it refers to.
#[allow(dead_code)]
fn __split_borrow(label: &str) -> (bool, String) {
    match label.strip_prefix("borrow-") {
        Some(label) => (true, label.to_string()),
        None => (false, label.to_string()),
    }
}
#[allow(dead_code)]
fn __handle_value(borrow: bool, label: &str) -> Value {
    let label = if borrow { format!("borrow-{label}") } else { label.to_string() };
    Value::make_handle(label.into())
}
/// The label of a handle value in the trace, which must be own or a borrow.
#[allow(dead_code)]
fn __label(e: &Value, borrow: bool) -> String {
    let (is_borrow, label) = __split_borrow(&e.unwrap_handle());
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
thread_local! {
    #[doc =
    r" The labels of the guest resources Elab moved into the current export call, by"]
    #[doc =
    r" identity (fuzz, dialog). Move consumed their bindings, so printing the call"]
    #[doc = r" can't find them in Γ."] static MOVED : std::cell::RefCell < Vec <
    (proxy::util::gamma::ResourceType, u32, String) >> = const {
    std::cell::RefCell::new(Vec::new()) };
}
#[allow(dead_code)]
fn __record_move(ty: &proxy::util::gamma::ResourceType, id: u32, label: &str) {
    MOVED.with_borrow_mut(|moved| moved.push((ty.clone(), id, label.to_string())));
}
#[allow(dead_code)]
fn __clear_moved() {
    MOVED.with_borrow_mut(|moved| moved.clear());
}
/// A resource's handle value, for printing: its label in Γ, or the label it had when
/// Elab moved it into the current call.
#[allow(dead_code)]
fn __show_resource(
    ty: &proxy::util::gamma::ResourceType,
    id: u32,
    borrow: bool,
) -> Value {
    let label = proxy::util::gamma::label_of(ty, id)
        .or_else(|| {
            MOVED
                .with_borrow(|moved| {
                    moved
                        .iter()
                        .find(|(t, i, _)| {
                            t.owner == ty.owner && t.name == ty.name && *i == id
                        })
                        .map(|(_, _, label)| label.clone())
                })
        });
    match label {
        Some(label) => __handle_value(borrow, &label),
        None => Value::make_handle("unbound".into()),
    }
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
/// Check of an export's result against the trace's.
#[allow(dead_code)]
fn __check_ret<T: Relate + ValueTyped>(res: &T, wave: &str) {
    res.check(&__parse(&T::value_type(), wave));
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
