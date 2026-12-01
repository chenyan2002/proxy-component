//! Fuzz and dialog play the host with values they choose: in trace form first, then elaborated
//! with `ToRust`, as replay does (see `docs/replay-labels.md`). Fuzz writes its session through
//! `proxy:recorder/record`, so that it is a trace replay can check; dialog prints it.
use super::util::{ResourceFuncKind, extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::Mode;
use crate::traits::resource;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    /// Reports a call, whose arguments are the `&[String]` expression `args`: fuzz records it,
    /// dialog prints it.
    fn report_call(&self, is_export: bool, name: &str, args: TokenStream) -> TokenStream {
        match self.mode {
            Mode::Fuzz => quote! {
                proxy::recorder::record::record_args(Some(#name), #args, #is_export);
            },
            Mode::Dialog => {
                let kind = if is_export { "export" } else { "import" };
                quote! {
                    proxy::util::dialog::print(0, &format!("{}: {}({})", #kind, #name, (#args).join(", ")));
                }
            }
            Mode::Record | Mode::Replay => unreachable!(),
        }
    }
    /// Reports what a call returns, the `Option<String>` expression `ret`.
    fn report_ret(&self, is_export: bool, name: &str, ret: TokenStream) -> TokenStream {
        match self.mode {
            Mode::Fuzz => quote! {
                proxy::recorder::record::record_ret(Some(#name), (#ret).as_deref(), #is_export);
            },
            Mode::Dialog => quote! {
                if let Some(ret) = #ret {
                    proxy::util::dialog::print(0, &format!("ret: {ret}"));
                }
            },
            Mode::Record | Mode::Replay => unreachable!(),
        }
    }
    /// Reports a drop of the handle value `handle`, a `&str` expression, by the host
    /// (`is_export`) or the guest.
    pub fn report_drop(&self, handle: TokenStream, is_export: bool) -> TokenStream {
        match self.mode {
            Mode::Fuzz => quote! { proxy::recorder::record::record_drop(#handle, #is_export); },
            Mode::Dialog => quote! { proxy::util::dialog::print(0, &format!("drop {}", #handle)); },
            Mode::Record | Mode::Replay => unreachable!(),
        }
    }
    /// Synth of the arguments the guest sends to an import, into `__params`.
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
    /// An import of the main component in fuzz and dialog: Synth of the guest's arguments, then
    /// a result in trace form from `gen_ret`, which Elab turns into the import's result.
    /// `gen_ret` gets the result's Rust type, and makes a `Value`.
    pub fn generate_chosen_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
        gen_ret: impl Fn(&syn::Type, &str) -> TokenStream,
    ) -> syn::ImplItemFn {
        let wit_func = self.expect_wit_func(module_path, resource, &sig.ident);
        let display_name = &wit_func.display_name;
        let synth_args = self.synth_import_args(module_path, sig, resource);
        let report_call = self.report_call(false, display_name, quote! { &__params });
        let ret = match get_return_type(&sig.output) {
            Some(ret_ty) => {
                // A constructor's result is a fresh mock, which needs nothing chosen.
                let (gen_w, elab) = match wit_func.constructor_resource() {
                    Some(_) => {
                        let wit = resource::wit_type(self, module_path, resource.unwrap());
                        let ty = resource::ty(&wit);
                        (
                            quote! { __handle_value(false, &proxy::util::gamma::fresh(&#ty)) },
                            resource::elab_constructor(&wit, quote! { &__label(&__w, false) }),
                        )
                    }
                    None => (gen_ret(&ret_ty, display_name), quote! { __w.to_rust() }),
                };
                let report_ret = self.report_ret(
                    false,
                    display_name,
                    quote! { Some(wasm_wave::to_string(&__w).unwrap()) },
                );
                quote! {
                    let __w: Value = #gen_w;
                    #report_ret
                    #elab
                }
            }
            None => self.report_ret(false, display_name, quote! { None::<String> }),
        };
        parse_quote! {
            #sig {
                #synth_args
                #report_call
                #ret
            }
        }
    }
    pub fn generate_fuzz_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        self.generate_chosen_import_func(module_path, sig, resource, |ret_ty, name| {
            quote! {{
                // Seeded by the call, so that the same call gets the same result.
                let mut __buf = __params.join(",");
                __buf += #name;
                let mut __u = Unstructured::new(__buf.as_bytes());
                let mut __g = Generator { u: &mut __u, used: Vec::new() };
                <#ret_ty as Generate>::generate(&mut __g)
                    .unwrap_or_else(|_| __fail(format!("no result for {}", #name)))
            }}
        })
    }
    /// Calls an export with the arguments in trace form `gen_args` makes, as `__w: Vec<Value>`.
    /// It reports the call, elaborates the arguments, calls the export, and reports its result.
    /// `gen_args` changes nothing in Γ, so it skips the call, by breaking out of `'call`, when
    /// it can't make the arguments, e.g. for want of a live guest resource.
    pub(super) fn call_export(&self, func: &ExportFunc, gen_args: TokenStream) -> TokenStream {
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
        let report_call = self.report_call(true, display_name, quote! { &__args });
        let idx = 0..arg_names.len();
        let ret = if *has_ret {
            let report_ret = self.report_ret(
                true,
                display_name,
                quote! { Some(wasm_wave::to_string(&Relate::synth(&res, Sender::Guest)).unwrap()) },
            );
            // The host keeps the resources it gets: Γ names them until it drops them.
            let keep = if *ret_owns {
                quote! { std::mem::forget(res); }
            } else {
                quote! {}
            };
            quote! {
                let res = #func(#(#call_params),*);
                #report_ret
                #keep
            }
        } else {
            let report_ret = self.report_ret(true, display_name, quote! { None::<String> });
            quote! {
                #func(#(#call_params),*);
                #report_ret
            }
        };
        quote! {
            #gen_args
            let __args: Vec<String> = __w.iter().map(|w| wasm_wave::to_string(w).unwrap()).collect();
            #report_call
            #(
                let #arg_names: #arg_tys = __w[#idx].to_rust();
            )*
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
                let arg_tys = &func.arg_tys;
                let gen_args = quote! {
                    let mut __g = Generator { u: &mut u, used: Vec::new() };
                    let __w: Vec<Value> = vec![#(
                        match <#arg_tys as Generate>::generate(&mut __g) {
                            Ok(w) => w,
                            Err(_) => break 'call,
                        }
                    ),*];
                };
                self.call_export(func, gen_args)
            })
            .collect();
        if !self.guest_resources().is_empty() {
            let live = self.live_guest_resources();
            let report = self.report_drop(quote! { &format!("#{__label}") }, true);
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    break 'call;
                }
                let __label = u.choose(&__live).unwrap().clone();
                #report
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
