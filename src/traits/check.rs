//! `Relate`: applies Γ's rules to the occurrences in a value S sends (see
//! `docs/replay-labels.md`). One trait serves three modes. Two relate a value the run has, and
//! differ only in where labels come from:
//! - Check (replay): `check(&expected)` takes them from the trace's value, and requires the rest
//!   of the value to equal it;
//! - Synth (record, fuzz, dialog): `synth(sender, task)` takes them from Γ, and returns the value's
//!   trace form.
//!
//! The third makes the value the host sends from its trace form:
//! - Elab (replay, fuzz, dialog): `elab(&e, task)`, with the labels of `e`. A resource is the host
//!   side's mock or the guest's, by Γ's rule, and a stream or future end is a mock end's.
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::codegen::{ItemFlag, State};
use crate::traits::{Trait, borrow_type, fields, payload, resource};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{File, Item, ItemEnum, ItemStruct, parse_quote};

pub struct RelateTrait<'a> {
    pub state: &'a State,
}

impl RelateTrait<'_> {
    /// `elab` with the body `body`, of `e`, in the modes where the host side makes values from
    /// their trace form: replay reads the trace, and fuzz and dialog make their values in trace
    /// form first.
    fn elab(&self, body: TokenStream) -> TokenStream {
        if !self.state.mode.mocks_host() {
            return quote! {};
        }
        quote! {
            #[allow(unused_variables)]
            fn elab(e: &Value, task: Option<&str>) -> Self {
                #body
            }
        }
    }
}

impl Trait for RelateTrait<'_> {
    fn resource_trait(
        &self,
        module_path: &[String],
        item: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let own = make_path(module_path, &item.ident.to_string());
        let ty = resource::ty(wit);
        // Of an own handle, `self` is `&R`. Of a borrow, it is `&&R`, which coerces to `&R`, or
        // a reference to the borrow type.
        let id = resource::identity(self.state, module_path, &item.ident, wit, quote! { self });
        let relate = |ty_: TokenStream, borrow: bool| -> Item {
            // Elab, with the label from the trace's value, where the host side makes values.
            let elab = self.state.mode.mocks_host().then(|| {
                let handle = quote! { &e.unwrap_handle() };
                let elab = resource::elab(module_path, &item.ident, wit, borrow, handle);
                quote! {
                    #[allow(unreachable_code, unused_variables)]
                    fn elab(e: &Value, task: Option<&str>) -> Self {
                        #elab
                    }
                }
            });
            let generics = borrow.then(|| quote! { <'a> });
            // Γ applies the rule; the label comes from the trace's value `e` (Check), or from Γ.
            parse_quote! {
                impl #generics Relate for #ty_ {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
                        let handle = __gamma::relate(
                            &#ty, #id, #borrow, s, e.map(|e| e.unwrap_handle()).as_deref(),
                            task,
                        );
                        Value::make_handle(handle.into())
                    }
                    #elab
                }
            }
        };
        let borrow = borrow_type(module_path, &item.ident);
        vec![
            relate(quote! { #own }, false),
            relate(quote! { #borrow }, true),
        ]
    }
    fn struct_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let (idents, tys) = fields(item);
        if idents.is_empty() {
            let elab = self.elab(quote! { Self {} });
            return vec![parse_quote! {
                impl #impl_generics Relate for #name #ty_generics #where_clause {
                    #elab
                }
            }];
        }
        let wit_names = &wit.members;
        let elab = self.elab(quote! {
            let fields: std::collections::BTreeMap<_, _> = e.unwrap_record().collect();
            Self {
                #(#idents: <#tys as Relate>::elab(&fields[#wit_names], task)),*
            }
        });
        vec![parse_quote! {
            impl #impl_generics Relate for #name #ty_generics #where_clause {
                #elab
                const HAS: bool = false #(|| <#tys as Relate>::HAS)*;
                fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
                    if !Self::HAS {
                        return __leaf(self.to_value(), e);
                    }
                    let fields = e.map(|e| {
                        e.unwrap_record()
                            .map(|(k, v)| (k.into_owned(), v.into_owned()))
                            .collect::<std::collections::BTreeMap<_, _>>()
                    });
                    let ty = Self::value_type();
                    let fields = vec![
                        #((#wit_names, self.#idents.relate(s, task, __field(&fields, #wit_names)))),*
                    ];
                    Value::make_record(&ty, fields).unwrap()
                }
            }
        }]
    }
    fn enum_trait(&self, module_path: &[String], item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let cases = item.variants.iter().zip(&wit.members);
        let payloads = item.variants.iter().filter_map(payload);
        let elab_arms = cases.clone().map(|(variant, case)| {
            let tag = &variant.ident;
            match payload(variant) {
                None => quote! { (c, None) if c == #case => Self::#tag },
                Some(ty) => {
                    quote! { (c, Some(p)) if c == #case => Self::#tag(<#ty as Relate>::elab(&p, task)) }
                }
            }
        });
        let elab = self.elab(quote! {
            match e.unwrap_variant() {
                #(#elab_arms,)*
                (c, _) => __fail(format!("the trace has case {c}, which the type has not")),
            }
        });
        let arms = cases.map(|(variant, case)| {
            let tag = &variant.ident;
            match payload(variant) {
                None => quote! {
                    Self::#tag => {
                        __case(&ev, #case, false);
                        Value::make_variant(&ty, #case, None)
                    }
                },
                Some(_) => quote! {
                    Self::#tag(x) => {
                        let p = __case(&ev, #case, true);
                        Value::make_variant(&ty, #case, Some(x.relate(s, task, p)))
                    }
                },
            }
        });
        vec![parse_quote! {
            impl #impl_generics Relate for #name #ty_generics #where_clause {
                #elab
                const HAS: bool = false #(|| <#payloads as Relate>::HAS)*;
                #[allow(unused_variables)]
                fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
                    if !Self::HAS {
                        return __leaf(self.to_value(), e);
                    }
                    let ty = Self::value_type();
                    let ev = e.map(|e| {
                        let (case, p) = e.unwrap_variant();
                        (case.into_owned(), p.map(|p| p.into_owned()))
                    });
                    match self {
                        #(#arms),*
                    }
                    .unwrap()
                }
            }
        }]
    }
    fn flag_trait(&self, module_path: &[String], item: &ItemFlag, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.name.to_string());
        let (flags, wit_names) = (&item.flags, &wit.members);
        let elab = self.elab(quote! {
            let flags: Vec<_> = e.unwrap_flags().map(|f| f.into_owned()).collect();
            let mut res = #name::empty();
            #(
                if flags.iter().any(|flag| flag == #wit_names) {
                    res |= #name::#flags;
                }
            )*
            res
        });
        vec![parse_quote! { impl Relate for #name { #elab } }]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let file: File = parse_quote! {
            /// The side that sends a value.
            #[allow(unused_imports)]
            use __gamma::Sender;
            #[allow(dead_code)]
            fn __ty(owner: __gamma::Owner, name: &str) -> __gamma::ResourceType {
                __gamma::ResourceType { owner, name: name.to_string() }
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
                fields.as_ref().map(|fields| {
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
            fn __items(e: Option<&Value>, len: usize, items: impl Fn(&Value) -> Vec<Value>) -> Option<Vec<Value>> {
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
                    __fail(format!("{} is never made from the trace here", std::any::type_name::<Self>()))
                }
            }
            macro_rules! impl_relate_leaf {
                ($($t:ty: $unwrap:ident),*) => { $(impl Relate for $t {
                    fn elab(e: &Value, _task: Option<&str>) -> Self {
                        e.$unwrap().into()
                    }
                })* };
            }
            impl_relate_leaf!(
                bool: unwrap_bool, u8: unwrap_u8, u16: unwrap_u16, u32: unwrap_u32,
                u64: unwrap_u64, i8: unwrap_s8, i16: unwrap_s16, i32: unwrap_s32, i64: unwrap_s64,
                f32: unwrap_f32, f64: unwrap_f64, char: unwrap_char, String: unwrap_string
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
                    let items = __items(e, self.len(), |e| e.unwrap_list().map(|v| v.into_owned()).collect());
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
                        (Some(_), Some(None)) => __fail("expected none, the guest sent some".to_string()),
                        (None, Some(Some(_))) => __fail("expected some, the guest sent none".to_string()),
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
                v.unwrap_or_else(|| __fail("the trace's result has no payload".to_string())).into_owned()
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
        };
        let mut items = file.items;
        for n in 1..=8 {
            items.push(tuple_relate(n));
        }
        items
    }
}

fn tuple_relate(n: usize) -> Item {
    let tys: Vec<_> = (0..n).map(|i| format_ident!("T{i}")).collect();
    let idx: Vec<_> = (0..n).map(syn::Index::from).collect();
    let pos: Vec<TokenStream> = (0..n).map(|i| quote! { #i }).collect();
    parse_quote! {
        impl<#(#tys: Relate + ValueTyped),*> Relate for (#(#tys,)*) {
            fn elab(e: &Value, task: Option<&str>) -> Self {
                let items: Vec<_> = e.unwrap_tuple().collect();
                if items.len() != #n {
                    __fail(format!("expected {} items, the trace has {}", #n, items.len()));
                }
                (#(#tys::elab(&items[#pos], task),)*)
            }
            const HAS: bool = false #(|| #tys::HAS)*;
            fn relate(&self, s: Sender, task: Option<&str>, e: Option<&Value>) -> Value {
                if !Self::HAS {
                    return __leaf(self.to_value(), e);
                }
                let items = __items(e, #n, |e| e.unwrap_tuple().map(|v| v.into_owned()).collect());
                let vals = vec![#(self.#idx.relate(s, task, __item(&items, #pos))),*];
                Value::make_tuple(&Self::value_type(), vals).unwrap()
            }
        }
    }
}
