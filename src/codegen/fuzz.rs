//! Fuzz and dialog play the host with values they choose: in trace form first, then elaborated
//! with `Replay`, as replay does (see `docs/replay-labels.md`). Fuzz writes its session through
//! `proxy:recorder/record`, so that it is a trace replay can check; dialog prints it.
use super::util::{extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::traits::resource;
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    /// The result of an import in fuzz and dialog: the trace form `__w`, from `gen_ret`, which
    /// gets the result's Rust type, and a fresh mock for a constructor, which needs nothing
    /// chosen; and its Elab. `None` if the import returns nothing.
    pub(super) fn chosen_result(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
        gen_ret: impl Fn(&syn::Type) -> TokenStream,
    ) -> Option<(TokenStream, TokenStream)> {
        let wit_func = self.expect_wit_func(module_path, resource, &sig.ident);
        let ret_ty = get_return_type(&sig.output)?;
        Some(match wit_func.constructor_resource() {
            Some(_) => {
                let wit = resource::wit_type(self, module_path, resource.unwrap());
                let ty = resource::ty(&wit);
                (
                    quote! { __handle_value(false, &proxy::util::gamma::fresh(&#ty)) },
                    resource::elab_constructor(&wit, quote! { &__label(&__w, false) }),
                )
            }
            None => (gen_ret(&ret_ty), quote! { Replay::replay(&__w) }),
        })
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
        let args = extract_arg_info(sig);
        // Synth of the guest's arguments: fuzz has no trace to check them against.
        let relate_args = self.relate_import_args(module_path, sig, resource);
        // The streams and futures the guest gives the host, which the host reads or drops.
        let moved = self.take_moved_args(&wit_func, &args, |arg| quote! { Replay::consume(#arg) });
        let is_async = wit_func.is_async;
        // When an async import returns: at once (RETURNED), or after the executor ran a few
        // times (STARTED), in whose last run the `return` happens. Random for each call, rather
        // than drawn from its arguments, as the same call may take its time differently.
        let delay = if is_async {
            quote! {
                let __random = proxy::util::debug::get_random();
                let __runs = Unstructured::new(&__random).int_in_range(0..=3u8).unwrap_or(0);
                let __at = if __runs > 0 {
                    proxy::recorder::record::record(&Line { by: Party::Host, at: None, event: Event::Started(__id) });
                    let __cancel = TraceCancel(Some(__id));
                    let at = wait_for_runs(__runs as u32).await;
                    __cancel.done();
                    Some(at)
                } else {
                    None
                };
            }
        } else {
            quote! { let __at: Option<u32> = None; }
        };
        let result = self.chosen_result(module_path, sig, resource, |ret_ty| {
            quote! {{
                // Drawn from the arguments, so that the same call gets the same result (see
                // `fuzz_data`).
                let __data = fuzz_data(&(__params.join(",") + #display_name));
                let mut __u = Unstructured::new(&__data);
                let mut __g = Generator { u: &mut __u, used: Vec::new() };
                <#ret_ty as Generate>::generate(&mut __g)
                    .unwrap_or_else(|_| __fail(format!("no result for {}", #display_name)))
            }}
        });
        let ret = match result {
            Some((gen_w, elab)) => quote! {
                let __w: Value = #gen_w;
                let __ret = wasm_wave::to_string(&__w).unwrap();
                proxy::recorder::record::record(&Line { at: __at, ..trace_return(Party::Host, __id, Some(__ret)) });
                #elab
            },
            None => quote! {
                proxy::recorder::record::record(&Line { at: __at, ..trace_return(Party::Host, __id, None) });
            },
        };
        parse_quote! {
            #[allow(unused_variables)]
            #sig {
                let __id = trace_task_id(Table::Imports);
                let __e = trace_expected(LineKey::Task(__id));
                #relate_args
                proxy::recorder::record::record(&trace_call(Party::Guest, __id, #display_name, #is_async, __params.clone()));
                #moved
                #delay
                #ret
            }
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
                    display_name,
                    arg_names,
                    arg_tys,
                    is_async,
                    ..
                } = func;
                let idx = 0..arg_names.len();
                // The arguments in trace form, which change nothing: the call is skipped if
                // they can't be made, e.g. for want of a live guest resource. Then the guest,
                // and the host's background work, run a few steps before the call, as they do
                // before replay's, in the steps the trace has; and the arguments are elaborated,
                // as replay elaborates them from the trace once it is in the call's step, so
                // that the jobs of their streams and futures come after the call that hands
                // them out.
                let args = quote! {
                    #(
                        let #arg_names: #arg_tys = Replay::replay(&__w[#idx]);
                    )*
                };
                let before = quote! {
                    let __id = trace_task_id(Table::Exports);
                    let __params: Vec<String> = __w.iter().map(|w| wasm_wave::to_string(w).unwrap()).collect();
                    proxy::recorder::record::record(&Line {
                        at: Some(__at),
                        ..trace_call(Party::Host, __id, #display_name, #is_async, __params)
                    });
                };
                // The streams and futures the guest returns, which the host reads or drops, and
                // its resources, which the host keeps, until it drops them.
                let after = quote! { Replay::consume(res); };
                let call = self.start_call(func, args, before, after);
                quote! {
                    let __w: Vec<Value> = {
                        let mut __g = Generator { u: &mut u, used: Vec::new() };
                        vec![#(
                            match <#arg_tys as Generate>::generate(&mut __g) {
                                Ok(w) => w,
                                Err(_) => break 'call,
                            }
                        ),*]
                    };
                    let __runs = u.int_in_range(0..=3u8).unwrap() as u32;
                    let __at = proxy::conversion::executor::step_after(proxy::conversion::executor::current_step() + __runs).await;
                    #call
                }
            })
            .collect();
        if !self.guest_resources().is_empty() {
            // The host's drop of a resource of the guest, which takes a step, as an export
            // call does.
            let live = self.live_guest_resources();
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    break 'call;
                }
                let __label = u.choose(&__live).unwrap().clone();
                let __at = proxy::conversion::executor::step();
                let __line = trace_drop(Party::Host, TRACE_TABLE, format!("#{__label}"));
                proxy::recorder::record::record(&Line { at: Some(__at), ..__line });
                #drop
            });
        }
        let n = arms.len();
        let idxs = 1..=n;
        self.generate_start(
            sig,
            quote! {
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
                }
            },
        )
    }
}
