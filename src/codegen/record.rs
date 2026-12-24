use super::util::{ResourceFuncKind, extract_arg_info, get_proxy_path, get_return_type, pass_as};
use super::{Proxy, State};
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
        let await_ = sig.asyncness.map(|_| quote! { .await });
        let is_export = self.proxy == Proxy::Exports;
        let display_name = &wit_func.display_name;
        // The imports component sees the guest's calls, and the exports component the host's:
        // it reports them to the runtime, which the imports component holds.
        // An export call's task is open while the exports component relates its arguments, so
        // that the host's lends in them are to it.
        let (args_sender, ret_sender, args_task, before_args, open, close) = if is_export {
            (
                quote! { Sender::Host },
                quote! { Sender::Guest },
                quote! { Some(&__call) },
                quote! { let __call = proxy::recorder::export_record::open_export(); },
                quote! { proxy::recorder::export_record::export(&__call, #display_name, &params); },
                quote! { proxy::recorder::export_record::export_ret(&__call, __ret.as_deref()) },
            )
        } else {
            (
                quote! { Sender::Guest },
                quote! { Sender::Host },
                quote! { None },
                quote! { abi_proxy::component::begin_work::<Io>(); },
                quote! { let __call = abi_proxy::component::call::<Io>(#display_name, params); },
                quote! { abi_proxy::component::ret::<Io>(&__call, __ret, __called_at, __returned_at) },
            )
        };
        let func: syn::Expr = match (resource.is_some(), &wit_func.kind) {
            (true, Some(ResourceFuncKind::Method)) => parse_quote! { self.#func_name },
            (true, _) => parse_quote! { Self::#func_name },
            (false, _) => {
                syn::parse_str(&format!("{}::{}", import_path.join("::"), func_name)).unwrap()
            }
        };
        // A constructor's result is the import's, which implements the guest's resource.
        let ret = if resource.is_some() && wit_func.is_constructor() {
            quote! { res }
        } else {
            quote! { res.to_proxy(#ret_sender) }
        };
        // Synth: Γ's rules give the labels in the values each side sends.
        let init_vec = if wit_func.is_method() {
            quote! { vec![wasm_wave::to_string(&Relate::synth(&self, #args_sender, #args_task)).unwrap()] }
        } else {
            quote! { Vec::new() }
        };
        let is_mut = if args.is_empty() {
            quote! {}
        } else {
            quote! { mut }
        };
        // The value conversions and the lines around the forwarded call are the recorder's work, and
        // the call is not. A host's call begins the work in `open_export`, and ends it in `export`.
        let (called, returned, ended) = if is_export {
            (
                quote! {},
                quote! { proxy::recorder::export_record::begin_ret(); },
                quote! {},
            )
        } else {
            (
                quote! { let __called_at = abi_proxy::component::end_work::<Io>(); },
                quote! { let __returned_at = abi_proxy::component::begin_work::<Io>(); },
                quote! { abi_proxy::component::end_work::<Io>(); },
            )
        };
        // An export's result is converted before its return is reported: the conversion hands
        // the result's ends to their relays, and the `ExportRet` meets them.
        let convert_ret = if is_export {
            quote! {
                let __out = #ret;
                #close;
                __out
            }
        } else {
            quote! {
                #close;
                let __out = #ret;
                #ended
                __out
            }
        };
        let record_ret = if get_return_type(&sig.output).is_none() {
            quote! {
                #called
                #func(#(#call_args),*)#await_;
                #returned
                let __ret: Option<String> = None;
                #close;
                #ended
            }
        } else {
            quote! {
               #called
               let res = #func(#(#call_args),*)#await_;
               #returned
               let __ret = Some(wasm_wave::to_string(&Relate::synth(&res, #ret_sender, None)).unwrap());
               #convert_ret
            }
        };
        parse_quote! {
            #sig {
                #before_args
                let #is_mut params: Vec<String> = #init_vec;
                #(
                    let #arg_names = #arg_names.to_proxy(#args_sender);
                    params.push(wasm_wave::to_string(&Relate::synth(&#arg_names, #args_sender, #args_task)).unwrap());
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
    pub fn generate_record_drop(&self) -> syn::ImplItemFn {
        let synth =
            |sender| quote! { wasm_wave::to_string(&Relate::synth(&res, #sender, None)).unwrap() };
        let (wave, report, dropped) = if self.proxy == Proxy::Exports {
            (
                synth(quote! { Sender::Host }),
                quote! { proxy::recorder::export_record::host_drop(&wave) },
                quote! { proxy::recorder::export_record::host_dropped() },
            )
        } else {
            let wave = synth(quote! { Sender::Guest });
            (
                quote! { abi_proxy::component::working::<Io, _>(|| #wave) },
                quote! { abi_proxy::component::guest_drop::<Io>(&wave) },
                quote! {},
            )
        };
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out, e.g. to pass it on: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    let wave = #wave;
                    #report;
                    drop(res);
                    #dropped;
                }
                None
            }
        }
    }
}
