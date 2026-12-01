use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use quote::quote;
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
        // Elab, with labels chosen: fresh for the host's resources, live ones for the guest's.
        let label = |borrow: bool| {
            // A Move consumes the binding: keep the label for printing the call.
            let record_move = if borrow {
                quote! {}
            } else {
                quote! { __record_move(&#ty, proxy::util::gamma::lookup(&label, &#ty), &label); }
            };
            if resource::is_host_owned(wit) {
                quote! {
                    let label = proxy::util::gamma::fresh(&#ty);
                }
            } else {
                quote! {
                    let live = proxy::util::gamma::live(&#ty);
                    if live.is_empty() {
                        return Err(arbitrary::Error::NotEnoughData);
                    }
                    let label = u.choose(&live)?.clone();
                    #record_move
                }
            }
        };
        let own_label = label(false);
        let own = resource::elab(module_path, &resource.ident, wit, false, quote! { &label });
        let mut res: Vec<Item> = vec![parse_quote! {
            impl Arbitrary<'_> for #resource_path {
                #[allow(unused_variables)]
                fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
                    #own_label
                    Ok(#own)
                }
                fn size_hint(_: usize) -> (usize, Option<usize>) {
                    (0, Some(0))
                }
            }
        }];
        if in_import {
            let borrow_label = label(true);
            let borrow = resource::elab(module_path, &resource.ident, wit, true, quote! { &label });
            res.push(parse_quote! {
                impl<'a> Arbitrary<'_> for &'a #resource_path {
                    #[allow(unused_variables)]
                    fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
                        #borrow_label
                        Ok(#borrow)
                    }
                }
            });
        } else {
            let borrow_path = make_path(module_path, &format!("{}Borrow<'a>", resource.ident));
            res.push(parse_quote! {
                impl<'a> Arbitrary<'_> for #borrow_path {
                    fn arbitrary(_u: &mut Unstructured<'_>) -> Result<Self> {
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
        _wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let struct_name = make_path(module_path, &struct_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = struct_item.generics.split_for_impl();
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
        impl #impl_generics Arbitrary<'_> for #struct_name #ty_generics #where_clause {
            fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
                Ok(#struct_name {
                    #(#field_names: u.arbitrary()?),*
                })
            }
            fn size_hint(depth: usize) -> (usize, Option<usize>) {
                let mut res = (0, Some(0));
                #(
                    let size = <#tys as Arbitrary>::size_hint(depth + 1);
                    res = arbitrary::size_hint::and(res, size);
                )*
                res
            }
        }
        });
        res
    }
    fn enum_trait(
        &self,
        module_path: &[String],
        enum_item: &ItemEnum,
        _wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let enum_name = make_path(module_path, &enum_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = enum_item.generics.split_for_impl();
        let arms = enum_item.variants.iter().enumerate().map(|(idx, variant)| {
            let tag = &variant.ident;
            match &variant.fields {
                syn::Fields::Unit => quote! {
                    #idx => Ok(#enum_name::#tag)
                },
                syn::Fields::Unnamed(_) => quote! {
                    #idx => Ok(#enum_name::#tag(u.arbitrary()?))
                },
                syn::Fields::Named(_) => unreachable!(),
            }
        });
        let size_hint = enum_item
            .variants
            .iter()
            .map(|variant| match &variant.fields {
                syn::Fields::Unit => quote! {},
                syn::Fields::Unnamed(f) => {
                    assert!(f.unnamed.len() == 1);
                    let ty = &f.unnamed.first().unwrap().ty;
                    quote! {
                        let size = <#ty as Arbitrary>::size_hint(depth + 1);
                        res = arbitrary::size_hint::or(res, size);
                    }
                }
                syn::Fields::Named(_) => unreachable!(),
            });
        let variant_len = enum_item.variants.len();
        res.push(parse_quote! {
        impl #impl_generics Arbitrary<'_> for #enum_name #ty_generics #where_clause {
            fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
                let idx = u.choose_index(#variant_len)?;
                match idx {
                    #(#arms),*,
                    _ => unreachable!(),
                }
            }
            #[allow(unused_variables, unused_mut)]
            fn size_hint(depth: usize) -> (usize, Option<usize>) {
                let mut res = (1, Some(1));
                #(
                    #size_hint
                )*
                res
            }
        }
        });
        res
    }
    fn flag_trait(
        &self,
        module_path: &[String],
        item: &crate::codegen::ItemFlag,
        _wit: &WitType,
    ) -> Vec<Item> {
        let mut res = Vec::new();
        let flag_path = make_path(module_path, &item.name.to_string());
        let flag_num = item.flags.len() - 1;
        let flags = item.flags.iter().map(|f| {
            quote! { #flag_path::#f }
        });
        res.push(parse_quote! {
        impl Arbitrary<'_> for #flag_path {
            fn arbitrary(u: &mut Unstructured<'_>) -> Result<Self> {
                let flag_count = u.int_in_range(0..=#flag_num)?;
                let mut res = #flag_path::empty();
                let choices = [#(#flags),*];
                for _ in 0..flag_count {
                    let flag = u.choose(&choices)?;
                    res |= *flag;
                }
                Ok(res)
            }
            fn size_hint(_: usize) -> (usize, Option<usize>) {
                (1, Some(1 + #flag_num))
            }
        }
        });
        res
    }
    fn trait_defs(&self) -> Vec<Item> {
        let ast: syn::File = parse_quote! {
          #[allow(unused_imports)]
          use arbitrary::{Arbitrary, Unstructured, Result};
        };
        ast.items
    }
}
