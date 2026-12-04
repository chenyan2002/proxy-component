use super::util::{ResourceFuncKind, extract_arg_info, get_return_type, is_wrapped_module};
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
            .map(|(arg, import_arg)| -> syn::Expr {
                let ident = &arg.ident;
                if import_arg.is_borrowed {
                    parse_quote! { &#ident }
                } else {
                    parse_quote! { #ident }
                }
            });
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
        let is_export = !is_wrapped_module(&module_path[1]);
        // The imports component sees the guest's calls, and the exports component the host's.
        let (args_sender, ret_sender) = if is_export {
            (quote! { Sender::Host }, quote! { Sender::Guest })
        } else {
            (quote! { Sender::Guest }, quote! { Sender::Host })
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
        let display_name = &wit_func.display_name;
        // Times the call alone, without the value conversions around it.
        let record_ret = if get_return_type(&sig.output).is_none() {
            quote! {
                let __start = proxy::recorder::record::now();
                #func(#(#call_args),*);
                let __time = proxy::recorder::record::now() - __start;
                proxy::recorder::record::record_ret(Some(#display_name), None, #is_export, Some(__time));
            }
        } else {
            quote! {
               let __start = proxy::recorder::record::now();
               let res = #func(#(#call_args),*);
               let __time = proxy::recorder::record::now() - __start;
               let wave_res = wasm_wave::to_string(&Relate::synth(&res, #ret_sender)).unwrap();
               proxy::recorder::record::record_ret(Some(#display_name), Some(&wave_res), #is_export, Some(__time));
               #res
            }
        };
        parse_quote! {
            #sig {
                let #is_mut params: Vec<String> = #init_vec;
                #(
                    let #arg_names = #arg_names.to_proxy();
                    params.push(wasm_wave::to_string(&Relate::synth(&#arg_names, #args_sender)).unwrap());
                )*
                proxy::recorder::record::record_args(Some(#display_name), &params, #is_export);
                #record_ret
            }
        }
    }
    /// Overrides wit-bindgen's `resource_from_raw_`, which the `[dtor]` of an exported resource
    /// calls, to record its drop before the actual drop. The drop is a Move to the owner by the
    /// side holding it: the guest in the imports component, the host in the exports component.
    pub fn generate_record_drop(&self, module_path: &[String], _resource: &str) -> syn::ImplItemFn {
        let is_export = !is_wrapped_module(&module_path[1]);
        let sender = if is_export {
            quote! { Sender::Host }
        } else {
            quote! { Sender::Guest }
        };
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out, e.g. to pass it on: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    let wave = wasm_wave::to_string(&Relate::synth(&res, #sender)).unwrap();
                    proxy::recorder::record::record_drop(&wave, #is_export);
                    drop(res);
                }
                None
            }
        }
    }
}
