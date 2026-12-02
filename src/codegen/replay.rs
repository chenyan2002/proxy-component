use super::util::{ResourceFuncKind, extract_arg_info, get_return_type};
use super::{ExportFunc, State};
use crate::Mode;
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
    /// The guest's arguments of an import, related into `__params`, against the trace's call
    /// `__e` if there is one (see `trace_expected`): a method's `self`, a borrow of the mock,
    /// first.
    pub fn relate_import_args(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> TokenStream {
        let wit_func = self.expect_wit_func(module_path, resource, &sig.ident);
        let args = extract_arg_info(sig);
        let is_method = matches!(wit_func.kind, Some(ResourceFuncKind::Method));
        let offset = is_method as usize;
        let relate_self = if is_method {
            let resource = resource.unwrap();
            let ty = self.resource_ty(module_path, resource);
            let wit_name = self.resource_wit_name(module_path, resource);
            quote! {
                let __self = trace_expected_arg(&__e, 0).map(|w| __parse(&Type::handle(#wit_name), &w));
                let __v = __relate_resource(&#ty, self.id, true, Sender::Guest, __self.as_ref());
                __params.push(wasm_wave::to_string(&__v).unwrap());
            }
        } else {
            quote! {}
        };
        let arg_names = args.iter().map(|arg| &arg.ident);
        let idx = (0..args.len()).map(|i| i + offset);
        quote! {
            let mut __params: Vec<String> = Vec::new();
            #relate_self
            #(
                __params.push(guest_wave(&#arg_names, trace_expected_arg(&__e, #idx)));
            )*
        }
    }
    /// An import of the main component in replay: Check of the arguments the guest sends, then
    /// Elab of the result from the trace, at once or in its step, as the trace has the call
    /// RETURNED or STARTED.
    pub fn generate_replay_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let func_name = &sig.ident;
        let wit_func = self.expect_wit_func(module_path, resource, func_name);
        let display_name = &wit_func.display_name;
        let is_async = wit_func.is_async;
        let args = extract_arg_info(sig);
        let ret_ty = get_return_type(&sig.output);
        let relate_args = self.relate_import_args(module_path, sig, resource);
        // The streams and futures the guest gives the host, which the trace reads, once the call
        // has bound their labels.
        let moved = self.take_moved_args(&wit_func, &args, |arg| quote! { Replay::consume(#arg) });
        let answer = if is_async {
            quote! {{
                let __cancel = TraceCancel(Some(__id));
                let answer = trace_answer(__id, __answers).await;
                __cancel.done();
                answer
            }}
        } else {
            quote! { trace_return_value(__answers) }
        };
        let ret = if let Some(ret_ty) = ret_ty {
            let elab = match wit_func.constructor_resource() {
                Some(_) => {
                    let wit = resource::wit_type(self, module_path, resource.unwrap());
                    resource::elab_constructor(&wit, quote! { &__label(&__val, false) })
                }
                None => quote! { Replay::replay(&__val) },
            };
            quote! {
                let __wave = __wave.unwrap_or_else(|| {
                    __fail(format!("{} returns a value, the trace has none", #display_name))
                });
                let __val = __parse(&<#ret_ty as ValueTyped>::value_type(), &__wave);
                #elab
            }
        } else {
            quote! {
                if let Some(wave) = __wave {
                    __fail(format!("{} returns nothing, the trace has {wave}", #display_name));
                }
            }
        };
        parse_quote! {
            #[allow(unused_variables)]
            #sig {
                let __id = trace_task_id(Table::Imports);
                let __e = trace_expected(LineKey::Task(__id));
                #relate_args
                let __call = trace_call(Party::Guest, __id, #display_name, #is_async, __params);
                let __answers = proxy::recorder::replay::check(&__call);
                #moved
                let __wave = #answer;
                #ret
            }
        }
    }
    /// Overrides wit-bindgen's `resource_from_raw_`, which the `[dtor]` of a mock calls: the
    /// guest drops a host resource (T-Drop), which replay checks, and fuzz records, or dialog
    /// prints. The drop is one only if Γ still binds the mock. A mock the guest moved to an
    /// import, which drops it when it returns, was consumed by Move; a mock the host lent, which
    /// `SCOPED_ALLOC` drops after the call, lost its binding at `end-scope`; a mock in a value
    /// the guest gave the host, e.g. in a stream, was consumed as the value was related.
    pub fn generate_mock_drop(&self, module_path: &[String], resource: &str) -> syn::ImplItemFn {
        let ty = self.resource_ty(module_path, resource);
        let on_drop = match self.mode {
            Mode::Replay => quote! {
                proxy::recorder::replay::check(&trace_drop(Party::Guest, Table::Imports, __name));
            },
            Mode::Fuzz => quote! {
                proxy::recorder::record::record(&trace_drop(Party::Guest, Table::Imports, __name));
            },
            Mode::Dialog => quote! {
                proxy::util::dialog::print(0, &format!("drop {__name}"));
            },
            Mode::Record => unreachable!("record mode has no mocks"),
        };
        parse_quote! {
            unsafe fn resource_from_raw_(handle: *mut Option<Self>) -> Option<Self> {
                // `None` if `into_inner` moved the resource out: not a drop.
                if let Some(res) = *unsafe { Box::from_raw(handle) } {
                    if proxy::util::gamma::label_of(&#ty, res.id).is_some() {
                        // Synth's Move, which has one answer.
                        let __v = __relate_resource(&#ty, res.id, false, Sender::Guest, None);
                        let __name = format!("#{}", __v.unwrap_handle());
                        #on_drop
                    }
                }
                None
            }
        }
    }
    /// Items the virtualized modes' functions use.
    pub fn replay_defs(&self) -> Vec<Item> {
        let file: syn::File = parse_quote! {
            /// The label of the own handle value a drop has, e.g. `#session-2`.
            #[allow(dead_code)]
            fn __drop_label(handle: &str) -> String {
                let label = handle.strip_prefix('#').unwrap_or(handle);
                if label.starts_with("borrow-") {
                    __fail(format!("the trace drops a borrow, {handle}"));
                }
                label.to_string()
            }
        };
        file.items
    }
    /// The host's drop of a guest resource, whose label is the expression `label` (a `&str`):
    /// Move, then the guest's destructor runs. The type comes from Γ.
    pub fn drop_guest_resource(&self, label: TokenStream) -> TokenStream {
        let arms = self.guest_resources().into_iter().map(|(_, name, path)| {
            quote! {
                #name if matches!(__ty.owner, proxy::util::gamma::Owner::Guest) => {
                    drop(unsafe { #path::from_handle(__id) })
                }
            }
        });
        quote! {{
            let (__ty, __id) = proxy::util::gamma::take(#label);
            #[allow(unreachable_patterns)]
            match __ty.name.as_str() {
                #(#arms)*
                _ => __fail(format!("#{} is a {}, which the host can't drop", #label, __ty.name)),
            }
        }}
    }
    pub fn generate_replay_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let arms = self.export_funcs().into_iter().map(|func| {
            let ExportFunc {
                display_name,
                arg_names,
                arg_tys,
                ..
            } = &func;
            let n = arg_names.len();
            let idx = 0..n;
            // Elab of the arguments, from the trace.
            let args = quote! {
                if args.len() != #n {
                    __fail(format!(
                        "{} takes {} arguments, the trace has {}", #display_name, #n, args.len()
                    ));
                }
                #(
                    let #arg_names: #arg_tys =
                        Replay::replay(&__parse(&<#arg_tys as ValueTyped>::value_type(), &args[#idx]));
                )*
            };
            // The streams and futures the guest returns, which the trace reads, and its
            // resources, which the host keeps, until the trace drops them.
            let after = quote! { Replay::consume(res); };
            // The call's id is the trace's, as the trace makes the call, in its step (see
            // below).
            let call = self.start_call(&func, args, quote! {}, after);
            quote! { #display_name => { #call } }
        });
        let drop = self.drop_guest_resource(quote! { &__drop_label(&label.name) });
        self.generate_start(
            sig,
            quote! {
                while let Some(line) = proxy::recorder::replay::next_host_line() {
                    // A line in step `at` follows the step before it, and takes its own step, as
                    // an export call's arrival does.
                    if let Some(at) = line.at {
                        let step = proxy::conversion::executor::step_after(at - 1).await;
                        assert_eq!(step, at, "replay came to {:?} in step {step}", line.event);
                    }
                    match line.event {
                        Event::Call(Call { id: __id, func, args, .. }) => {
                            match func.as_str() {
                                #(#arms)*
                                _ => __fail(format!("the trace calls {func}, which the guest doesn't export")),
                            }
                        }
                        Event::Drop(label) => #drop,
                        event => unreachable!("`start` doesn't perform {event:?}"),
                    }
                }
            },
        )
    }
}
