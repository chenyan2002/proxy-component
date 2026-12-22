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
                __gamma::relate(&#ty, self.id, true, Sender::Guest, Some(&__e.unwrap_handle()), None);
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
                    resource::elab_constructor(&wit, quote! { &__val.unwrap_handle() })
                }
                None => quote! { <#ret_ty as Relate>::elab(&__val) },
            };
            quote! {
                let __wave = __ret.unwrap_or_else(|| {
                    __fail(format!("{} returns a value, the trace has none", #display_name))
                });
                let __val = __parse(&<#ret_ty as ValueTyped>::value_type(), &__wave);
                #elab
            }
        } else {
            quote! {
                if let Some(wave) = __ret {
                    __fail(format!("{} returns nothing, the trace has {wave}", #display_name));
                }
            }
        };
        // The trace answers, at once or, for an async function, once the replay reaches it.
        let answer = match sig.asyncness {
            Some(_) => quote! { __call.ret().await },
            None => quote! { __call.ret_sync() },
        };
        parse_quote! {
            #sig {
                let __call = abi_proxy::component::replay_call::<Io>(#display_name);
                let __args = &__call.args;
                if __args.len() != #n {
                    __fail(format!(
                        "{} takes {} arguments, the trace has {}", #display_name, #n, __args.len()
                    ));
                }
                #check_self
                #(
                    Relate::check(&#arg_names, &__parse(&<#arg_tys as ValueTyped>::value_type(), &__args[#idx]));
                )*
                let __ret = #answer;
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
                    if __gamma::label_of(&__gamma::Kind::Resource(#ty), __gamma::Location::ProxyHandle(res.id)).is_some() {
                        let __e = __parse(&Type::handle(#wit_name), &abi_proxy::component::replay_guest_drop::<Io>());
                        __gamma::relate(&#ty, res.id, false, Sender::Guest, Some(&__e.unwrap_handle()), None);
                    }
                }
                None
            }
        }
    }
    /// The same override in fuzz and dialog, which report the drop.
    pub fn generate_synth_drop(&self, module_path: &[String], resource: &str) -> syn::ImplItemFn {
        let ty = self.resource_ty(module_path, resource);
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    if proxy::util::gamma::label_of(&#ty, res.id).is_some() {
                        let __h = proxy::util::gamma::relate(&#ty, res.id, false, Sender::Guest, None);
                        proxy::recorder::record::record_drop(&format!("#{__h}"), false);
                    }
                }
                None
            }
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
        };
        file.items
    }
    /// The host's drop of a guest resource, whose own handle value is the expression `handle`
    /// (a `&str`): Γ's `take` applies Move, and gives the type, which is the guest's; then the
    /// guest's destructor runs.
    pub fn drop_guest_resource(&self, handle: TokenStream) -> TokenStream {
        let arms = self.guest_resources().into_iter().map(|(_, name, path)| {
            quote! {
                #name => drop(unsafe { #path::from_handle(__id) }),
            }
        });
        quote! {{
            let (__ty, __id) = __gamma::take(#handle);
            match __ty.name.as_str() {
                #(#arms)*
                _ => unreachable!(),
            }
        }}
    }
    /// Replay: does what `export-replay` gives, as soon as the trace reaches it: calls each export,
    /// in a task of its own, and checks its result, or drops a guest resource. Then checks that
    /// the run reached the trace's end.
    pub fn generate_replay_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let arms = self.export_funcs().into_iter().map(|func| {
            let ExportFunc {
                display_name,
                func,
                is_async,
                arg_names,
                arg_tys,
                call_params,
                has_ret,
                ret_owns,
                ..
            } = func;
            let n = arg_names.len();
            let idx = 0..n;
            let await_ = is_async.then(|| quote! { .await });
            let relate_ret = if has_ret {
                quote! {
                    let res = #func(#(#call_params),*)#await_;
                    let __wave = expected_ret.unwrap_or_else(|| {
                        __fail(format!("{} returns a value, the trace has none", #display_name))
                    });
                    __check_ret(&res, &__wave);
                    proxy::recorder::export_replay::export_ret(&task);
                }
            } else {
                quote! {
                    #func(#(#call_params),*)#await_;
                    if let Some(wave) = expected_ret {
                        __fail(format!("{} returns nothing, the trace has {wave}", #display_name));
                    }
                    proxy::recorder::export_replay::export_ret(&task);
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
                    // The host's lends in the arguments are to the task.
                    __set_scope(Some(&task));
                    #(
                        let #arg_names = <#arg_tys as Relate>::elab(
                            &__parse(&<#arg_tys as ValueTyped>::value_type(), &args[#idx]),
                        );
                    )*
                    __set_scope(None);
                    #relate_ret
                    #keep_ret
                }
            }
        });
        // A guest that exports no resource has none for the host to drop.
        let drop = if self.guest_resources().is_empty() {
            quote! {
                __fail(format!("the trace drops {__handle}, but the guest exports no resource"))
            }
        } else {
            let drop = self.drop_guest_resource(
                quote! { &__parse(&Type::handle("resource"), &__handle).unwrap_handle() },
            );
            quote! {
                #drop;
                proxy::recorder::export_replay::host_dropped();
            }
        };
        parse_quote! {
            #sig {
                use proxy::recorder::export_replay::{ExportCall, ExportEvent};
                async fn __call(call: ExportCall) {
                    let ExportCall { task, method, args, expected_ret } = call;
                    match method.as_str() {
                        #(#arms)*
                        _ => __fail(format!("the trace calls {method}, which the guest doesn't export")),
                    }
                    // The mocks the host lent for the call, whose lends the runtime ended at its
                    // `ExportRet`: their drops aren't drops.
                    SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear_scope(&task));
                }
                let mut calls = Vec::new();
                while let Some(event) = proxy::recorder::export_replay::next_export().await {
                    match event {
                        ExportEvent::Call(call) => calls.push(wit_bindgen::spawn_local(__call(call))),
                        ExportEvent::Drop(__handle) => {
                            #drop
                        }
                    }
                }
                for call in calls {
                    call.await;
                }
                proxy::recorder::export_replay::finish();
            }
        }
    }
}
