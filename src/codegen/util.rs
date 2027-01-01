//! The Rust names and types of the bindings.
use syn::{FnArg, Ident, Signature, Type, parse_quote, visit_mut::VisitMut};
pub struct FullTypePath<'a> {
    pub module_path: &'a [String],
}
pub struct ArgInfo {
    pub ident: Ident,
    pub ty: Type,
}
#[derive(Clone, Copy)]
pub enum ResourceFuncKind {
    Method,
    Constructor,
}
/// The owned variable `ident` passed as a parameter of type `ty`: `&T` borrows it, and
/// `Option<&T>` borrows its content.
pub fn pass_as(ident: &Ident, ty: &Type) -> syn::Expr {
    if let Type::Reference(_) = ty {
        return parse_quote! { &#ident };
    }
    if let Some(Type::Reference(r)) = option_arg(ty) {
        return match &*r.elem {
            Type::Slice(_) => parse_quote! { #ident.as_deref() },
            Type::Path(p) if p.path.is_ident("str") => parse_quote! { #ident.as_deref() },
            _ => parse_quote! { #ident.as_ref() },
        };
    }
    parse_quote! { #ident }
}
/// `T` of a type `Option<T>`.
fn option_arg(ty: &Type) -> Option<&Type> {
    let Type::Path(p) = ty else { return None };
    let last = p.path.segments.last()?;
    if last.ident != "Option" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        syn::GenericArgument::Type(t) => Some(t),
        _ => None,
    }
}
pub fn make_path(module_path: &[String], name: &str) -> syn::Path {
    let path = format!("{}::{}", module_path.join("::"), name);
    syn::parse_str(&path).unwrap()
}
pub fn get_return_type(ret: &syn::ReturnType) -> Option<Type> {
    match ret {
        syn::ReturnType::Default => None,
        syn::ReturnType::Type(_, ty) => match **ty {
            Type::Tuple(ref tuple) if tuple.elems.is_empty() => None,
            _ => Some(*ty.clone()),
        },
    }
}

/// The typed arguments of a function, without `self`.
pub fn extract_arg_info(sig: &Signature) -> Vec<ArgInfo> {
    sig.inputs
        .iter()
        .filter_map(|arg| {
            let FnArg::Typed(pat_type) = arg else {
                return None;
            };
            let ident = match &*pat_type.pat {
                syn::Pat::Ident(ident) => ident.ident.clone(),
                _ => unreachable!(),
            };
            Some(ArgInfo {
                ident,
                ty: *pat_type.ty.clone(),
            })
        })
        .collect()
}

const BUILTIN_TYPES: &[&str] = &[
    "Self", "Result", "Option", "Vec", "Box", "Rc", "Arc", "String", "str", "u8", "u16", "u32",
    "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64", "bool",
    "char", "_rt",
];
impl<'a> VisitMut for FullTypePath<'a> {
    fn visit_type_path_mut(&mut self, ty: &mut syn::TypePath) {
        if ty.qself.is_none() && !ty.path.segments.is_empty() && ty.path.leading_colon.is_none() {
            let ident = &ty.path.segments[0].ident.to_string();
            if BUILTIN_TYPES.contains(&ident.as_str()) {
                if ident == "_rt" {
                    assert!(ty.path.segments.len() == 2);
                    ty.path.segments = ty.path.segments.iter().skip(1).cloned().collect();
                }
                syn::visit_mut::visit_type_path_mut(self, ty);
                return;
            }
            // wit-bindgen's runtime types (`StreamReader`, `FutureReader`) are crate paths.
            if ident == "wit_bindgen" {
                ty.path.leading_colon = Some(Default::default());
                syn::visit_mut::visit_type_path_mut(self, ty);
                return;
            }
            // `super::` is relative to the module.
            let supers = ty
                .path
                .segments
                .iter()
                .take_while(|s| s.ident == "super")
                .count();
            let module_path = &self.module_path[..self.module_path.len() - supers];
            let module_idents = module_path
                .iter()
                .map(|s| syn::parse_str::<syn::Ident>(s).unwrap());
            ty.path.segments = ty.path.segments.iter().skip(supers).cloned().collect();
            let original = &ty.path;
            if !module_path.is_empty() {
                *ty = parse_quote! {
                    #(#module_idents)::*::#original
                };
            }
        }
        syn::visit_mut::visit_type_path_mut(self, ty);
    }
}

pub fn get_resource_from_trait_name(trait_name: &str) -> Option<String> {
    let resource = trait_name.strip_prefix("Guest").unwrap();
    match resource {
        "" => None,
        name => Some(name.to_string()),
    }
}

pub fn get_owned_type(ty: &Type) -> Option<Type> {
    match ty {
        Type::Reference(type_ref) => {
            match &*type_ref.elem {
                Type::Slice(type_slice) => {
                    let inner_ty = &*type_slice.elem;
                    Some(parse_quote! { Vec<#inner_ty> })
                }
                Type::Path(type_path) => {
                    if type_path.qself.is_none()
                        && type_path.path.segments.len() == 1
                        && type_path.path.segments[0].ident == "str"
                    {
                        Some(parse_quote! { String })
                    } else {
                        // TODO: need to handle nested borrow
                        Some(parse_quote! { #type_path })
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether the generated component imports the interface of the Rust module `module_path`,
/// rather than exporting it.
pub fn is_imported(module_path: &[String]) -> bool {
    module_path[0] != "exports"
}
/// Whether the Rust module `module_path` is of one of the tool's own interfaces, e.g.
/// `proxy:util/gamma` or an exported `proxy:recorder/start`, rather than the main component's.
pub fn is_tool_module(module_path: &[String]) -> bool {
    module_path[!is_imported(module_path) as usize] == "proxy"
}

// In record mode, the guest sees a copy of each imported package with its namespace
// prefixed by `wrapped-` in WIT (see `crate::wit_util::WRAPPED_WIT`), which becomes
// `wrapped_` in the generated Rust modules.
const WRAPPED_RUST: &str = "wrapped_";
/// Whether the Rust module `module_path` is of the guest's copy of an interface.
pub fn is_wrapped(module_path: &[String]) -> bool {
    module_path[!is_imported(module_path) as usize].starts_with(WRAPPED_RUST)
}
/// Maps a Rust module name between its host and wrapped copy.
fn toggle_wrapped_module(module: &str) -> String {
    match module.strip_prefix(WRAPPED_RUST) {
        Some(name) => name.to_string(),
        None => format!("{WRAPPED_RUST}{module}"),
    }
}
/// The Rust module on the other side of the proxy from `module_path`: an exported interface's
/// implementation calls the imported one, in record mode the other copy of it.
pub fn get_proxy_path(module_path: &[String]) -> Vec<String> {
    let [namespace, rest @ ..] = &module_path[!is_imported(module_path) as usize..] else {
        unreachable!()
    };
    let mut res = Vec::new();
    if is_imported(module_path) {
        res.push("exports".to_string());
    }
    res.push(toggle_wrapped_module(namespace));
    res.extend_from_slice(rest);
    res
}
