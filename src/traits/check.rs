//! `Relate`: applies Γ's rules to the occurrences in a value S sends (see
//! `docs/replay-labels.md`). One trait serves two modes, which differ only in where labels come
//! from:
//! - Check (replay): `check(&expected)` takes them from the trace's value, and requires the rest
//!   of the value to equal it;
//! - Synth (record, fuzz, dialog): `synth(sender)` takes them from Γ, and returns the value's
//!   trace form.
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

impl Trait for RelateTrait<'_> {
    fn resource_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item> {
        let path = make_path(module_path, &item.ident.to_string());
        let ty = resource::ty(wit);
        let in_import = module_path[0] != "exports";
        let own_id = resource::identity(self.state, module_path, &item.ident, wit, quote! { self });
        let mut res: Vec<Item> = vec![parse_quote! {
            impl Relate for #path {
                const HAS: bool = true;
                fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                    __relate_resource(&#ty, #own_id, false, s, e)
                }
            }
        }];
        if in_import {
            // `self` is `&&R`, which coerces to `&R`.
            let id = resource::identity(self.state, module_path, &item.ident, wit, quote! { self });
            res.push(parse_quote! {
                impl<'a> Relate for &'a #path {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        __relate_resource(&#ty, #id, true, s, e)
                    }
                }
            });
        } else {
            let borrow = make_path(module_path, &format!("{}Borrow<'a>", item.ident));
            res.push(parse_quote! {
                impl<'a> Relate for #borrow {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        __relate_resource(&#ty, #own_id, true, s, e)
                    }
                }
            });
        }
        res
    }
    fn struct_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let syn::Fields::Named(fields) = &item.fields else {
            return vec![parse_quote! {
                impl #impl_generics Relate for #name #ty_generics #where_clause {}
            }];
        };
        let idents: Vec<_> = fields.named.iter().map(|f| f.ident.clone().unwrap()).collect();
        let tys: Vec<_> = fields.named.iter().map(|f| &f.ty).collect();
        let wit_names = &wit.members;
        vec![parse_quote! {
            impl #impl_generics Relate for #name #ty_generics #where_clause {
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
        _wit: &WitType,
    ) -> Vec<Item> {
        let name = make_path(module_path, &item.name.to_string());
        vec![parse_quote! { impl Relate for #name {} }]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let file: File = parse_quote! {
            /// The side that sends a value.
            #[allow(dead_code)]
            #[derive(Clone, Copy, PartialEq, Eq, Debug)]
            enum Sender {
                Guest,
                Host,
            }
            #[allow(dead_code)]
            fn __ty(owner: proxy::util::gamma::Owner, name: &str) -> proxy::util::gamma::ResourceType {
                proxy::util::gamma::ResourceType { owner, name: name.to_string() }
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
                let label = if borrow {
                    format!("borrow-{label}")
                } else {
                    label.to_string()
                };
                Value::make_handle(label.into())
            }
            /// The label of a handle value in the trace, which must be own or a borrow.
            #[allow(dead_code)]
            fn __label(e: &Value, borrow: bool) -> String {
                let (is_borrow, label) = __split_borrow(&e.unwrap_handle());
                if is_borrow != borrow {
                    let kind = |b| if b { "a borrow" } else { "an own handle" };
                    __fail(format!("the trace has {} #{label}, where the guest has {}", kind(is_borrow), kind(borrow)));
                }
                label
            }
            thread_local! {
                /// The labels of the guest resources Elab moved into the current export call, by
                /// identity (fuzz, dialog). Move consumed their bindings, so printing the call
                /// can't find them in Γ.
                static MOVED: std::cell::RefCell<Vec<(proxy::util::gamma::ResourceType, u32, String)>> =
                    const { std::cell::RefCell::new(Vec::new()) };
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
            fn __show_resource(ty: &proxy::util::gamma::ResourceType, id: u32, borrow: bool) -> Value {
                let label = proxy::util::gamma::label_of(ty, id).or_else(|| {
                    MOVED.with_borrow(|moved| {
                        moved
                            .iter()
                            .find(|(t, i, _)| t.owner == ty.owner && t.name == ty.name && *i == id)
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
                    (ty.owner, s),
                    (Owner::Host, Sender::Host) | (Owner::Guest, Sender::Guest)
                );
                let label = match e {
                    Some(e) => __label(e, borrow),
                    None if owner_sends => proxy::util::gamma::fresh(ty),
                    None => proxy::util::gamma::label_of(ty, id).unwrap_or_else(|| {
                        __fail(format!("the guest sent a {} that has no label", ty.name))
                    }),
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
                    // Bind
                    (true, false) => proxy::util::gamma::bind(&label, ty, id, false),
                    // Lend
                    (true, true) if s == Sender::Host => proxy::util::gamma::bind(&label, ty, id, true),
                    (true, true) => __fail(format!("the guest lends its own #{label}, which WIT can't express")),
                    // Move
                    (false, false) => check(proxy::util::gamma::consume(&label, ty)),
                    // Borrow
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
            }
            macro_rules! impl_relate_leaf {
                ($($t:ty),*) => { $(impl Relate for $t {})* };
            }
            impl_relate_leaf!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String);
            impl<'a> Relate for &'a str {}
            impl<T: Relate + ValueTyped> Relate for Vec<T> {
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
