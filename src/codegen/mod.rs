use crate::Mode;
use anyhow::Result;
use quote::quote;
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    File, Ident, Item, ItemEnum, ItemStruct, ItemTrait, Signature, TraitItem, Type, parse_quote,
    visit_mut::VisitMut,
};
use util::{
    FullTypePath, ResourceFuncKind, extract_arg_info, get_owned_type, get_resource_from_trait_name,
    get_return_type, make_path, toggle_wrapped_module,
};
use wit_parser::{InterfaceId, Resolve, TypeId, WorldId};

mod dialog;
mod fuzz;
mod mock;
mod parse;
mod record;
mod relay;
mod replay;
mod runtime;
pub mod util;
pub mod wit;

/// A hook site of the rewritten guest (see docs/p3-thin-abi.md): its op, instance and the root
/// functions it reaches.
pub type Site = (String, u32, Vec<String>);

pub struct State {
    pub mode: Mode,
    /// The rewritten guest's hook sites, in id order, for the runtime that the imports component
    /// of a record or replay holds. Empty for a guest the rewriter found nothing to hook in.
    pub sites: Vec<Site>,
    /// The payload types of the streams, and of the futures, that cross the proxy: those
    /// wit-bindgen made a vtable for.
    pub stream_payloads: Vec<Type>,
    pub future_payloads: Vec<Type>,
    /// The WIT the bindings were generated from
    pub resolve: Resolve,
    /// The interface of each Rust module of the bindings
    pub interfaces: BTreeMap<Vec<String>, InterfaceId>,
    /// The `proxy:conversion` function returning each resource
    pub conversions: BTreeMap<TypeId, String>,
    /// The interfaces the main component imports, i.e. the host's
    pub host_interfaces: BTreeSet<InterfaceId>,
    /// What each WIT type has, e.g. own handles
    pub type_info: wit_bindgen_core::Types,
    pub traits: BTreeMap<Vec<String>, Vec<ItemTrait>>,
    pub types: BTreeMap<Vec<String>, Vec<(TypeId, TypeInfo)>>,
    pub funcs: BTreeMap<Vec<String>, BTreeMap<Option<String>, Vec<Signature>>>,
    pub module_paths: BTreeSet<Vec<String>>,
    pub output: Vec<Item>,
}
pub enum TypeInfo {
    Struct(ItemStruct),
    Enum(ItemEnum),
    Resource(ItemStruct),
    Flag(ItemFlag),
}
pub struct ItemFlag {
    pub name: Ident,
    pub flags: Vec<Ident>,
}
/// An exported function of the main component, see `State::export_funcs`.
struct ExportFunc {
    /// WIT name, e.g. `ns:pkg/iface@0.1.0.func`
    display_name: String,
    /// Rust path to the function
    func: syn::Path,
    /// Whether the function is `async`
    is_async: bool,
    arg_names: Vec<Ident>,
    /// WIT argument types, e.g. `list<u8>`
    arg_wit_tys: Vec<String>,
    /// Owned argument types, e.g. `String` for `&str`. A borrowed resource keeps its reference,
    /// so that the host side lends it rather than giving it.
    arg_tys: Vec<Type>,
    /// Arguments at the call site, borrowed where the function expects a reference
    call_params: Vec<syn::Expr>,
    has_ret: bool,
    /// Whether the result owns a resource
    ret_owns: bool,
}

/// Interface for converting resources between the generated components.
const CONVERSION_MODULE: &str = "exports::proxy::conversion::conversion";
/// Interface whose `start` function drives the main component's exports in virtualized modes.
const START_MODULE: &str = "exports::proxy::recorder::start";
/// What the imports component of a record or replay exports from its runtime: the hooks of a
/// rewritten guest, and in a record or a replay what the exports component asks of it.
const HOOKS_MODULE: &str = "exports::proxy::abi::hooks";
const EXPORT_RECORD_MODULE: &str = "exports::proxy::recorder::export_record";
const EXPORT_REPLAY_MODULE: &str = "exports::proxy::recorder::export_replay";

/// Generates the `lib.rs` implementing the traits of `bindings`, which wit-bindgen generated
/// from `world` of `resolve`.
pub fn generate(
    mode: &Mode,
    resolve: Resolve,
    world: WorldId,
    bindings: &str,
    use_custom_allocator: bool,
    sites: &[Site],
) -> Result<String> {
    let ast = syn::parse_file(bindings)?;
    let mut state = State::new(mode.clone(), resolve, world);
    state.sites = sites.to_vec();
    state.generate_preamble();
    state.find_all_items(&ast.items, vec![]);
    state.generate_stubs();
    let traits = crate::traits::TraitGenerator::new(&state).generate();
    state.output.extend(traits);
    let relays = state.relay_items();
    state.output.extend(relays);
    match mode {
        Mode::Replay | Mode::Fuzz | Mode::Dialog => {
            let defs = state.replay_defs();
            state.output.extend(defs);
        }
        Mode::Record => (),
    }
    let mut file = state.into_output_file();
    if use_custom_allocator {
        // dlmalloc with a memory source that grows by bytes, for `--page-size=1`.
        let alloc = syn::parse_file(include_str!("../../assets/one_byte_page_alloc.rs"))?;
        let items = alloc.items;
        file.items.push(parse_quote! {
            #[cfg(all(not(target_feature = "atomics"), target_arch = "wasm32"))]
            mod one_byte_page_alloc { #(#items)* }
        });
    }
    Ok(prettyplease::unparse(&file))
}
impl State {
    fn new(mode: Mode, resolve: Resolve, world: WorldId) -> Self {
        State {
            mode,
            sites: Vec::new(),
            stream_payloads: Vec::new(),
            future_payloads: Vec::new(),
            interfaces: wit::interface_modules(&resolve, world),
            conversions: wit::conversion_funcs(&resolve),
            host_interfaces: wit::host_interfaces(&resolve, world),
            type_info: {
                let mut types = wit_bindgen_core::Types::default();
                types.analyze(&resolve);
                types
            },
            resolve,
            traits: BTreeMap::new(),
            types: BTreeMap::new(),
            funcs: BTreeMap::new(),
            module_paths: BTreeSet::new(),
            output: Vec::new(),
        }
    }
    fn generate_stubs(&mut self) {
        let mut items = Vec::new();
        // `__gamma` is Γ for the generated code: the recorder's, or the gamma component's.
        items.push(parse_quote! { use proxy::util::gamma as __gamma; });
        for (module_path, traits) in &self.traits {
            match module_path.join("::").as_str() {
                HOOKS_MODULE => items.extend(self.generate_hooks()),
                EXPORT_RECORD_MODULE => items.push(self.generate_export_record()),
                EXPORT_REPLAY_MODULE => items.push(self.generate_export_replay()),
                _ => {
                    for trait_item in traits {
                        items.push(self.generate_impl_with_methods(trait_item, module_path));
                    }
                }
            }
        }
        self.output.extend(items);
    }
    fn generate_preamble(&mut self) {
        let file: File = parse_quote! {
          mod bindings;
          use bindings::*;
          struct Stub;
          bindings::export!(Stub with_types_in bindings);
          thread_local! {
              /// The task whose export call the exports component takes the arguments of: Γ's
              /// scope for the host's lends in them. `None` everywhere else.
              static __SCOPE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
          }
          #[allow(dead_code)]
          fn __scope() -> Option<String> {
              __SCOPE.with_borrow(Clone::clone)
          }
          #[allow(dead_code)]
          fn __set_scope(task: Option<&str>) {
              __SCOPE.set(task.map(str::to_string));
          }
          /// A Γ result, or the trap of its error.
          #[allow(dead_code)]
          fn __expect<T>(result: Result<T, String>) -> T {
              result.unwrap_or_else(|e| {
                  __gamma::fail(&e);
                  unreachable!()
              })
          }
        };
        self.output = file.items;
    }
    fn generate_impl_with_methods(&self, trait_item: &ItemTrait, module_path: &[String]) -> Item {
        let trait_name = &trait_item.ident.to_string();
        let trait_path = make_path(module_path, trait_name);
        let resource = get_resource_from_trait_name(trait_name);
        // Record mode forwards to the imports; the other modes are virtualized.
        let is_record = matches!(self.mode, Mode::Record);
        let stub: syn::Path = match (is_record, &resource) {
            (true, Some(resource)) => {
                let import_path = get_proxy_path(module_path);
                make_path(&import_path, resource)
            }
            (false, Some(_)) => parse_quote! { MockedResource },
            (_, None) => parse_quote! { Stub },
        };
        // Collect all method signatures from the trait
        let mut methods = Vec::new();
        for item in &trait_item.items {
            match item {
                TraitItem::Type(assoc_type) => {
                    let type_name = &assoc_type.ident;
                    let stub: syn::Path = if is_record {
                        let import_path = get_proxy_path(module_path);
                        make_path(&import_path, &type_name.to_string())
                    } else {
                        parse_quote! { MockedResource }
                    };
                    let impl_item = parse_quote! {
                        type #type_name = #stub;
                    };
                    methods.push(syn::ImplItem::Type(impl_item));
                }
                TraitItem::Fn(method) => {
                    let method_name = method.sig.ident.to_string();
                    if method_name.starts_with("_resource_")
                        || (method_name.starts_with("resource") && method_name.ends_with("_"))
                    {
                        continue;
                    }
                    let mut sig = method.sig.clone();
                    let mut transformer = FullTypePath { module_path };
                    transformer.visit_signature_mut(&mut sig);
                    let module_full_name = module_path.join("::");
                    if module_full_name == CONVERSION_MODULE {
                        let stub_impl = self.generate_conversion_func(&sig);
                        methods.push(syn::ImplItem::Fn(stub_impl));
                        continue;
                    }
                    let is_start = module_full_name == START_MODULE;
                    if is_start {
                        assert!(sig.ident == "start");
                    }
                    let stub_impl = match (&self.mode, is_start) {
                        (Mode::Record, _) => {
                            self.generate_record_func(module_path, &sig, resource.as_deref())
                        }
                        (Mode::Replay, false) => {
                            self.generate_replay_import_func(module_path, &sig, resource.as_deref())
                        }
                        (Mode::Replay, true) => self.generate_replay_start_func(&sig),
                        (Mode::Fuzz, false) => {
                            self.generate_fuzz_import_func(module_path, &sig, resource.as_deref())
                        }
                        (Mode::Fuzz, true) => self.generate_fuzz_start_func(&sig),
                        (Mode::Dialog, false) => {
                            self.generate_dialog_import_func(module_path, &sig, resource.as_deref())
                        }
                        (Mode::Dialog, true) => self.generate_dialog_start_func(&sig),
                    };
                    methods.push(syn::ImplItem::Fn(stub_impl));
                }
                _ => (),
            }
        }
        if let Some(resource) = &resource {
            let drop = match &self.mode {
                Mode::Record => self.generate_record_drop(module_path, resource),
                Mode::Replay => self.generate_replay_drop(module_path, resource),
                Mode::Fuzz | Mode::Dialog => self.generate_synth_drop(module_path, resource),
            };
            methods.push(syn::ImplItem::Fn(drop));
        }
        parse_quote! {
            impl #trait_path for #stub {
                #(#methods)*
            }
        }
    }

    fn generate_conversion_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let func_name = &sig.ident.to_string();
        let body = match &self.mode {
            Mode::Record if func_name.starts_with("get_id_") => {
                // The host handle the imports component holds, which a wrapper wraps.
                quote! { x.to_proxy().handle() }
            }
            // The ends of the exports proxy, which the imports proxy relays.
            Mode::Record if func_name.starts_with("relay_stream_in_") => {
                quote! { relay::stream_for(end, label, Sender::Host) }
            }
            Mode::Record if func_name.starts_with("relay_stream_out_") => {
                quote! {
                    let (end, label) = relay::stream_for(end, label, Sender::Guest);
                    abi_proxy::component::handed::<Io>(&label);
                    (end, label)
                }
            }
            Mode::Record if func_name.starts_with("relay_future_in_") => {
                quote! { relay::future_for(end, label, Sender::Host) }
            }
            Mode::Record if func_name.starts_with("relay_future_out_") => {
                quote! {
                    let (end, label) = relay::future_for(end, label, Sender::Guest);
                    abi_proxy::component::handed::<Io>(&label);
                    (end, label)
                }
            }
            Mode::Record => quote! { x.to_proxy() },
            // The ends of the exports proxy, which the imports proxy's mocks hold.
            Mode::Replay if func_name.starts_with("get_mock_stream_") => {
                quote! { mock::stream(&label) }
            }
            Mode::Replay if func_name.starts_with("get_mock_future_") => {
                quote! { mock::future(&label) }
            }
            Mode::Replay if func_name.starts_with("send_mock_stream_") => {
                quote! { mock::take_stream(&end, &label) }
            }
            Mode::Replay if func_name.starts_with("send_mock_future_") => {
                quote! { mock::take_future(&end, &label) }
            }
            Mode::Replay | Mode::Fuzz | Mode::Dialog if func_name.starts_with("get_mock_") => {
                let resource = get_return_type(&sig.output).unwrap();
                quote! { #resource::new(MockedResource::new()) }
            }
            Mode::Replay | Mode::Fuzz | Mode::Dialog => {
                assert!(func_name.starts_with("get_id_"));
                quote! { x.get::<MockedResource>().id }
            }
        };
        parse_quote! {
            #sig {
                #body
            }
        }
    }
    /// Functions exported by the main component, which the `start` function of the virtualized
    /// modes calls: its interfaces' functions, constructors, static functions and methods.
    /// Interfaces the exports component imports from the host side, for the types the main
    /// component's exports use, and Rust functions that aren't WIT functions, are skipped.
    fn export_funcs(&self) -> Vec<ExportFunc> {
        let mut res = Vec::new();
        for (path, resources) in self
            .funcs
            .iter()
            .filter(|(path, _)| path[0] != "exports" && path[0] != "proxy")
        {
            let Some(iface) = self.interfaces.get(path) else {
                continue;
            };
            if self.host_interfaces.contains(iface) {
                continue;
            }
            for (resource, sigs) in resources {
                for sig in sigs {
                    let Some(wit_func) = self.wit_func(path, resource.as_deref(), &sig.ident)
                    else {
                        continue;
                    };
                    res.push(self.export_func(path, resource.as_deref(), sig, wit_func));
                }
            }
        }
        res
    }
    fn export_func(
        &self,
        path: &[String],
        resource: Option<&str>,
        sig: &Signature,
        wit_func: wit::WitFunc,
    ) -> ExportFunc {
        let args = extract_arg_info(sig);
        let borrows_resource = &wit_func.params_borrow;
        let mut arg_names: Vec<Ident> = args.iter().map(|arg| arg.ident.clone()).collect();
        let mut arg_wit_tys = wit_func.params.clone();
        let mut arg_tys: Vec<Type> = args
            .iter()
            .zip(borrows_resource)
            .map(|(arg, borrows)| {
                let mut ty = arg.ty.clone();
                FullTypePath { module_path: path }.visit_type_mut(&mut ty);
                if *borrows {
                    ty
                } else {
                    get_owned_type(&ty).unwrap_or(ty)
                }
            })
            .collect();
        let mut call_params: Vec<syn::Expr> = args
            .iter()
            .zip(borrows_resource)
            .map(|(arg, borrows)| {
                let ident = &arg.ident;
                if *borrows {
                    parse_quote! { #ident }
                } else {
                    arg.call_param()
                }
            })
            .collect();
        // A method's `self` comes first, as a borrow of the guest resource, as in the trace.
        if matches!(wit_func.kind, Some(ResourceFuncKind::Method)) {
            let resource = resource.unwrap();
            let id = self.wit_type_id(path, resource).unwrap();
            let path = make_path(path, resource);
            arg_names.insert(0, parse_quote! { self_ });
            arg_wit_tys.insert(
                0,
                format!("borrow<{}>", self.resolve.types[id].name.as_ref().unwrap()),
            );
            arg_tys.insert(0, parse_quote! { &#path });
            call_params.insert(0, parse_quote! { self_ });
        }
        let func_name = match resource {
            Some(resource) => format!("{}::{}", resource, sig.ident),
            None => sig.ident.to_string(),
        };
        ExportFunc {
            display_name: wit_func.display_name,
            arg_wit_tys,
            func: make_path(path, &func_name),
            is_async: sig.asyncness.is_some(),
            arg_names,
            arg_tys,
            call_params,
            has_ret: get_return_type(&sig.output).is_some(),
            ret_owns: wit_func.result_owns,
        }
    }
    /// The guest's resources, which the exports component holds handles to: τ, and the Rust
    /// path, for dropping one by its identity.
    fn guest_resources(&self) -> Vec<(proc_macro2::TokenStream, String, syn::Path)> {
        self.types
            .iter()
            .filter(|(module_path, _)| module_path[0] != "exports")
            .flat_map(|(module_path, types)| types.iter().map(move |ty| (module_path, ty)))
            .filter_map(|(module_path, (id, info))| match info {
                TypeInfo::Resource(item) if !self.conversions.contains_key(id) => {
                    let wit = self.wit_type(module_path, *id);
                    let path = make_path(module_path, &item.ident.to_string());
                    Some((crate::traits::resource::ty(&wit), wit.qualified_name, path))
                }
                _ => None,
            })
            .collect()
    }
    fn into_output_file(self) -> File {
        File {
            items: self.output,
            shebang: None,
            attrs: Vec::new(),
        }
    }
}

pub fn get_proxy_path(src_path: &[String]) -> Vec<String> {
    assert!(src_path.len() >= 3);
    let mut res = src_path.to_vec();
    let mut wrapped_idx = 0;
    if res[0] == "exports" {
        res.remove(0);
    } else {
        res.insert(0, "exports".to_string());
        wrapped_idx = 1;
    }
    res[wrapped_idx] = toggle_wrapped_module(&res[wrapped_idx]);
    res
}
