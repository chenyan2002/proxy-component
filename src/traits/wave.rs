use crate::Mode;
use crate::codegen::State;
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use quote::quote;
use syn::{Item, ItemEnum, ItemStruct, parse_quote};

pub struct WaveTrait<'a> {
    pub state: &'a State,
}

impl WaveTrait<'_> {
    /// Whether the generated components mock host resources, rather than forward to the host.
    /// The matches list every mode, so that a new mode has to choose.
    fn mocks_host(&self) -> bool {
        match self.state.mode {
            Mode::Replay | Mode::Fuzz | Mode::Dialog => true,
            Mode::Record => false,
        }
    }
    /// Whether values are elaborated from WAVE: replay reads the trace, and fuzz and dialog
    /// make their values in trace form first.
    fn parses_values(&self) -> bool {
        match self.state.mode {
            Mode::Replay | Mode::Fuzz | Mode::Dialog => true,
            Mode::Record => false,
        }
    }
}

impl Trait for WaveTrait<'_> {
    fn resource_trait(
        &self,
        module_path: &[String],
        resource: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let resource_path = make_path(module_path, &resource.ident.to_string());
        let wit_name = &wit.name;
        let in_import = module_path[0] != "exports";
        let borrow_path: syn::Type = if in_import {
            parse_quote! { &'a #resource_path }
        } else {
            let path = make_path(module_path, &format!("{}Borrow<'a>", resource.ident));
            parse_quote! { #path }
        };
        res.push(parse_quote! {
            impl ValueTyped for #resource_path {
                fn value_type() -> Type {
                    Type::handle(#wit_name)
                }
            }
        });
        res.push(parse_quote! {
            impl<'a> ValueTyped for #borrow_path {
                fn value_type() -> Type {
                    Type::handle(#wit_name)
                }
            }
        });
        // Only for the bounds of containers and of `Relate`: a resource's trace form comes from
        // Γ's rules, through `Relate` or `ToRust`, never from `ToValue`.
        res.push(parse_quote! {
            impl ToValue for #resource_path {
                fn to_value(&self) -> Value {
                    unreachable!("a resource's trace form comes from Γ's rules")
                }
            }
        });
        res.push(parse_quote! {
            impl<'a> ToValue for #borrow_path {
                fn to_value(&self) -> Value {
                    unreachable!("a resource's trace form comes from Γ's rules")
                }
            }
        });
        if self.parses_values() && self.mocks_host() {
            // Elab, with the label from the trace's value.
            let own = resource::elab(
                module_path,
                &resource.ident,
                wit,
                false,
                quote! { &self.unwrap_handle() },
            );
            let borrow = resource::elab(
                module_path,
                &resource.ident,
                wit,
                true,
                quote! { &self.unwrap_handle() },
            );
            res.push(parse_quote! {
                impl ToRust<#resource_path> for Value {
                    fn to_rust(&self) -> #resource_path {
                        #own
                    }
                }
            });
            res.push(parse_quote! {
                impl<'a> ToRust<#borrow_path> for Value {
                    #[allow(unreachable_code, unused_variables)]
                    fn to_rust(&self) -> #borrow_path {
                        #borrow
                    }
                }
            });
        }
        res
    }
    fn struct_trait(
        &self,
        module_path: &[String],
        struct_item: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let struct_name = make_path(module_path, &struct_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = struct_item.generics.split_for_impl();
        let wit_names = &wit.members;
        let (field_names, tys) = match &struct_item.fields {
            syn::Fields::Unit => (Vec::new(), Vec::new()),
            syn::Fields::Named(fields) => {
                let field_names: Vec<_> = fields
                    .named
                    .iter()
                    .map(|f| f.ident.clone().unwrap())
                    .collect();
                let field_tys = fields.named.iter().map(|f| &f.ty).collect();
                (field_names, field_tys)
            }
            syn::Fields::Unnamed(_) => unreachable!(),
        };
        res.push(parse_quote! {
            impl #impl_generics ValueTyped for #struct_name #ty_generics #where_clause {
                #[allow(unused_imports)]
                fn value_type() -> Type {
                    let fields = vec![
                        #((#wit_names, <#tys as ValueTyped>::value_type())),*
                    ];
                    Type::record(fields).unwrap()
                }
            }
        });
        {
            res.push(parse_quote! {
            impl #impl_generics ToValue for #struct_name #ty_generics #where_clause {
                fn to_value(&self) -> Value {
                    let ty = #struct_name::value_type();
                    let fields = vec![
                        #((#wit_names, self.#field_names.to_value())),*
                    ];
                    Value::make_record(&ty, fields).unwrap()
                }
            }
            });
        }
        if self.parses_values() {
            res.push(parse_quote! {
            impl #impl_generics ToRust<#struct_name #ty_generics> for Value #where_clause {
                fn to_rust(&self) -> #struct_name #ty_generics {
                    let fields: std::collections::BTreeMap<_, _> = self.unwrap_record().collect();
                    #struct_name {
                        #(#field_names: fields[#wit_names].to_rust()),*
                    }
                }
            }
            });
        }
        res
    }
    fn enum_trait(&self, module_path: &[String], enum_item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let mut res = Vec::new();
        let enum_name = make_path(module_path, &enum_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = enum_item.generics.split_for_impl();
        let cases = enum_item
            .variants
            .iter()
            .zip(&wit.members)
            .map(|(variant, wit_name)| match &variant.fields {
                syn::Fields::Unit => quote! { (#wit_name, None) },
                syn::Fields::Unnamed(f) => {
                    assert!(f.unnamed.len() == 1);
                    let ty = &f.unnamed.first().unwrap().ty;
                    quote! { (#wit_name, Some(<#ty as ValueTyped>::value_type())) }
                }
                syn::Fields::Named(_) => unreachable!(),
            });
        res.push(parse_quote! {
            impl #impl_generics ValueTyped for #enum_name #ty_generics #where_clause {
                #[allow(unused_imports)]
                fn value_type() -> Type {
                    let cases = vec![#(#cases),*];
                    Type::variant(cases).unwrap()
                }
            }
        });
        {
            let arms = enum_item.variants.iter().zip(&wit.members).map(|(variant, wit_name)| {
                let tag = &variant.ident;
                match &variant.fields {
                    syn::Fields::Unit => quote! { Self::#tag => Value::make_variant(&ty, #wit_name, None) },
                    syn::Fields::Unnamed(_) => {
                        quote! { Self::#tag(e) => Value::make_variant(&ty, #wit_name, Some(e.to_value())) }
                    }
                    syn::Fields::Named(_) => unreachable!(),
                }
            });
            res.push(parse_quote! {
            impl #impl_generics ToValue for #enum_name #ty_generics #where_clause {
                fn to_value(&self) -> Value {
                    let ty = #enum_name::value_type();
                    match self {
                        #(#arms),*
                    }.unwrap()
                }
            }
            });
        }
        if self.parses_values() {
            let arms = enum_item.variants.iter().zip(&wit.members).map(|(variant, wit_name)| {
                let tag = &variant.ident;
                match &variant.fields {
                    syn::Fields::Unit => quote! {
                        (ref case, None) if case == #wit_name => #enum_name::#tag
                    },
                    syn::Fields::Unnamed(_) => quote! {
                        (ref case, Some(val)) if case == #wit_name => #enum_name::#tag(val.to_rust())
                    },
                    syn::Fields::Named(_) => unreachable!(),
                }
            });
            res.push(parse_quote! {
            impl #impl_generics ToRust<#enum_name #ty_generics> for Value #where_clause {
                fn to_rust(&self) -> #enum_name #ty_generics {
                    match self.unwrap_variant() {
                        #(#arms),*,
                        _ => unreachable!(),
                    }
                }
            }
            });
        }
        res
    }
    fn flag_trait(
        &self,
        module_path: &[String],
        item: &crate::codegen::ItemFlag,
        wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let flag_path = make_path(module_path, &item.name.to_string());
        let wit_flags = &wit.members;
        res.push(parse_quote! {
            impl ValueTyped for #flag_path {
                fn value_type() -> Type {
                    Type::flags(vec![#(#wit_flags),*]).unwrap()
                }
            }
        });
        {
            let check_flags = item.flags.iter().zip(&wit.members).map(|(f, wit_name)| {
                quote! {
                    if *self & Self::#f != Self::empty() {
                        flags.push(#wit_name);
                    }
                }
            });
            res.push(parse_quote! {
            impl ToValue for #flag_path {
                fn to_value(&self) -> Value {
                    let ty = Self::value_type();
                    let mut flags = Vec::new();
                    #(#check_flags)*
                    Value::make_flags(&ty, flags).unwrap()
                }
            }
            });
        }
        if self.parses_values() {
            let set_flags = item.flags.iter().zip(&wit.members).map(|(f, wit_name)| {
                quote! {
                    if flags.iter().any(|flag| flag == #wit_name) {
                        res |= #flag_path::#f;
                    }
                }
            });
            res.push(parse_quote! {
            impl ToRust<#flag_path> for Value {
                fn to_rust(&self) -> #flag_path {
                    let flags: Vec<_> = self.unwrap_flags().map(|f| f.into_owned()).collect();
                    let mut res = #flag_path::empty();
                    #(#set_flags)*
                    res
                }
            }
            });
        }
        res
    }
    fn trait_defs(&self) -> Vec<Item> {
        let mocked_resource = if self.mocks_host() {
            quote! {
                use std::{alloc::Layout, cell::RefCell};
                // Used to store borrowed resources when calling proxy::conversion during ToRust
                // trait, for the task whose arguments they are in (`__scope`)
                #[allow(dead_code)]
                struct ScopedAlloc {
                    ptrs: Vec<(Option<String>, *mut u8, Layout, fn(*mut u8))>,
                }
                thread_local! {
                    static SCOPED_ALLOC: RefCell<ScopedAlloc> = RefCell::new(ScopedAlloc::new());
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
                        self.ptrs.push((
                            __scope(),
                            ptr as *mut u8,
                            Layout::new::<T>(),
                            drop_ptr::<T>,
                        ));
                        unsafe { &*ptr }
                    }
                    fn clear(&mut self) {
                        for (_, ptr, _layout, drop_fn) in self.ptrs.drain(..) {
                            drop_fn(ptr);
                        }
                    }
                    /// Drops what was stored for `task`.
                    fn clear_scope(&mut self, task: &str) {
                        let (ended, live) = std::mem::take(&mut self.ptrs)
                            .into_iter()
                            .partition(|(scope, ..)| scope.as_deref() == Some(task));
                        self.ptrs = live;
                        let ended: Vec<_> = ended;
                        for (_, ptr, _layout, drop_fn) in ended {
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
                    static LAST_MOCK_ID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
                }
                #[allow(dead_code)]
                impl MockedResource {
                    fn new() -> Self {
                        let id = LAST_MOCK_ID.with(|last| {
                            last.set(last.get() + 1);
                            last.get()
                        });
                        Self { id }
                    }
                }
                // A constructor's result in the imports component, whose type is the mock: its
                // type, for parsing the trace's value.
                impl ValueTyped for MockedResource {
                    fn value_type() -> Type {
                        Type::handle("mocked-resource")
                    }
                }
            }
        } else {
            quote! {}
        };
        let ast: syn::File = parse_quote! {
          #[allow(unused_imports)]
          use wasm_wave::{wasm::WasmValue, value::{Value, Type, convert::{ToRust, ToValue, ValueTyped}}};
          #mocked_resource
        };
        ast.items
    }
}
