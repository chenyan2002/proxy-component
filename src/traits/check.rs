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
                let label = e.unwrap_handle();
                let (is_borrow, label) = match label.strip_prefix("borrow-") {
                    Some(label) => (true, label.to_string()),
                    None => (false, label.to_string()),
                };
                if is_borrow != borrow {
                    let kind = |b| if b { "a borrow" } else { "an own handle" };
                    __fail(format!("the trace has {} #{label}, where the guest has {}", kind(is_borrow), kind(borrow)));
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
        items.extend(self.async_defs());
        items
    }
}

impl RelateTrait<'_> {
    /// `Relate` for streams, futures and error-contexts. Γ labels a stream or future like a
    /// resource (see `docs/replay-labels.md`), at a type of its own, `stream` or `future`, whose
    /// owner made it: its readable end, the only one WIT passes, is bound when it crosses, in
    /// the value that hands it out. Each end the generated components keep, of a stream or
    /// future that crosses, is a job's, which applies the rules to its copies, and consumes the
    /// label when it's done. An error-context is a leaf, as it has no lines.
    fn async_defs(&self) -> Vec<Item> {
        let mut items: Vec<Item> = Vec::new();
        if self.state.has_streams || self.state.has_futures {
            let file: File = parse_quote! {
                thread_local! {
                    // The labels of the ends this component keeps, by handle, between the two
                    // places that need one as its stream or future crosses: where the value is
                    // related (see `Relate`), and where its job takes the end. The first leaves
                    // the label for the second, which takes it, before the handle can be reused.
                    static END_LABELS: std::cell::RefCell<std::collections::HashMap<u32, String>> =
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
                    let label = end_label(handle, || {
                        let ty = __end_ty(kind, s);
                        let label = expected.clone().unwrap_or_else(|| proxy::util::gamma::fresh(&ty));
                        proxy::util::gamma::bind(&label, &ty, handle, false);
                        label
                    });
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
            };
            items.extend(file.items);
        }
        if self.state.has_streams {
            items.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::StreamReader<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        __relate_end("stream", self.handle(), s, e)
                    }
                }
            });
        }
        if self.state.has_futures {
            items.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::FutureReader<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, e: Option<&Value>) -> Value {
                        __relate_end("future", self.handle(), s, e)
                    }
                }
            });
        }
        items.push(parse_quote! {
            // Its message isn't part of the trace, and nothing refers to it later.
            impl Relate for wit_bindgen::rt::async_support::ErrorContext {
                const HAS: bool = true;
                fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
                    __leaf(Value::make_handle("error-context".into()), e)
                }
            }
        });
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
