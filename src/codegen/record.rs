use super::util::{
    ResourceFuncKind, extract_arg_info, get_return_type, is_wrapped_module, pass_as,
};
use super::{State, get_proxy_path};
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    pub fn generate_record_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let func_name = &sig.ident;
        let wit_func = self.expect_wit_func(module_path, resource, func_name);
        let kind = wit_func.kind;
        let args = extract_arg_info(sig);
        let import_path = get_proxy_path(module_path);
        let import_sig = self
            .find_function(&import_path, resource, func_name)
            .unwrap();
        let import_args = extract_arg_info(import_sig);
        let arg_names = args.iter().map(|arg| &arg.ident);
        let call_args = args
            .iter()
            .zip(import_args.iter())
            .map(|(arg, import_arg)| pass_as(&arg.ident, &import_arg.ty));
        let (func, res): (syn::Expr, _) = match (resource.is_some(), &kind) {
            (true, Some(ResourceFuncKind::Method)) => {
                (parse_quote! { self.#func_name }, quote! { res.to_proxy() })
            }
            (true, Some(ResourceFuncKind::Constructor)) => {
                (parse_quote! { Self::#func_name }, quote! { res })
            }
            (true, None) => (parse_quote! { Self::#func_name }, quote! { res.to_proxy() }),
            (false, _) => (
                syn::parse_str(&format!("{}::{}", import_path.join("::"), func_name)).unwrap(),
                quote! { res.to_proxy() },
            ),
        };
        let await_ = sig.asyncness.map(|_| quote! { .await });
        let is_export = !is_wrapped_module(&module_path[1]);
        let display_name = &wit_func.display_name;
        // The imports component sees the guest's calls, and the exports component the host's:
        // it reports them to the runtime, which the imports component holds.
        // An export call's task is open while the exports component relates its arguments, so
        // that the host's lends in them are to it.
        let (args_sender, ret_sender, before_args, open, close) = if is_export {
            (
                quote! { Sender::Host },
                quote! { Sender::Guest },
                quote! {
                    let __call = proxy::recorder::export_record::open_export();
                    __set_scope(Some(&__call));
                },
                quote! {
                    __set_scope(None);
                    proxy::recorder::export_record::export(&__call, #display_name, &params);
                },
                quote! { proxy::recorder::export_record::export_ret(&__call, __ret.as_deref(), Some(__time)) },
            )
        } else {
            (
                quote! { Sender::Guest },
                quote! { Sender::Host },
                quote! {},
                quote! { let __call = abi_proxy::component::call::<Io>(#display_name, params); },
                quote! { abi_proxy::component::ret::<Io>(&__call, __ret, __time) },
            )
        };
        // An end in a value gets a relay that faces the guest on the other side of its sender.
        let (set_args_sender, set_ret_sender) = if self.has_ends() {
            (
                quote! { __set_sender(#args_sender); },
                quote! { __set_sender(#ret_sender); },
            )
        } else {
            (quote! {}, quote! {})
        };
        // Synth: Γ's rules give the labels in the values each side sends.
        let init_vec = if matches!(kind, Some(ResourceFuncKind::Method)) {
            quote! { vec![wasm_wave::to_string(&Relate::synth(&self, #args_sender)).unwrap()] }
        } else {
            quote! { Vec::new() }
        };
        let is_mut = if args.is_empty() {
            quote! {}
        } else {
            quote! { mut }
        };
        // An export's result is converted before its return is reported: the conversion hands
        // the result's ends to their relays, and the `ExportRet` meets them.
        let convert_ret = if is_export {
            quote! {
                let __out = #res;
                #close;
                __out
            }
        } else {
            quote! {
                #close;
                #res
            }
        };
        // Times the call alone, without the value conversions around it.
        let record_ret = if get_return_type(&sig.output).is_none() {
            quote! {
                let __start = proxy::util::debug::now();
                #func(#(#call_args),*)#await_;
                let __time = proxy::util::debug::now() - __start;
                let __ret: Option<String> = None;
                #close;
            }
        } else {
            quote! {
               let __start = proxy::util::debug::now();
               let res = #func(#(#call_args),*)#await_;
               let __time = proxy::util::debug::now() - __start;
               #set_ret_sender
               let __ret = Some(wasm_wave::to_string(&Relate::synth(&res, #ret_sender)).unwrap());
               #convert_ret
            }
        };
        parse_quote! {
            #sig {
                #before_args
                #set_args_sender
                let #is_mut params: Vec<String> = #init_vec;
                #(
                    let #arg_names = #arg_names.to_proxy();
                    params.push(wasm_wave::to_string(&Relate::synth(&#arg_names, #args_sender)).unwrap());
                )*
                #open
                #record_ret
            }
        }
    }
    /// Overrides wit-bindgen's `resource_from_raw_`, which the `[dtor]` of an exported resource
    /// calls, to record its drop before the actual drop. The drop is a Move to the owner by the
    /// side holding it: the guest in the imports component, the host in the exports component.
    /// The host's runs the guest's destructor in a task of its own, which ends once it returns.
    pub fn generate_record_drop(&self, module_path: &[String], _resource: &str) -> syn::ImplItemFn {
        let is_export = !is_wrapped_module(&module_path[1]);
        let (sender, report, dropped) = if is_export {
            (
                quote! { Sender::Host },
                quote! { proxy::recorder::export_record::host_drop(&wave) },
                quote! { proxy::recorder::export_record::host_dropped() },
            )
        } else {
            (
                quote! { Sender::Guest },
                quote! { abi_proxy::component::guest_drop::<Io>(&wave) },
                quote! {},
            )
        };
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out, e.g. to pass it on: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    let wave = wasm_wave::to_string(&Relate::synth(&res, #sender)).unwrap();
                    #report;
                    drop(res);
                    #dropped;
                }
                None
            }
        }
    }
}
