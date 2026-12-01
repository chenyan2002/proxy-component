use super::util::{ResourceFuncKind, extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::traits::resource;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Item, Signature, parse_quote};

impl State {
    /// τ of the Rust resource `resource` of `module_path`.
    pub fn resource_ty(&self, module_path: &[String], resource: &str) -> TokenStream {
        resource::ty(&resource::wit_type(self, module_path, resource))
    }
    /// The WIT name of the Rust resource `resource` of `module_path`, e.g. `counter`.
    fn resource_wit_name(&self, module_path: &[String], resource: &str) -> String {
        resource::wit_type(self, module_path, resource).name
    }
    /// An import of the main component in replay: Check of the arguments the guest sends, then
    /// Elab of the result from the trace.
    pub fn generate_replay_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let func_name = &sig.ident;
        let wit_func = self.expect_wit_func(module_path, resource, func_name);
        let display_name = &wit_func.display_name;
        let args = extract_arg_info(sig);
        let ret_ty = get_return_type(&sig.output);
        let is_method = matches!(wit_func.kind, Some(ResourceFuncKind::Method));
        let offset = is_method as usize;
        let n = args.len() + offset;
        // A method's `self` is a borrow of the mock.
        let check_self = if is_method {
            let resource = resource.unwrap();
            let ty = self.resource_ty(module_path, resource);
            let wit_name = self.resource_wit_name(module_path, resource);
            quote! {
                let __e = __parse(&Type::handle(#wit_name), &__args[0]);
                __relate_resource(&#ty, self.id, true, Sender::Guest, Some(&__e));
            }
        } else {
            quote! {}
        };
        let arg_names = args.iter().map(|arg| &arg.ident);
        let arg_tys = args.iter().map(|arg| &arg.ty);
        let idx = (0..args.len()).map(|i| i + offset);
        let ret = if let Some(ret_ty) = ret_ty {
            let elab = match wit_func.constructor_resource() {
                Some(_) => {
                    let wit = resource::wit_type(self, module_path, resource.unwrap());
                    resource::elab_constructor(&wit, quote! { &__label(&__val, false) })
                }
                None => quote! { __val.to_rust() },
            };
            quote! {
                let __wave = proxy::recorder::replay::import_ret().unwrap_or_else(|| {
                    __fail(format!("{} returns a value, the trace has none", #display_name))
                });
                let __val = __parse(&<#ret_ty as ValueTyped>::value_type(), &__wave);
                #elab
            }
        } else {
            quote! {
                if let Some(wave) = proxy::recorder::replay::import_ret() {
                    __fail(format!("{} returns nothing, the trace has {wave}", #display_name));
                }
            }
        };
        parse_quote! {
            #sig {
                let __args = proxy::recorder::replay::import_args(#display_name);
                if __args.len() != #n {
                    __fail(format!(
                        "{} takes {} arguments, the trace has {}", #display_name, #n, __args.len()
                    ));
                }
                #check_self
                #(
                    Relate::check(&#arg_names, &__parse(&<#arg_tys as ValueTyped>::value_type(), &__args[#idx]));
                )*
                #ret
            }
        }
    }
    /// Overrides wit-bindgen's `resource_from_raw_`, which the `[dtor]` of a mock calls: the
    /// guest drops a host resource (T-Drop), which the trace must have. The drop is one only if
    /// Γ still binds the mock. A mock the guest moved to an import, which drops it when it
    /// returns, was consumed by Move; a mock the host lent, which `SCOPED_ALLOC` drops after
    /// the call, lost its binding at `end-scope`.
    pub fn generate_replay_drop(&self, module_path: &[String], resource: &str) -> syn::ImplItemFn {
        let ty = self.resource_ty(module_path, resource);
        let wit_name = self.resource_wit_name(module_path, resource);
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    if proxy::util::gamma::label_of(&#ty, res.id).is_some() {
                        let __e = __parse(&Type::handle(#wit_name), &proxy::recorder::replay::import_drop());
                        __relate_resource(&#ty, res.id, false, Sender::Guest, Some(&__e));
                    }
                }
                None
            }
        }
    }
    /// The same override in fuzz and dialog, which print the drop.
    pub fn generate_synth_drop(&self, module_path: &[String], resource: &str) -> syn::ImplItemFn {
        let ty = self.resource_ty(module_path, resource);
        let print = self.print(quote! { &format!("drop {}", wasm_wave::to_string(&__v).unwrap()) });
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    if proxy::util::gamma::label_of(&#ty, res.id).is_some() {
                        let __v = __relate_resource(&#ty, res.id, false, Sender::Guest, None);
                        #print;
                    }
                }
                None
            }
        }
    }
    /// Prints a `&str` in fuzz and dialog.
    pub fn print(&self, msg: TokenStream) -> TokenStream {
        match self.mode {
            crate::Mode::Dialog => quote! { proxy::util::dialog::print(0, #msg) },
            _ => quote! { proxy::util::debug::print(#msg) },
        }
    }
    /// Items the virtualized modes' functions use.
    pub fn replay_defs(&self) -> Vec<Item> {
        let file: syn::File = parse_quote! {
            /// Check of an export's result against the trace's.
            #[allow(dead_code)]
            fn __check_ret<T: Relate + ValueTyped>(res: &T, wave: &str) {
                res.check(&__parse(&T::value_type(), wave));
            }
            /// The label of the own handle value a drop has, e.g. `#session-2`.
            #[allow(dead_code)]
            fn __drop_label(handle: &str) -> String {
                let label = handle.strip_prefix('#').unwrap_or(handle);
                if label.starts_with("borrow-") {
                    __fail(format!("the trace drops a borrow, {handle}"));
                }
                label.to_string()
            }
        };
        file.items
    }
    /// The host's drop of a guest resource, whose label is the expression `label` (a `&str`):
    /// Move, then the guest's destructor runs. The type comes from Γ.
    pub fn drop_guest_resource(&self, label: TokenStream) -> TokenStream {
        let arms = self.guest_resources().into_iter().map(|(_, name, path)| {
            quote! {
                #name if matches!(__ty.owner, proxy::util::gamma::Owner::Guest) => {
                    drop(unsafe { #path::from_handle(__id) })
                }
            }
        });
        quote! {{
            let (__ty, __id) = proxy::util::gamma::take(#label);
            #[allow(unreachable_patterns)]
            match __ty.name.as_str() {
                #(#arms)*
                _ => __fail(format!("#{} is a {}, which the host can't drop", #label, __ty.name)),
            }
        }}
    }
    pub fn generate_replay_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let arms = self.export_funcs().into_iter().map(|func| {
            let ExportFunc {
                display_name,
                func,
                arg_names,
                arg_tys,
                call_params,
                has_ret,
                ret_owns,
                ..
            } = func;
            let n = arg_names.len();
            let idx = 0..n;
            let relate_ret = if has_ret {
                quote! {
                    let res = #func(#(#call_params),*);
                    let __wave = proxy::recorder::replay::export_ret(#display_name).unwrap_or_else(|| {
                        __fail(format!("{} returns a value, the trace has none", #display_name))
                    });
                    __check_ret(&res, &__wave);
                }
            } else {
                quote! {
                    #func(#(#call_params),*);
                    if let Some(wave) = proxy::recorder::replay::export_ret(#display_name) {
                        __fail(format!("{} returns nothing, the trace has {wave}", #display_name));
                    }
                }
            };
            // The host keeps the resources it gets: Γ names them until the trace drops them.
            let keep_ret = if ret_owns {
                quote! { std::mem::forget(res); }
            } else {
                quote! {}
            };
            quote! {
                #display_name => {
                    if args.len() != #n {
                        __fail(format!(
                            "{} takes {} arguments, the trace has {}", #display_name, #n, args.len()
                        ));
                    }
                    #(
                        let #arg_names: #arg_tys =
                            __parse(&<#arg_tys as ValueTyped>::value_type(), &args[#idx]).to_rust();
                    )*
                    #relate_ret
                    #keep_ret
                }
            }
        });
        let drop = self.drop_guest_resource(quote! { &__drop_label(&__handle) });
        parse_quote! {
            #sig {
                use proxy::recorder::replay::{ExportCall, ExportEvent};
                while let Some(event) = proxy::recorder::replay::replay_export() {
                    match event {
                        ExportEvent::Call(ExportCall { method, args }) => match method.as_str() {
                            #(#arms)*
                            _ => __fail(format!("the trace calls {method}, which the guest doesn't export")),
                        },
                        ExportEvent::Drop(__handle) => #drop,
                    }
                    // The resources the host lent for the call
                    proxy::util::gamma::end_scope();
                    SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                }
            }
        }
    }
}
