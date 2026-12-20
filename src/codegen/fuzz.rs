//! Fuzz and dialog play the host with values they choose: in trace form first, then elaborated
//! with `Relate::elab`, as replay does (see `docs/replay-labels.md`). Both write their session through
//! `proxy:recorder/record`, so that it is a trace replay can check.
use super::util::{ResourceFuncKind, extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::traits::resource;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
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
                let __h = proxy::util::gamma::relate(&#ty, self.id, true, Sender::Guest, None);
                __params.push(format!("#{__h}"));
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
        let ret = match get_return_type(&sig.output) {
            Some(ret_ty) => {
                // A constructor's result is a fresh mock, which needs nothing chosen.
                let (gen_w, elab) = match wit_func.constructor_resource() {
                    Some(_) => {
                        let wit = resource::wit_type(self, module_path, resource.unwrap());
                        let ty = resource::ty(&wit);
                        (
                            quote! { Value::make_handle(proxy::util::gamma::choices(&#ty, false, &[]).remove(0).into()) },
                            resource::elab_constructor(&wit, quote! { &__w.unwrap_handle() }),
                        )
                    }
                    None => (
                        gen_ret(&ret_ty, display_name),
                        quote! { <#ret_ty as Relate>::elab(&__w) },
                    ),
                };
                quote! {
                    let __w: Value = #gen_w;
                    let __ret = wasm_wave::to_string(&__w).unwrap();
                    proxy::recorder::record::record_ret(Some(#display_name), Some(&__ret), false, None);
                    #elab
                }
            }
            None => quote! {
                proxy::recorder::record::record_ret(Some(#display_name), None, false, None);
            },
        };
        parse_quote! {
            #sig {
                #synth_args
                proxy::recorder::record::record_args(Some(#display_name), &__params, false);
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
        let idx = 0..arg_names.len();
        let ret = if *has_ret {
            // The host keeps the resources it gets: Γ names them until it drops them.
            let keep = if *ret_owns {
                quote! { std::mem::forget(res); }
            } else {
                quote! {}
            };
            quote! {
                let res = #func(#(#call_params),*);
                let __ret = wasm_wave::to_string(&Relate::synth(&res, Sender::Guest)).unwrap();
                proxy::recorder::record::record_ret(Some(#display_name), Some(&__ret), true, None);
                #keep
            }
        } else {
            quote! {
                #func(#(#call_params),*);
                proxy::recorder::record::record_ret(Some(#display_name), None, true, None);
            }
        };
        quote! {
            #gen_args
            let __args: Vec<String> = __w.iter().map(|w| wasm_wave::to_string(w).unwrap()).collect();
            proxy::recorder::record::record_args(Some(#display_name), &__args, true);
            #(
                let #arg_names = <#arg_tys as Relate>::elab(&__w[#idx]);
            )*
            #ret
        }
    }
    /// The live guest resources the host could drop, into `__live`: Γ's choices for an own
    /// handle of each guest resource type.
    pub fn live_guest_resources(&self) -> TokenStream {
        let tys = self.guest_resources().into_iter().map(|(ty, _, _)| ty);
        quote! {
            let mut __live: Vec<String> = Vec::new();
            #(__live.extend(proxy::util::gamma::choices(&#tys, false, &[]));)*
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
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    break 'call;
                }
                let __label = u.choose(&__live).unwrap().clone();
                proxy::recorder::record::record_drop(&format!("#{__label}"), true);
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
