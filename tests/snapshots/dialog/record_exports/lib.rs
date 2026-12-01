mod bindings;
use bindings::*;
struct Stub;
bindings::export!(Stub with_types_in bindings);
impl exports::proxy::recorder::start_replay::Guest for Stub {
    fn start() -> () {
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
        loop {
            let idx = proxy::util::dialog::read_select(
                0,
                "Select an export function to call",
                &display_names,
            ) as usize;
            'call: {
                match idx {
                    0 => return,
                    1usize => {
                        if false {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api@0.1.0.run"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.run"),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(p), "point"
                            ),
                        );
                        let p: test::guest::api::Point = Dialog::read_value(0);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(c),
                                "borrow<counter>"
                            ),
                        );
                        let c: &test::guest::api::Counter = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&p)).unwrap());
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&c)).unwrap());
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.run", __params
                                .join(", ")
                            ),
                        );
                        let res = test::guest::api::run(&p, c);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                    }
                    2usize => {
                        if false {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api@0.1.0.classify"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/api@0.1.0.classify"
                            ),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(s), "shape"
                            ),
                        );
                        let s: test::guest::api::Shape = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&s)).unwrap());
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.classify", __params
                                .join(", ")
                            ),
                        );
                        let res = test::guest::api::classify(&s);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                    }
                    3usize => {
                        if false {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api@0.1.0.begin"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.begin"),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(c), "counter"
                            ),
                        );
                        let c: test::guest::api::Counter = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&c)).unwrap());
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.begin", __params
                                .join(", ")
                            ),
                        );
                        let res = test::guest::api::begin(c);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                        std::mem::forget(res);
                    }
                    4usize => {
                        if false
                            || proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/api@0.1.0.session",
                                    ),
                                )
                                .is_empty()
                        {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api@0.1.0.end"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.end"),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(s), "session"
                            ),
                        );
                        let s: test::guest::api::Session = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&s)).unwrap());
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.end", __params
                                .join(", ")
                            ),
                        );
                        let res = test::guest::api::end(s);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                    }
                    5usize => {
                        if false
                            || proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/api@0.1.0.session",
                                    ),
                                )
                                .is_empty()
                        {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api@0.1.0.peek"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!("call export func {}", "test:guest/api@0.1.0.peek"),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(s),
                                "borrow<session>"
                            ),
                        );
                        let s: &test::guest::api::Session = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(wasm_wave::to_string(&ToValue::to_value(&s)).unwrap());
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api@0.1.0.peek", __params
                                .join(", ")
                            ),
                        );
                        let res = test::guest::api::peek(s);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                    }
                    6usize => {
                        if false {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "new test:guest/api/session@0.1.0"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "new test:guest/api/session@0.1.0"
                            ),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(name), "string"
                            ),
                        );
                        let name: String = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(
                                wasm_wave::to_string(&ToValue::to_value(&name)).unwrap(),
                            );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "new test:guest/api/session@0.1.0",
                                __params.join(", ")
                            ),
                        );
                        let res = test::guest::api::Session::new(&name);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                        std::mem::forget(res);
                    }
                    7usize => {
                        if false
                            || proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/api@0.1.0.session",
                                    ),
                                )
                                .is_empty()
                        {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/api/session@0.1.0.name"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/api/session@0.1.0.name"
                            ),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(self_),
                                "borrow<session>"
                            ),
                        );
                        let self_: &test::guest::api::Session = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(
                                wasm_wave::to_string(&ToValue::to_value(&self_)).unwrap(),
                            );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/api/session@0.1.0.name",
                                __params.join(", ")
                            ),
                        );
                        let res = test::guest::api::Session::name(self_);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                    }
                    8usize => {
                        if false {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "new test:guest/tally/counter@0.1.0"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "new test:guest/tally/counter@0.1.0"
                            ),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(start), "u32"
                            ),
                        );
                        let start: u32 = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(
                                wasm_wave::to_string(&ToValue::to_value(&start)).unwrap(),
                            );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "new test:guest/tally/counter@0.1.0",
                                __params.join(", ")
                            ),
                        );
                        let res = test::guest::tally::Counter::new(start);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
                        std::mem::forget(res);
                    }
                    9usize => {
                        if false
                            || proxy::util::gamma::live(
                                    &__ty(
                                        proxy::util::gamma::Owner::Guest,
                                        "test:guest/tally@0.1.0.counter",
                                    ),
                                )
                                .is_empty()
                        {
                            proxy::util::dialog::print(
                                0,
                                &format!(
                                    "skip {}: a resource it takes isn't live",
                                    "test:guest/tally/counter@0.1.0.get"
                                ),
                            );
                            break 'call;
                        }
                        __clear_moved();
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "call export func {}", "test:guest/tally/counter@0.1.0.get"
                            ),
                        );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "provide argument for {}: {}", stringify!(self_),
                                "borrow<counter>"
                            ),
                        );
                        let self_: &test::guest::tally::Counter = Dialog::read_value(0);
                        let mut __params: Vec<String> = Vec::new();
                        __params
                            .push(
                                wasm_wave::to_string(&ToValue::to_value(&self_)).unwrap(),
                            );
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "export: {}({})", "test:guest/tally/counter@0.1.0.get",
                                __params.join(", ")
                            ),
                        );
                        let res = test::guest::tally::Counter::get(self_);
                        proxy::util::dialog::print(
                            0,
                            &format!(
                                "ret: {}", wasm_wave::to_string(& Relate::synth(& res,
                                Sender::Guest)).unwrap()
                            ),
                        );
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
        }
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
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.handle(),
            false,
        )
    }
}
impl<'a> ToValue for &'a test::guest::api::Session {
    fn to_value(&self) -> Value {
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            self.handle(),
            true,
        )
    }
}
impl ToRust<test::guest::api::Session> for Value {
    fn to_rust(&self) -> test::guest::api::Session {
        let label = __label(self, false);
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
}
impl<'a> ToRust<&'a test::guest::api::Session> for Value {
    #[allow(unreachable_code, unused_variables)]
    fn to_rust(&self) -> &'a test::guest::api::Session {
        let label = __label(self, true);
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
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.handle(),
            false,
        )
    }
}
impl<'a> ToValue for &'a test::guest::tally::Counter {
    fn to_value(&self) -> Value {
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            self.handle(),
            true,
        )
    }
}
impl ToRust<test::guest::tally::Counter> for Value {
    fn to_rust(&self) -> test::guest::tally::Counter {
        let label = __label(self, false);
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
}
impl<'a> ToRust<&'a test::guest::tally::Counter> for Value {
    #[allow(unreachable_code, unused_variables)]
    fn to_rust(&self) -> &'a test::guest::tally::Counter {
        let label = __label(self, true);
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
impl ToRust<test::host::types::Point> for Value {
    fn to_rust(&self) -> test::host::types::Point {
        let fields: std::collections::BTreeMap<_, _> = self.unwrap_record().collect();
        test::host::types::Point {
            x: fields["x"].to_rust(),
            y: fields["y"].to_rust(),
            label: fields["label"].to_rust(),
        }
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
impl ToRust<test::host::types::Shape> for Value {
    fn to_rust(&self) -> test::host::types::Shape {
        match self.unwrap_variant() {
            (ref case, Some(val)) if case == "circle" => {
                test::host::types::Shape::Circle(val.to_rust())
            }
            (ref case, Some(val)) if case == "rect" => {
                test::host::types::Shape::Rect(val.to_rust())
            }
            (ref case, Some(val)) if case == "HTTP-error" => {
                test::host::types::Shape::HttpError(val.to_rust())
            }
            (ref case, None) if case == "empty" => test::host::types::Shape::Empty,
            _ => unreachable!(),
        }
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
impl ToRust<test::host::types::Color> for Value {
    fn to_rust(&self) -> test::host::types::Color {
        match self.unwrap_variant() {
            (ref case, None) if case == "red" => test::host::types::Color::Red,
            (ref case, None) if case == "green" => test::host::types::Color::Green,
            (ref case, None) if case == "DNS-blue" => test::host::types::Color::DnsBlue,
            _ => unreachable!(),
        }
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
impl ToRust<test::host::types::Perms> for Value {
    fn to_rust(&self) -> test::host::types::Perms {
        let flags: Vec<_> = self.unwrap_flags().map(|f| f.into_owned()).collect();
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
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            proxy::conversion::conversion::get_id_test_host_types_counter(self),
            false,
        )
    }
}
impl<'a> ToValue for &'a test::host::types::Counter {
    fn to_value(&self) -> Value {
        __show_resource(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
            proxy::conversion::conversion::get_id_test_host_types_counter(self),
            true,
        )
    }
}
impl ToRust<test::host::types::Counter> for Value {
    fn to_rust(&self) -> test::host::types::Counter {
        let label = __label(self, false);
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
impl<'a> ToRust<&'a test::host::types::Counter> for Value {
    #[allow(unreachable_code, unused_variables)]
    fn to_rust(&self) -> &'a test::host::types::Counter {
        let label = __label(self, true);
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
    fn read_value(dep: u32) -> Self {
        let live = proxy::util::gamma::live(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
        );
        if live.is_empty() {
            __fail(format!("no {} is live", "session"));
        }
        let prompt = format!("Select a {}", "session");
        let i = proxy::util::dialog::read_select(dep, &prompt, &live) as usize;
        let label = live[i].clone();
        __record_move(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            proxy::util::gamma::lookup(
                &label,
                &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
            ),
            &label,
        );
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
}
impl<'a> Dialog for &'a test::guest::api::Session {
    #[allow(unused_variables)]
    fn read_value(dep: u32) -> Self {
        let live = proxy::util::gamma::live(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/api@0.1.0.session"),
        );
        if live.is_empty() {
            __fail(format!("no {} is live", "session"));
        }
        let prompt = format!("Select a {}", "session");
        let i = proxy::util::dialog::read_select(dep, &prompt, &live) as usize;
        let label = live[i].clone();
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
impl Dialog for test::guest::tally::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32) -> Self {
        let live = proxy::util::gamma::live(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
        );
        if live.is_empty() {
            __fail(format!("no {} is live", "counter"));
        }
        let prompt = format!("Select a {}", "counter");
        let i = proxy::util::dialog::read_select(dep, &prompt, &live) as usize;
        let label = live[i].clone();
        __record_move(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            proxy::util::gamma::lookup(
                &label,
                &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
            ),
            &label,
        );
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
}
impl<'a> Dialog for &'a test::guest::tally::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32) -> Self {
        let live = proxy::util::gamma::live(
            &__ty(proxy::util::gamma::Owner::Guest, "test:guest/tally@0.1.0.counter"),
        );
        if live.is_empty() {
            __fail(format!("no {} is live", "counter"));
        }
        let prompt = format!("Select a {}", "counter");
        let i = proxy::util::dialog::read_select(dep, &prompt, &live) as usize;
        let label = live[i].clone();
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
impl Dialog for test::host::types::Point {
    fn read_value(dep: u32) -> Self {
        proxy::util::dialog::print(
            dep,
            &format!("provide value for struct {}", "test:host/types@0.1.0.point"),
        );
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "x", "s32"),
        );
        let x = Dialog::read_value(dep + 1);
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "y", "s32"),
        );
        let y = Dialog::read_value(dep + 1);
        proxy::util::dialog::print(
            dep + 1,
            &format!("provide value for field {}: {}", "label", "option<string>"),
        );
        let label = Dialog::read_value(dep + 1);
        Self { x, y, label }
    }
}
impl Dialog for test::host::types::Shape {
    fn read_value(dep: u32) -> Self {
        let idx = proxy::util::dialog::read_select(
            dep,
            &format!("Select a variant for {}", "test:host/types@0.1.0.shape"),
            &[
                "circle".to_string(),
                "rect".to_string(),
                "HTTP-error".to_string(),
                "empty".to_string(),
            ],
        ) as usize;
        match idx {
            0usize => test::host::types::Shape::Circle(Dialog::read_value(dep + 1)),
            1usize => test::host::types::Shape::Rect(Dialog::read_value(dep + 1)),
            2usize => test::host::types::Shape::HttpError(Dialog::read_value(dep + 1)),
            3usize => test::host::types::Shape::Empty,
            _ => unreachable!(),
        }
    }
}
impl Dialog for test::host::types::Color {
    fn read_value(dep: u32) -> Self {
        let idx = proxy::util::dialog::read_select(
            dep,
            &format!("Select a variant for {}", "test:host/types@0.1.0.color"),
            &["red".to_string(), "green".to_string(), "DNS-blue".to_string()],
        ) as usize;
        match idx {
            0usize => test::host::types::Color::Red,
            1usize => test::host::types::Color::Green,
            2usize => test::host::types::Color::DnsBlue,
            _ => unreachable!(),
        }
    }
}
impl Dialog for test::host::types::Perms {
    fn read_value(dep: u32) -> Self {
        let selections = proxy::util::dialog::read_multi_select(
            dep,
            &format!("Select flags for {}", "test:host/types@0.1.0.perms"),
            &["read".to_string(), "write".to_string(), "exec".to_string()],
        );
        let mut res = test::host::types::Perms::empty();
        for idx in selections {
            match idx as usize {
                0usize => res |= test::host::types::Perms::READ,
                1usize => res |= test::host::types::Perms::WRITE,
                2usize => res |= test::host::types::Perms::EXEC,
                _ => unreachable!(),
            }
        }
        res
    }
}
impl Dialog for test::host::types::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32) -> Self {
        let label = proxy::util::gamma::fresh(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
        );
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
impl<'a> Dialog for &'a test::host::types::Counter {
    #[allow(unused_variables)]
    fn read_value(dep: u32) -> Self {
        let label = proxy::util::gamma::fresh(
            &__ty(proxy::util::gamma::Owner::Host, "test:host/types@0.1.0.counter"),
        );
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
trait Dialog {
    fn read_value(dep: u32) -> Self;
}
impl Dialog for () {
    fn read_value(_dep: u32) -> Self {
        ()
    }
}
impl<T: Dialog> Dialog for Option<T> {
    fn read_value(dep: u32) -> Self {
        let selection = proxy::util::dialog::read_select(
            dep,
            "Select an option tag",
            &["none".to_string(), "some".to_string()],
        );
        if selection == 0 { None } else { Some(Dialog::read_value(dep + 1)) }
    }
}
impl<T: Dialog + 'static> Dialog for Vec<T> {
    fn read_value(dep: u32) -> Self {
        use std::any::TypeId;
        if TypeId::of::<T>() == TypeId::of::<u8>() {
            let hex = proxy::util::dialog::read_raw_string(
                dep,
                "Enter a string as list<u8>",
            );
            let bytes = hex.into_bytes();
            unsafe { std::mem::transmute::<Vec<u8>, Vec<T>>(bytes) }
        } else {
            let len = proxy::util::dialog::read_num(dep, "Enter the length of the list");
            (0..len).map(|_| Dialog::read_value(dep + 1)).collect()
        }
    }
}
impl<O: Dialog, E: Dialog> Dialog for Result<O, E> {
    fn read_value(dep: u32) -> Self {
        let selection = proxy::util::dialog::read_select(
            dep,
            "Select result",
            &["ok".to_string(), "err".to_string()],
        );
        if selection == 0 {
            Ok(Dialog::read_value(dep + 1))
        } else {
            Err(Dialog::read_value(dep + 1))
        }
    }
}
macro_rules! impl_dialog_primitive {
    ($($ty:ty => $read_fn:ident),* $(,)?) => {
        $(impl Dialog for $ty { fn read_value(dep : u32) -> Self { let wave =
        proxy::util::dialog:: $read_fn (dep); let ret : Value = wasm_wave::from_str(& <
        Self as ValueTyped > ::value_type(), & wave).unwrap(); ret.to_rust() } })*
    };
}
impl_dialog_primitive! {
    bool => read_bool, u8 => read_u8, u16 => read_u16, u32 => read_u32, u64 => read_u64,
    i8 => read_s8, i16 => read_s16, i32 => read_s32, i64 => read_s64, f32 => read_f32,
    f64 => read_f64, char => read_char, String => read_string,
}
macro_rules! impl_dialog_tuple {
    ($($T:ident),+) => {
        impl < $($T : Dialog),+ > Dialog for ($($T,)+) { fn read_value(dep : u32) -> Self
        { ($($T ::read_value(dep + 1),)+) } }
    };
}
impl_dialog_tuple!(T1);
impl_dialog_tuple!(T1, T2);
impl_dialog_tuple!(T1, T2, T3);
impl_dialog_tuple!(T1, T2, T3, T4);
impl_dialog_tuple!(T1, T2, T3, T4, T5);
impl_dialog_tuple!(T1, T2, T3, T4, T5, T6);
impl_dialog_tuple!(T1, T2, T3, T4, T5, T6, T7);
impl_dialog_tuple!(T1, T2, T3, T4, T5, T6, T7, T8);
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
