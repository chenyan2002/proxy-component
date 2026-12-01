//! `Generate`: fuzz's values for what the host sends, in trace form (see
//! `docs/replay-labels.md`). Labels are chosen without touching Γ: a host resource gets a fresh
//! label, and a guest resource one of the live labels the call hasn't used. The call then
//! elaborates the values with `ToRust`, as replay does.
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use quote::{format_ident, quote};
use syn::{Item, ItemEnum, ItemStruct, parse_quote};

pub struct FuzzTrait;

impl Trait for FuzzTrait {
    fn resource_trait(
        &self,
        module_path: &[String],
        resource: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let resource_path = make_path(module_path, &resource.ident.to_string());
        let ty = resource::ty(wit);
        let in_import = module_path[0] != "exports";
        let gen_label = |borrow: bool| {
            if resource::is_host_owned(wit) {
                quote! { Ok(__handle_value(#borrow, &proxy::util::gamma::fresh(&#ty))) }
            } else {
                quote! { g.live(&#ty, #borrow) }
            }
        };
        let own = gen_label(false);
        let mut res: Vec<Item> = vec![parse_quote! {
            impl Generate for #resource_path {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    #own
                }
            }
        }];
        if in_import {
            let borrow = gen_label(true);
            res.push(parse_quote! {
                impl<'a> Generate for &'a #resource_path {
                    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                        #borrow
                    }
                }
            });
        } else {
            // The host doesn't return borrows.
            let borrow_path = make_path(module_path, &format!("{}Borrow<'a>", resource.ident));
            res.push(parse_quote! {
                impl<'a> Generate for #borrow_path {
                    fn generate(_g: &mut Generator<'_, '_>) -> Result<Value> {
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
        let (impl_generics, ty_generics, where_clause) = struct_item.generics.split_for_impl();
        let tys: Vec<_> = match &struct_item.fields {
            syn::Fields::Named(fields) => fields.named.iter().map(|f| &f.ty).collect(),
            syn::Fields::Unit => Vec::new(),
            syn::Fields::Unnamed(_) => unreachable!(),
        };
        let wit_names = &wit.members;
        vec![parse_quote! {
            impl #impl_generics Generate for #struct_name #ty_generics #where_clause {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let fields = vec![#((#wit_names, <#tys as Generate>::generate(g)?)),*];
                    Ok(Value::make_record(&Self::value_type(), fields).unwrap())
                }
            }
        }]
    }
    fn enum_trait(&self, module_path: &[String], enum_item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let enum_name = make_path(module_path, &enum_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = enum_item.generics.split_for_impl();
        let arms = enum_item
            .variants
            .iter()
            .enumerate()
            .map(|(idx, variant)| match &variant.fields {
                syn::Fields::Unit => quote! { #idx => None },
                syn::Fields::Unnamed(f) => {
                    let ty = &f.unnamed.first().unwrap().ty;
                    quote! { #idx => Some(<#ty as Generate>::generate(g)?) }
                }
                syn::Fields::Named(_) => unreachable!(),
            });
        let cases = &wit.members;
        let n = enum_item.variants.len();
        vec![parse_quote! {
            impl #impl_generics Generate for #enum_name #ty_generics #where_clause {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let cases = [#(#cases),*];
                    let idx = g.u.choose_index(#n)?;
                    let payload = match idx {
                        #(#arms,)*
                        _ => unreachable!(),
                    };
                    Ok(Value::make_variant(&Self::value_type(), cases[idx], payload).unwrap())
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
        let names = &wit.members;
        vec![parse_quote! {
            impl Generate for #flag_path {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let mut flags = Vec::new();
                    for name in [#(#names),*] {
                        if g.u.arbitrary::<bool>()? {
                            flags.push(name);
                        }
                    }
                    Ok(Value::make_flags(&Self::value_type(), flags).unwrap())
                }
            }
        }]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let file: syn::File = parse_quote! {
            #[allow(unused_imports)]
            use arbitrary::{Arbitrary, Unstructured, Result};
            /// The random data a fuzz call's values come from, and the guest resources they
            /// already use, so that a call doesn't pass one twice.
            struct Generator<'a, 'b> {
                u: &'b mut Unstructured<'a>,
                used: Vec<String>,
            }
            impl Generator<'_, '_> {
                /// A live label of the guest's `ty` the call hasn't used.
                #[allow(dead_code)]
                fn live(&mut self, ty: &proxy::util::gamma::ResourceType, borrow: bool) -> Result<Value> {
                    let live: Vec<String> = proxy::util::gamma::live(ty)
                        .into_iter()
                        .filter(|label| !self.used.contains(label))
                        .collect();
                    if live.is_empty() {
                        return Err(arbitrary::Error::NotEnoughData);
                    }
                    let label = self.u.choose(&live)?.clone();
                    self.used.push(label.clone());
                    Ok(__handle_value(borrow, &label))
                }
            }
            /// Generates a value of the type in trace form. Its labels are chosen, not yet bound:
            /// Γ changes only when the call elaborates the value.
            trait Generate: ValueTyped {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value>;
            }
            macro_rules! impl_generate_leaf {
                ($($t:ty),*) => {
                    $(impl Generate for $t {
                        fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                            Ok(g.u.arbitrary::<$t>()?.to_value())
                        }
                    })*
                };
            }
            impl_generate_leaf!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String);
            impl<T: Generate> Generate for Vec<T> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let len = g.u.int_in_range(0..=8usize)?;
                    let items = (0..len).map(|_| T::generate(g)).collect::<Result<Vec<_>>>()?;
                    Ok(Value::make_list(&Self::value_type(), items).unwrap())
                }
            }
            impl<T: Generate> Generate for Option<T> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let val = if g.u.arbitrary::<bool>()? { Some(T::generate(g)?) } else { None };
                    Ok(Value::make_option(&Self::value_type(), val).unwrap())
                }
            }
            impl<T: Generate, U: Generate> Generate for core::result::Result<T, U> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let val = if g.u.arbitrary::<bool>()? {
                        Ok(Some(T::generate(g)?))
                    } else {
                        Err(Some(U::generate(g)?))
                    };
                    Ok(Value::make_result(&Self::value_type(), val).unwrap())
                }
            }
            impl<U: Generate> Generate for core::result::Result<(), U> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let val = if g.u.arbitrary::<bool>()? { Ok(None) } else { Err(Some(U::generate(g)?)) };
                    Ok(Value::make_result(&Self::value_type(), val).unwrap())
                }
            }
            impl<T: Generate> Generate for core::result::Result<T, ()> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let val = if g.u.arbitrary::<bool>()? { Ok(Some(T::generate(g)?)) } else { Err(None) };
                    Ok(Value::make_result(&Self::value_type(), val).unwrap())
                }
            }
            impl Generate for core::result::Result<(), ()> {
                fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                    let val = if g.u.arbitrary::<bool>()? { Ok(None) } else { Err(None) };
                    Ok(Value::make_result(&Self::value_type(), val).unwrap())
                }
            }
        };
        let mut items = file.items;
        for n in 1..=8 {
            let tys: Vec<_> = (0..n).map(|i| format_ident!("T{i}")).collect();
            items.push(parse_quote! {
                impl<#(#tys: Generate),*> Generate for (#(#tys,)*) {
                    fn generate(g: &mut Generator<'_, '_>) -> Result<Value> {
                        let vals = vec![#(#tys::generate(g)?),*];
                        Ok(Value::make_tuple(&Self::value_type(), vals).unwrap())
                    }
                }
            });
        }
        items
    }
}
