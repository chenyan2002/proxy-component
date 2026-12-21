//! `Dialog`: the user's values for what the host sends, in trace form (see
//! `docs/replay-labels.md`). Labels are chosen among Γ's `choices`, without changing Γ: a host
//! resource gets a fresh label, and the user picks a guest resource among the live labels the
//! call hasn't used. The call then elaborates the values with `Relate::elab`, as replay does.
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use gamma::Rule;
use quote::{format_ident, quote};
use syn::{Item, ItemEnum, ItemStruct, parse_quote};

pub struct DialogTrait;

impl Trait for DialogTrait {
    fn resource_trait(
        &self,
        module_path: &[String],
        resource: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let resource_path = make_path(module_path, &resource.ident.to_string());
        let ty = resource::ty(wit);
        let wit_name = &wit.name;
        let in_import = module_path[0] != "exports";
        let read_label = |borrow: bool| {
            let choices = quote! { proxy::util::gamma::choices(&#ty, #borrow, used) };
            match resource::host_rule(wit, borrow) {
                // Γ's one choice, a fresh label.
                Rule::Bind | Rule::Lend => {
                    quote! { Some(Value::make_handle(#choices.remove(0).into())) }
                }
                Rule::Move | Rule::Borrow => quote! { __select(dep, used, #choices, #wit_name) },
            }
        };
        let own = read_label(false);
        let mut res: Vec<Item> = vec![parse_quote! {
            impl Dialog for #resource_path {
                #[allow(unused_variables)]
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    #own
                }
            }
        }];
        if in_import {
            let borrow = read_label(true);
            res.push(parse_quote! {
                impl<'a> Dialog for &'a #resource_path {
                    #[allow(unused_variables)]
                    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                        #borrow
                    }
                }
            });
        } else {
            // The host doesn't return borrows.
            let borrow_path = make_path(module_path, &format!("{}Borrow<'a>", resource.ident));
            res.push(parse_quote! {
                impl<'a> Dialog for #borrow_path {
                    fn read_value(_dep: u32, _used: &mut Vec<String>) -> Option<Value> {
                        unreachable!()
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
        let struct_name = make_path(module_path, &struct_item.ident.to_string());
        let struct_wit_name = &wit.qualified_name;
        let field_wit_names = &wit.members;
        let field_wit_tys = &wit.field_types;
        let (impl_generics, ty_generics, where_clause) = struct_item.generics.split_for_impl();
        let tys: Vec<_> = match &struct_item.fields {
            syn::Fields::Named(fields) => fields.named.iter().map(|f| &f.ty).collect(),
            syn::Fields::Unit => Vec::new(),
            syn::Fields::Unnamed(_) => unreachable!(),
        };
        vec![parse_quote! {
            impl #impl_generics Dialog for #struct_name #ty_generics #where_clause {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    proxy::util::dialog::print(dep, &format!("provide value for struct {}", #struct_wit_name));
                    let mut fields = Vec::new();
                    #(
                        proxy::util::dialog::print(dep + 1, &format!("provide value for field {}: {}", #field_wit_names, #field_wit_tys));
                        fields.push((#field_wit_names, <#tys as Dialog>::read_value(dep + 1, used)?));
                    )*
                    Some(Value::make_record(&Self::value_type(), fields).unwrap())
                }
            }
        }]
    }
    fn enum_trait(&self, module_path: &[String], enum_item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let enum_name = make_path(module_path, &enum_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = enum_item.generics.split_for_impl();
        let cases = &wit.members;
        let arms =
            enum_item
                .variants
                .iter()
                .enumerate()
                .map(|(idx, variant)| match &variant.fields {
                    syn::Fields::Unit => quote! { #idx => None },
                    syn::Fields::Unnamed(f) => {
                        let ty = &f.unnamed.first().unwrap().ty;
                        quote! { #idx => Some(<#ty as Dialog>::read_value(dep + 1, used)?) }
                    }
                    syn::Fields::Named(_) => unreachable!(),
                });
        let enum_wit_name = &wit.qualified_name;
        vec![parse_quote! {
            impl #impl_generics Dialog for #enum_name #ty_generics #where_clause {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    let cases = [#(#cases),*];
                    let names: Vec<String> = cases.iter().map(|c| c.to_string()).collect();
                    let idx = proxy::util::dialog::read_select(dep, &format!("Select a variant for {}", #enum_wit_name), &names) as usize;
                    let payload = match idx {
                        #(#arms,)*
                        _ => unreachable!(),
                    };
                    Some(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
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
        let flag_path = make_path(module_path, &item.name.to_string());
        let flag_wit_name = &wit.qualified_name;
        let names = &wit.members;
        vec![parse_quote! {
            impl Dialog for #flag_path {
                fn read_value(dep: u32, _used: &mut Vec<String>) -> Option<Value> {
                    let names = [#(#names),*];
                    let items: Vec<String> = names.iter().map(|n| n.to_string()).collect();
                    let selections = proxy::util::dialog::read_multi_select(dep, &format!("Select flags for {}", #flag_wit_name), &items);
                    let flags: Vec<&str> = selections.iter().map(|i| names[*i as usize]).collect();
                    Some(Value::make_flags(&Self::value_type(), flags).unwrap())
                }
            }
        }]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let file: syn::File = parse_quote! {
            /// Reads a value of the type from the user, in trace form. Its labels are chosen, not
            /// yet bound: Γ changes only when the call elaborates the value. `used` holds the
            /// handle values the call already has, so that it doesn't pass a guest resource
            /// twice. `None` if a guest resource it needs isn't live: the call is then skipped.
            trait Dialog: ValueTyped {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value>;
            }
            /// The user picks one of Γ's `choices` of handle values for a guest resource `name`,
            /// which the call then uses.
            #[allow(dead_code)]
            fn __select(dep: u32, used: &mut Vec<String>, choices: Vec<String>, name: &str) -> Option<Value> {
                if choices.is_empty() {
                    proxy::util::dialog::print(dep, &format!("No {name} is live that the call doesn't use already"));
                    return None;
                }
                let i = proxy::util::dialog::read_select(dep, &format!("Select a {name}"), &choices) as usize;
                used.push(choices[i].clone());
                Some(Value::make_handle(choices[i].clone().into()))
            }
            impl<T: Dialog> Dialog for Option<T> {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    let selection = proxy::util::dialog::read_select(dep, "Select an option tag", &["none".to_string(), "some".to_string()]);
                    let val = if selection != 0 { Some(T::read_value(dep + 1, used)?) } else { None };
                    Some(Value::make_option(&Self::value_type(), val).unwrap())
                }
            }
            impl<T: Dialog + 'static> Dialog for Vec<T> {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    use std::any::TypeId;
                    if TypeId::of::<T>() == TypeId::of::<u8>() {
                        let text = proxy::util::dialog::read_raw_string(dep, "Enter a string as list<u8>");
                        Some(text.into_bytes().to_value())
                    } else {
                        let len = proxy::util::dialog::read_num(dep, "Enter the length of the list");
                        let items = (0..len).map(|_| T::read_value(dep + 1, used)).collect::<Option<Vec<_>>>()?;
                        Some(Value::make_list(&Self::value_type(), items).unwrap())
                    }
                }
            }
            #[allow(dead_code)]
            fn __read_result_case(dep: u32) -> bool {
                proxy::util::dialog::read_select(dep, "Select result", &["ok".to_string(), "err".to_string()]) == 0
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
                    let val = if __read_result_case(dep) { Ok(None) } else { Err(Some(U::read_value(dep + 1, used)?)) };
                    Some(Value::make_result(&Self::value_type(), val).unwrap())
                }
            }
            impl<T: Dialog> Dialog for core::result::Result<T, ()> {
                fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                    let val = if __read_result_case(dep) { Ok(Some(T::read_value(dep + 1, used)?)) } else { Err(None) };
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
                    $(
                        impl Dialog for $ty {
                            fn read_value(dep: u32, _used: &mut Vec<String>) -> Option<Value> {
                                Some(__parse(&<Self as ValueTyped>::value_type(), &proxy::util::dialog::$read_fn(dep)))
                            }
                        }
                    )*
                };
            }
            impl_dialog_primitive! {
                bool => read_bool,
                u8 => read_u8,
                u16 => read_u16,
                u32 => read_u32,
                u64 => read_u64,
                i8 => read_s8,
                i16 => read_s16,
                i32 => read_s32,
                i64 => read_s64,
                f32 => read_f32,
                f64 => read_f64,
                char => read_char,
                String => read_string,
            }
        };
        let mut items = file.items;
        for n in 1..=8 {
            let tys: Vec<_> = (0..n).map(|i| format_ident!("T{i}")).collect();
            items.push(parse_quote! {
                impl<#(#tys: Dialog),*> Dialog for (#(#tys,)*) {
                    fn read_value(dep: u32, used: &mut Vec<String>) -> Option<Value> {
                        let vals = vec![#(#tys::read_value(dep + 1, used)?),*];
                        Some(Value::make_tuple(&Self::value_type(), vals).unwrap())
                    }
                }
            });
        }
        items
    }
}
