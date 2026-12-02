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
                } else if is_option_of_ref(&import_arg.ty) {
                    // E.g. `Option<&str>` of an `Option<String>`, or `Option<&T>` of an `Option<T>`.
                    parse_quote! { #ident.as_ref().map(std::borrow::Borrow::borrow) }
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
        // The imports component sees the guest's calls, and the exports component the host's.
        let is_export = !is_wrapped_module(&module_path[1]);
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
        let is_async = wit_func.is_async;
        // The host calls the exports, which the exports component numbers, and the guest the
        // imports, which the imports component numbers.
        let is_import = is_wrapped_module(&module_path[1]);
        let (table, caller, callee) = if is_import {
            (quote! { Imports }, quote! { Guest }, quote! { Host })
        } else {
            (quote! { Exports }, quote! { Host }, quote! { Guest })
        };
        let call = quote! { #func(#(#call_args),*) };
        let (record_call, call) = match (is_import, is_async) {
            (true, false) => (quote! { None }, quote! { (#call, None) }),
            // The host's result, at once (RETURNED), or in the step of the executor's run in which
            // it completed (see `host_result`).
            (true, true) => (
                quote! { None },
                quote! {{
                    let __cancel = TraceCancel(Some(__id));
                    let res = host_result(__id, async move { #call.await }).await;
                    __cancel.done();
                    res
                }},
            ),
            // An export call's arrival is a step, as in fuzz and replay modes.
            (false, false) => (
                quote! { Some(proxy::conversion::executor::step()) },
                quote! { (#call, None) },
            ),
            (false, true) => (
                quote! { Some(proxy::conversion::executor::step()) },
                quote! { (call_export_recorded(__id, #call).await, None) },
            ),
        };
        let record_ret = if get_return_type(&sig.output).is_none() {
            quote! {
                let ((), __at) = #call;
                proxy::recorder::record::record(&Line { at: __at, ..trace_return(Party::#callee, __id, None) });
            }
        } else {
            quote! {
               let (res, __at) = #call;
               let wave_res = wasm_wave::to_string(&Relate::synth(&res, #ret_sender)).unwrap();
               proxy::recorder::record::record(&Line { at: __at, ..trace_return(Party::#callee, __id, Some(wave_res)) });
               SENDER.set(Party::#callee);
               #res
            }
        };
        parse_quote! {
            #sig {
                let __id = trace_task_id(Table::#table);
                let #is_mut params: Vec<String> = #init_vec;
                SENDER.set(Party::#caller);
                #(
                    let #arg_names = #arg_names.to_proxy();
                    params.push(wasm_wave::to_string(&Relate::synth(&#arg_names, #args_sender)).unwrap());
                )*
                let __at: Option<u32> = #record_call;
                proxy::recorder::record::record(&Line {
                    at: __at,
                    ..trace_call(Party::#caller, __id, #display_name, #is_async, params)
                });
                #record_ret
            }
        }
    }
    /// Overrides wit-bindgen's `resource_from_raw_`, which the `[dtor]` of an exported resource
    /// calls, to record the drop of the resource in `module_path` before the actual drop: by the
    /// guest, of a host resource the imports component wraps, or by the host, of a resource of
    /// the guest, which the exports component wraps. The drop is a Move to the owner by the side
    /// holding it, which gives its label.
    pub fn generate_record_drop(&self, module_path: &[String], _resource: &str) -> syn::ImplItemFn {
        let (by, table, sender) = if is_wrapped_module(&module_path[1]) {
            (quote! { Guest }, quote! { Imports }, quote! { Sender::Guest })
        } else {
            (quote! { Host }, quote! { Exports }, quote! { Sender::Host })
        };
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out, e.g. to pass it on: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    let name = format!("#{}", Relate::synth(&res, #sender).unwrap_handle());
                    proxy::recorder::record::record(&trace_drop(Party::#by, Table::#table, name));
                    drop(res);
                }
                None
            }
        }
    }
}

/// Whether `ty` is an `Option` of a reference, e.g. `Option<&str>`, as wit-bindgen borrows inside
/// an `option` the parameters of imports.
fn is_option_of_ref(ty: &syn::Type) -> bool {
    let syn::Type::Path(path) = ty else {
        return false;
    };
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
        return false;
    };
    segment.ident == "Option"
        && matches!(args.args.first(), Some(syn::GenericArgument::Type(syn::Type::Reference(_))))
}
