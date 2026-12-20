//! `Relate`: applies Γ's rules to the occurrences in a value S sends (see
//! `docs/replay-labels.md`). One trait serves three modes. Two relate a value the run has, and
//! differ only in where labels come from:
//! - Check (replay): `check(&expected)` takes them from the trace's value, and requires the rest
//!   of the value to equal it;
//! - Synth (record, fuzz, dialog): `synth(sender)` takes them from Γ, and returns the value's
//!   trace form.
//!
//! The third makes the value the host sends from its trace form:
//! - Elab (replay, fuzz, dialog): `elab(&e)`, with the labels of `e`. A resource is the host
//!   side's mock or the guest's, by Γ's rule, and a stream or future end is a mock end's.
use crate::Mode;
use crate::codegen::State;
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{File, Item, ItemEnum, ItemStruct, parse_quote};

pub struct RelateTrait<'a> {
    pub state: &'a State,
}

impl RelateTrait<'_> {
    /// Whether the host side makes values from their trace form: replay reads the trace, and
    /// fuzz and dialog make their values in trace form first.
    fn elaborates(&self) -> bool {
        match self.state.mode {
            Mode::Replay | Mode::Fuzz | Mode::Dialog => true,
            Mode::Record => false,
        }
    }
    /// `elab` with the body `body`, of `e`, in the modes that elaborate.
    fn elab(&self, body: TokenStream) -> TokenStream {
        match self.elaborates() {
            true => quote! {
                #[allow(unused_variables)]
                fn elab(e: &Value) -> Self {
                    #body
                }
            },
            false => quote! {},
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
        let path = make_path(module_path, &item.ident.to_string());
        let ty = resource::ty(wit);
        let in_import = module_path[0] != "exports";
        let own_id = resource::identity(self.state, module_path, &item.ident, wit, quote! { self });
        // Γ applies the rule; the label comes from the trace's value `e` (Check), or from Γ.
        let relate = |id: &TokenStream, borrow: bool| {
            quote! {
                let handle = __gamma::relate(
                    &#ty, #id, #borrow, s, e.map(|e| e.unwrap_handle()).as_deref(),
                    __scope().as_deref(),
                );
                Value::make_handle(handle.into())
            }
        };
        let (relate_own, relate_borrow) = (relate(&own_id, false), relate(&own_id, true));
        // Elab, with the label from the trace's value, where the host side makes values.
        let elab = |borrow: bool| match self.elaborates() {
            true => {
                let elab = resource::elab(
                    module_path,
                    &item.ident,
                    wit,
                    borrow,
                    quote! { &e.unwrap_handle() },
                );
                quote! {
                    #[allow(unreachable_code, unused_variables)]
                    fn elab(e: &Value) -> Self {
                        #elab
                    }
                }
            }
            false => quote! {},
        };
        let (elab_own, elab_borrow) = (elab(false), elab(true));
        let mut res: Vec<Item> = vec![parse_quote! {
            impl Relate for #path {
                const HAS: bool = true;
                fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                    #relate_own
                }
                #elab_own
            }
        }];
        if in_import {
            // `self` is `&&R`, which coerces to `&R`.
            let id = resource::identity(self.state, module_path, &item.ident, wit, quote! { self });
            let relate_borrow = relate(&id, true);
            res.push(parse_quote! {
                impl<'a> Relate for &'a #path {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        #relate_borrow
                    }
                    #elab_borrow
                }
            });
        } else {
            let borrow = make_path(module_path, &format!("{}Borrow<'a>", item.ident));
            res.push(parse_quote! {
                impl<'a> Relate for #borrow {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        #relate_borrow
                    }
                    #elab_borrow
                }
            });
        }
        res
    }
    fn struct_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let syn::Fields::Named(fields) = &item.fields else {
            let elab = self.elab(quote! { Self {} });
            return vec![parse_quote! {
                impl #impl_generics Relate for #name #ty_generics #where_clause {
                    #elab
                }
            }];
        };
        let idents: Vec<_> = fields
            .named
            .iter()
            .map(|f| f.ident.clone().unwrap())
            .collect();
        let tys: Vec<_> = fields.named.iter().map(|f| &f.ty).collect();
        let wit_names = &wit.members;
        let elab = self.elab(quote! {
            let fields: std::collections::BTreeMap<_, _> = e.unwrap_record().collect();
            Self {
                #(#idents: <#tys as Relate>::elab(&fields[#wit_names])),*
            }
        });
        vec![parse_quote! {
            impl #impl_generics Relate for #name #ty_generics #where_clause {
                #elab
                const HAS: bool = false #(|| <#tys as Relate>::HAS)*;
                fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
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
                        #((#wit_names, self.#idents.relate(s, __field(&fields, #wit_names)))),*
                    ];
                    Value::make_record(&ty, fields).unwrap()
                }
            }
        }]
    }
    fn enum_trait(&self, module_path: &[String], item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let mut payloads = Vec::new();
        let elab_arms = item.variants.iter().zip(&wit.members).map(|(variant, case)| {
            let tag = &variant.ident;
            match &variant.fields {
                syn::Fields::Unit => quote! { (c, None) if c == #case => Self::#tag },
                syn::Fields::Unnamed(f) => {
                    let ty = &f.unnamed.first().unwrap().ty;
                    quote! { (c, Some(p)) if c == #case => Self::#tag(<#ty as Relate>::elab(&p)) }
                }
                syn::Fields::Named(_) => unreachable!(),
            }
        });
        let elab = self.elab(quote! {
            match e.unwrap_variant() {
                #(#elab_arms,)*
                (c, _) => __fail(format!("the trace has case {c}, which the type has not")),
            }
        });
        let arms: Vec<_> = item
            .variants
            .iter()
            .zip(&wit.members)
            .map(|(variant, case)| {
                let tag = &variant.ident;
                match &variant.fields {
                    syn::Fields::Unit => quote! {
                        Self::#tag => {
                            __case(&ev, #case, false);
                            Value::make_variant(&ty, #case, None)
                        }
                    },
                    syn::Fields::Unnamed(f) => {
                        payloads.push(&f.unnamed.first().unwrap().ty);
                        quote! {
                            Self::#tag(x) => {
                                let p = __case(&ev, #case, true);
                                Value::make_variant(&ty, #case, Some(x.relate(s, p)))
                            }
                        }
                    }
                    syn::Fields::Named(_) => unreachable!(),
                }
            })
            .collect();
        vec![parse_quote! {
            impl #impl_generics Relate for #name #ty_generics #where_clause {
                #elab
                const HAS: bool = false #(|| <#payloads as Relate>::HAS)*;
                #[allow(unused_variables)]
                fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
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
    fn flag_trait(
        &self,
        module_path: &[String],
        item: &crate::codegen::ItemFlag,
        wit: &WitType,
    ) -> Vec<Item> {
        let name = make_path(module_path, &item.name.to_string());
        let set_flags = item.flags.iter().zip(&wit.members).map(|(f, wit_name)| {
            quote! {
                if flags.iter().any(|flag| flag == #wit_name) {
                    res |= #name::#f;
                }
            }
        });
        let elab = self.elab(quote! {
            let flags: Vec<_> = e.unwrap_flags().map(|f| f.into_owned()).collect();
            let mut res = #name::empty();
            #(#set_flags)*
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
                /// Elab: the host sends the trace's value `e`; makes it.
                #[allow(dead_code, unused_variables)]
                fn elab(e: &Value) -> Self
                where
                    Self: Sized,
                {
                    __fail(format!("{} is never made from the trace here", std::any::type_name::<Self>()))
                }
            }
            macro_rules! impl_relate_leaf {
                ($($t:ty: $unwrap:ident),*) => { $(impl Relate for $t {
                    fn elab(e: &Value) -> Self {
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
                fn elab(e: &Value) -> Self {
                    e.unwrap_list().map(|v| T::elab(&v)).collect()
                }
                const HAS: bool = T::HAS;
                fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                    if !Self::HAS {
                        return __leaf(self.to_value(), e);
                    }
                    let items = __items(e, self.len(), |e| e.unwrap_list().map(|v| v.into_owned()).collect());
                    let vals: Vec<Value> = self
                        .iter()
                        .enumerate()
                        .map(|(i, x)| x.relate(s, __item(&items, i)))
                        .collect();
                    Value::make_list(&Self::value_type(), vals).unwrap()
                }
            }
            impl<T: Relate + ValueTyped> Relate for Option<T> {
                fn elab(e: &Value) -> Self {
                    e.unwrap_option().map(|v| T::elab(&v))
                }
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
                fn elab(e: &Value) -> Self {
                    match e.unwrap_result() {
                        Ok(v) => Ok(T::elab(&__payload(v))),
                        Err(v) => Err(U::elab(&__payload(v))),
                    }
                }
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
                fn elab(e: &Value) -> Self {
                    match e.unwrap_result() {
                        Ok(_) => Ok(()),
                        Err(v) => Err(U::elab(&__payload(v))),
                    }
                }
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
                fn elab(e: &Value) -> Self {
                    match e.unwrap_result() {
                        Ok(v) => Ok(T::elab(&__payload(v))),
                        Err(_) => Err(()),
                    }
                }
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
            impl Relate for Result<(), ()> {
                fn elab(e: &Value) -> Self {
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
            fn elab(e: &Value) -> Self {
                let items: Vec<_> = e.unwrap_tuple().collect();
                if items.len() != #n {
                    __fail(format!("expected {} items, the trace has {}", #n, items.len()));
                }
                (#(#tys::elab(&items[#pos]),)*)
            }
            const HAS: bool = false #(|| #tys::HAS)*;
            fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                if !Self::HAS {
                    return __leaf(self.to_value(), e);
                }
                let items = __items(e, #n, |e| e.unwrap_tuple().map(|v| v.into_owned()).collect());
                let vals = vec![#(self.#idx.relate(s, __item(&items, #pos))),*];
                Value::make_tuple(&Self::value_type(), vals).unwrap()
            }
        }
    }
}
