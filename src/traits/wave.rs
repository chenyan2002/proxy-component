use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::codegen::{ItemFlag, State};
use crate::traits::{Trait, borrow_type, fields, payload};
use quote::quote;
use syn::{Item, ItemEnum, ItemStruct, parse_quote};

pub struct WaveTrait<'a> {
    pub state: &'a State,
}

impl Trait for WaveTrait<'_> {
    fn resource_trait(
        &self,
        module_path: &[String],
        resource: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let own = make_path(module_path, &resource.ident.to_string());
        let borrow = borrow_type(module_path, &resource.ident);
        let wit_name = &wit.name;
        vec![
            parse_quote! {
                impl ValueTyped for #own {
                    fn value_type() -> Type {
                        Type::handle(#wit_name)
                    }
                }
            },
            parse_quote! {
                impl<'a> ValueTyped for #borrow {
                    fn value_type() -> Type {
                        Type::handle(#wit_name)
                    }
                }
            },
            // Only for the bounds of containers and of `Relate`: a resource's trace form comes
            // from Γ's rules, through `Relate`, never from `ToValue`.
            parse_quote! {
                impl ToValue for #own {
                    fn to_value(&self) -> Value {
                        unreachable!("a resource's trace form comes from Γ's rules")
                    }
                }
            },
            parse_quote! {
                impl<'a> ToValue for #borrow {
                    fn to_value(&self) -> Value {
                        unreachable!("a resource's trace form comes from Γ's rules")
                    }
                }
            },
        ]
    }
    fn struct_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let wit_names = &wit.members;
        let (field_names, tys) = fields(item);
        vec![
            parse_quote! {
                impl #impl_generics ValueTyped for #name #ty_generics #where_clause {
                    #[allow(unused_imports)]
                    fn value_type() -> Type {
                        let fields = vec![
                            #((#wit_names, <#tys as ValueTyped>::value_type())),*
                        ];
                        Type::record(fields).unwrap()
                    }
                }
            },
            parse_quote! {
                impl #impl_generics ToValue for #name #ty_generics #where_clause {
                    fn to_value(&self) -> Value {
                        let ty = #name::value_type();
                        let fields = vec![
                            #((#wit_names, self.#field_names.to_value())),*
                        ];
                        Value::make_record(&ty, fields).unwrap()
                    }
                }
            },
        ]
    }
    fn enum_trait(&self, module_path: &[String], item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
        let cases = item.variants.iter().zip(&wit.members);
        let types = cases.clone().map(|(case, wit_name)| match payload(case) {
            None => quote! { (#wit_name, None) },
            Some(ty) => quote! { (#wit_name, Some(<#ty as ValueTyped>::value_type())) },
        });
        let arms = cases.map(|(case, wit_name)| {
            let tag = &case.ident;
            match payload(case) {
                None => quote! { Self::#tag => Value::make_variant(&ty, #wit_name, None) },
                Some(_) => {
                    quote! { Self::#tag(e) => Value::make_variant(&ty, #wit_name, Some(e.to_value())) }
                }
            }
        });
        vec![
            parse_quote! {
                impl #impl_generics ValueTyped for #name #ty_generics #where_clause {
                    #[allow(unused_imports)]
                    fn value_type() -> Type {
                        let cases = vec![#(#types),*];
                        Type::variant(cases).unwrap()
                    }
                }
            },
            parse_quote! {
                impl #impl_generics ToValue for #name #ty_generics #where_clause {
                    fn to_value(&self) -> Value {
                        let ty = #name::value_type();
                        match self {
                            #(#arms),*
                        }.unwrap()
                    }
                }
            },
        ]
    }
    fn flag_trait(&self, module_path: &[String], item: &ItemFlag, wit: &WitType) -> Vec<Item> {
        let name = make_path(module_path, &item.name.to_string());
        let (flags, wit_names) = (&item.flags, &wit.members);
        vec![
            parse_quote! {
                impl ValueTyped for #name {
                    fn value_type() -> Type {
                        Type::flags(vec![#(#wit_names),*]).unwrap()
                    }
                }
            },
            parse_quote! {
                impl ToValue for #name {
                    fn to_value(&self) -> Value {
                        let ty = Self::value_type();
                        let mut flags = Vec::new();
                        #(
                            if *self & Self::#flags != Self::empty() {
                                flags.push(#wit_names);
                            }
                        )*
                        Value::make_flags(&ty, flags).unwrap()
                    }
                }
            },
        ]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let mocked_resource = if self.state.mode.mocks_host() {
            quote! {
                use std::cell::RefCell;
                /// The resources the host side lends in the arguments Elab makes, each with
                /// the task whose arguments it is in, until the call returned.
                #[allow(dead_code)]
                struct ScopedAlloc {
                    ptrs: Vec<(Option<String>, *mut u8, fn(*mut u8))>,
                }
                thread_local! {
                    static SCOPED_ALLOC: RefCell<ScopedAlloc> = RefCell::new(ScopedAlloc::new());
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
          use wasm_wave::{wasm::WasmValue, value::{Value, Type, convert::{ToValue, ValueTyped}}};
          #mocked_resource
        };
        ast.items
    }
}
