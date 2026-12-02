use super::util::{ResourceFuncKind, extract_arg_info};
use super::{ExportFunc, State};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    /// Synth of the arguments the guest sends to an import, into `__params`: dialog has no
    /// trace to check them against.
    fn synth_import_args(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> TokenStream {
        let wit_func = self.expect_wit_func(module_path, resource, &sig.ident);
        let args = extract_arg_info(sig);
        let synth_self = if matches!(wit_func.kind, Some(ResourceFuncKind::Method)) {
            let ty = self.resource_ty(module_path, resource.unwrap());
            quote! {
                let __v = __relate_resource(&#ty, self.id, true, Sender::Guest, None);
                __params.push(wasm_wave::to_string(&__v).unwrap());
            }
        } else {
            quote! {}
        };
        let arg_names = args.iter().map(|arg| &arg.ident);
        quote! {
            let mut __params: Vec<String> = Vec::new();
            #synth_self
            #(
                __params.push(wasm_wave::to_string(&Relate::synth(&#arg_names, Sender::Guest)).unwrap());
            )*
        }
    }
    pub fn generate_dialog_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let wit_func = self.expect_wit_func(module_path, resource, &sig.ident);
        let display_name = &wit_func.display_name;
        let args = extract_arg_info(sig);
        let synth_args = self.synth_import_args(module_path, sig, resource);
        // The streams and futures the guest gives the host, whose reading the user decides.
        let moved = self.take_moved_args(&wit_func, &args, |arg| quote! { Replay::consume(#arg) });
        let ret_name = wit_func.result.clone().unwrap_or_default();
        let result = self.chosen_result(module_path, sig, resource, |ret_ty| {
            quote! {{
                proxy::util::dialog::print(0, &format!("return type: {}", #ret_name));
                // The host's results don't contain the guest's resources, so there is one.
                <#ret_ty as Dialog>::read_value(0, &mut Vec::new()).unwrap()
            }}
        });
        // Async imports return at once.
        let ret = match result {
            Some((gen_w, elab)) => quote! {
                let __w: Value = #gen_w;
                proxy::util::dialog::print(0, &format!("ret: {}", wasm_wave::to_string(&__w).unwrap()));
                #elab
            },
            None => quote! {},
        };
        parse_quote! {
            #[allow(unused_variables)]
            #sig {
                #synth_args
                proxy::util::dialog::print(0, &format!("import: {}({})", #display_name, __params.join(", ")));
                #moved
                #ret
            }
        }
    }
    pub fn generate_dialog_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let funcs = self.export_funcs();
        let mut display_names: Vec<String> = funcs.iter().map(|f| f.display_name.clone()).collect();
        let mut arms: Vec<_> = funcs
            .iter()
            .map(|func| {
                let call = func.call();
                let ExportFunc {
                    display_name,
                    arg_names,
                    arg_wit_tys,
                    arg_tys,
                    has_ret,
                    ..
                } = func;
                let idx = 0..arg_names.len();
                // The result, as the mocks print theirs; then the streams and futures in it,
                // whose reading the user decides, and its resources, which the host keeps.
                let print_ret = if *has_ret {
                    quote! {
                        let __ret = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest)).unwrap();
                        proxy::util::dialog::print(0, &format!("ret: {__ret}"));
                    }
                } else {
                    quote! {}
                };
                quote! {
                    proxy::util::dialog::print(0, &format!("call export func {}", #display_name));
                    let mut __used = Vec::new();
                    // In trace form, which changes nothing: the call is skipped if the user
                    // can't make them, for want of a live guest resource.
                    let __w: Vec<Value> = vec![#({
                        proxy::util::dialog::print(0, &format!("provide argument for {}: {}", stringify!(#arg_names), #arg_wit_tys));
                        match <#arg_tys as Dialog>::read_value(0, &mut __used) {
                            Some(w) => w,
                            None => break 'call,
                        }
                    }),*];
                    let __params: Vec<String> = __w.iter().map(|w| wasm_wave::to_string(w).unwrap()).collect();
                    proxy::util::dialog::print(0, &format!("export: {}({})", #display_name, __params.join(", ")));
                    let res = {
                        #(
                            let #arg_names: #arg_tys = Replay::replay(&__w[#idx]);
                        )*
                        #call
                    };
                    #print_ret
                    Replay::consume(res);
                }
            })
            .collect();
        if !self.guest_resources().is_empty() {
            display_names.push("Drop a resource".to_string());
            let live = self.live_guest_resources();
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    proxy::util::dialog::print(0, "No resource of the guest is live");
                    break 'call;
                }
                let i = proxy::util::dialog::read_select(0, "Select a resource to drop", &__live) as usize;
                let __label = __live[i].clone();
                proxy::util::dialog::print(0, &format!("drop #{__label}"));
                #drop
            });
        }
        let idxs = 1..=arms.len();
        self.generate_start(
            sig,
            quote! {
                let display_names = ["All done".to_string(), #(#display_names.to_string()),*];
                'dialog: loop {
                    let idx = proxy::util::dialog::read_select(0, "Select an export function to call", &display_names) as usize;
                    'call: {
                        match idx {
                            0 => break 'dialog,
                            #(#idxs => { #arms })*
                            _ => unreachable!(),
                        }
                    }
                    // The resources the host lent for the call
                    proxy::util::gamma::end_scope();
                    SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                    // The user is done with the streams and futures of this call, e.g. the
                    // stream it returned, before choosing the next one: the jobs of this
                    // component, then the imports component's, whose executor runs until then,
                    // as this component's jobs may need the guest, and the guest the imports
                    // component's jobs.
                    join_spawned().await;
                    proxy::conversion::executor::stop();
                    __executor.await;
                    __executor = wit_bindgen::spawn_local(proxy::conversion::executor::run());
                }
            },
        )
    }
}
