use super::util::{ResourceFuncKind, extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::traits::resource;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    /// Synth of the arguments the guest sends to an import, into `__params`, in fuzz and dialog.
    pub fn synth_import_args(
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
    /// The result of a constructor in fuzz and dialog: a fresh mock.
    pub fn elab_fresh_constructor(&self, module_path: &[String], resource: &str) -> TokenStream {
        let wit = resource::wit_type(self, module_path, resource);
        let ty = resource::ty(&wit);
        let elab = resource::elab_constructor(&wit, quote! { &__label });
        quote! {{
            let __label = proxy::util::gamma::fresh(&#ty);
            #elab
        }}
    }
    /// The trace form of an import's result `res`, for printing. A constructor's result is the
    /// mock itself, whose type doesn't say τ.
    pub fn show_import_ret(
        &self,
        module_path: &[String],
        resource: Option<&str>,
        wit_func: &super::wit::WitFunc,
    ) -> TokenStream {
        match wit_func.constructor_resource() {
            Some(_) => {
                let ty = self.resource_ty(module_path, resource.unwrap());
                quote! { __show_resource(&#ty, res.id, false) }
            }
            None => quote! { ToValue::to_value(&res) },
        }
    }
    pub fn generate_fuzz_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let func_name = &sig.ident;
        let wit_func = self.expect_wit_func(module_path, resource, func_name);
        let display_name = &wit_func.display_name;
        let synth_args = self.synth_import_args(module_path, sig, resource);
        let ret = if get_return_type(&sig.output).is_some() {
            let gen_ret = match wit_func.constructor_resource() {
                // A fresh mock, which needs no data.
                Some(_) => self.elab_fresh_constructor(module_path, resource.unwrap()),
                None => quote! {{
                    let mut __buf = __params.join(",");
                    __buf += #display_name;
                    let mut u = Unstructured::new(&__buf.as_bytes());
                    u.arbitrary().unwrap()
                }},
            };
            let show = self.show_import_ret(module_path, resource, &wit_func);
            quote! {
                let res = #gen_ret;
                let res_str = wasm_wave::to_string(&#show).unwrap();
                proxy::util::debug::print(&format!("ret: {}", res_str));
                res
            }
        } else {
            quote! {}
        };
        parse_quote! {
            #sig {
                #synth_args
                proxy::util::debug::print(&format!("import: {}({})", #display_name, __params.join(", ")));
                #ret
            }
        }
    }
    /// Calls an export with the arguments `read_args` makes, Elab with chosen labels, and prints
    /// the call and its result. Breaks out of `'call` if a guest resource it needs isn't live.
    pub(super) fn call_export(&self, func: &ExportFunc, read_args: TokenStream) -> TokenStream {
        let ExportFunc {
            display_name,
            func,
            arg_names,
            call_params,
            has_ret,
            ret_owns,
            guest_args,
            ..
        } = func;
        let print_call = self.print(quote! {
            &format!("export: {}({})", #display_name, __params.join(", "))
        });
        let ret = if *has_ret {
            let print_ret = self.print(quote! {
                &format!("ret: {}", wasm_wave::to_string(&Relate::synth(&res, Sender::Guest)).unwrap())
            });
            // The host keeps the resources it gets: Γ names them until it drops them.
            let keep = if *ret_owns {
                quote! { std::mem::forget(res); }
            } else {
                quote! {}
            };
            quote! {
                let res = #func(#(#call_params),*);
                #print_ret;
                #keep
            }
        } else {
            quote! { #func(#(#call_params),*); }
        };
        let missing = self.print(quote! {
            &format!("skip {}: a resource it takes isn't live", #display_name)
        });
        quote! {
            if false #(|| proxy::util::gamma::live(&#guest_args).is_empty())* {
                #missing;
                break 'call;
            }
            __clear_moved();
            #read_args
            let mut __params: Vec<String> = Vec::new();
            #(
                __params.push(wasm_wave::to_string(&ToValue::to_value(&#arg_names)).unwrap());
            )*
            #print_call;
            #ret
        }
    }
    /// The live guest resources the host could drop, into `__live`.
    pub fn live_guest_resources(&self) -> TokenStream {
        let tys = self.guest_resources().into_iter().map(|(ty, _, _)| ty);
        quote! {
            let mut __live: Vec<String> = Vec::new();
            #(__live.extend(proxy::util::gamma::live(&#tys));)*
        }
    }
    pub fn generate_fuzz_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let funcs = self.export_funcs();
        let mut arms: Vec<_> = funcs
            .iter()
            .map(|func| {
                let ExportFunc {
                    arg_names, arg_tys, ..
                } = func;
                let read_args = quote! {
                    #(
                        let #arg_names: #arg_tys = match u.arbitrary() {
                            Ok(v) => v,
                            Err(_) => break 'call,
                        };
                    )*
                };
                self.call_export(func, read_args)
            })
            .collect();
        if !self.guest_resources().is_empty() {
            let live = self.live_guest_resources();
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    break 'call;
                }
                let __label = u.choose(&__live).unwrap().clone();
                proxy::util::debug::print(&format!("drop #{__label}"));
                #drop
            });
        }
        let n = arms.len();
        let idxs = 1..=n;
        parse_quote! {
            #sig {
                let __buf = proxy::util::debug::get_random();
                let mut u = Unstructured::new(&__buf);
                for _ in 0..10 {
                    let idx = u.int_in_range(1..=#n).unwrap();
                    'call: {
                        match idx {
                            #(#idxs => { #arms })*
                            _ => unreachable!(),
                        }
                    }
                    // The resources the host lent for the call
                    proxy::util::gamma::end_scope();
                    SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
                }
            }
        }
    }
}
