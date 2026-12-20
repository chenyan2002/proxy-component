//! Streams and futures in a replay's proxies (see `docs/p3-thin-abi.md`, "Replay"): the mocks of
//! `assets/mock*.rs`, which the imports proxy holds for both proxies, and the `Relate` of an
//! end, whose Elab and Check make one. The exports proxy gets the ends it gives the guest, and
//! sends the ones it gets, through `proxy:conversion`.
use super::util::{extract_arg_info, get_return_type, FullTypePath};
use super::{State, EXPORT_RECORD_MODULE, EXPORT_REPLAY_MODULE};
use syn::{parse_quote, visit_mut::VisitMut, Item};

impl State {
    /// Whether the proxy is the imports proxy, which holds the runtime.
    pub fn in_imports(&self) -> bool {
        self.traits.keys().any(|path| {
            let path = path.join("::");
            path == EXPORT_RECORD_MODULE || path == EXPORT_REPLAY_MODULE
        })
    }

    /// The mocks and the traits of the ends, in a replay whose world has streams or futures.
    pub fn mock_items(&self) -> Vec<Item> {
        match self.in_imports() {
            true => self.imports_mocks(),
            false => self.exports_ends(),
        }
    }

    /// The imports proxy's mocks: an end the guest gets is a new pair's readable end, and an
    /// end it sends is the mock's.
    fn imports_mocks(&self) -> Vec<Item> {
        let mut source = include_str!("../../assets/mock.rs").to_string();
        if self.has_streams() {
            source.push_str(include_str!("../../assets/mock_stream.rs"));
        }
        if self.has_futures() {
            source.push_str(include_str!("../../assets/mock_future.rs"));
        }
        let items = syn::parse_file(&source)
            .expect("assets/mock*.rs parse")
            .items;
        let mut res: Vec<Item> = vec![parse_quote! {
            #[allow(dead_code)]
            mod mock { #(#items)* }
        }];
        if self.has_streams() {
            res.push(parse_quote! {
                impl<T> Relate for wit_bindgen::rt::async_support::StreamReader<T>
                where
                    T: bindings::wit_stream::StreamPayload + mock::Item,
                {
                    const HAS: bool = true;
                    /// An end the guest gets: the readable end of a mock's pair.
                    fn elab(e: &Value) -> Self {
                        mock::stream::<T>(&mock::label(Some(e)))
                    }
                    fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
                        let label = mock::label(e);
                        mock::take_stream(self, &label);
                        Value::make_handle(label.into())
                    }
                }
            });
        }
        if self.has_futures() {
            res.push(parse_quote! {
                impl<T> Relate for wit_bindgen::rt::async_support::FutureReader<T>
                where
                    T: bindings::wit_future::FuturePayload + mock::Item,
                {
                    const HAS: bool = true;
                    /// An end the guest gets: the readable end of a mock's pair.
                    fn elab(e: &Value) -> Self {
                        mock::future::<T>(&mock::label(Some(e)))
                    }
                    fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
                        let label = mock::label(e);
                        mock::take_future(self, &label);
                        Value::make_handle(label.into())
                    }
                }
            });
        }
        res
    }

    /// The exports proxy's ends, the imports proxy's mocks': `get-mock-*` gives the end of an
    /// export's argument, and `send-mock-*` takes the end of a result.
    fn exports_ends(&self) -> Vec<Item> {
        let path: Vec<String> = ["proxy", "conversion", "conversion"]
            .map(String::from)
            .into();
        let sigs = self.funcs.get(&path).and_then(|f| f.get(&None));
        let (mut gets, mut get_tys, mut sends, mut send_tys) = (vec![], vec![], vec![], vec![]);
        for sig in sigs.into_iter().flatten() {
            let mut sig = sig.clone();
            FullTypePath { module_path: &path }.visit_signature_mut(&mut sig);
            let name = sig.ident.to_string();
            if name.starts_with("get_mock_stream_") || name.starts_with("get_mock_future_") {
                get_tys.push(get_return_type(&sig.output).unwrap());
                gets.push(sig.ident);
            } else if name.starts_with("send_mock_") {
                send_tys.push(extract_arg_info(&sig).remove(1).ty);
                sends.push(sig.ident);
            }
        }
        let mut res: Vec<Item> = vec![
            parse_quote! {
                /// Elab of an end of an export's argument, of the type `ty`: the imports proxy's mock
                /// gives it.
                #[allow(unused_variables, dead_code)]
                fn __get_end(kind: &str, label: &str, ty: std::any::TypeId) -> Box<dyn std::any::Any> {
                    #(
                        if ty == std::any::TypeId::of::<#get_tys>() {
                            return Box::new(proxy::conversion::conversion::#gets(label));
                        }
                    )*
                    __fail(format!("no {kind} of that payload crosses the proxy"))
                }
            },
            parse_quote! {
                /// `Relate` of an end of an export's result: the imports proxy's mock takes it.
                #[allow(unused_variables, dead_code)]
                fn __send_end(kind: &str, label: &str, end: Box<dyn std::any::Any>) {
                    #(
                        let end = match end.downcast::<#send_tys>() {
                            Ok(end) => return proxy::conversion::conversion::#sends(label, *end),
                            Err(end) => end,
                        };
                    )*
                    drop(end);
                    __fail(format!("no {kind} of that payload crosses the proxy"))
                }
            },
        ];
        for (cond, kind, ty, payload, new) in [
            (
                self.has_streams(),
                "stream",
                quote::quote! { StreamReader },
                quote::quote! { wit_stream::StreamPayload },
                quote::quote! { StreamReader::<T>::new(self.take_handle(), T::VTABLE) },
            ),
            (
                self.has_futures(),
                "future",
                quote::quote! { FutureReader },
                quote::quote! { wit_future::FuturePayload },
                quote::quote! { unsafe { FutureReader::<T>::new(self.take_handle(), T::VTABLE) } },
            ),
        ] {
            if cond {
                res.push(parse_quote! {
                    impl<T: bindings::#payload + 'static> Relate for wit_bindgen::rt::async_support::#ty<T> {
                        const HAS: bool = true;
                        fn elab(e: &Value) -> Self {
                            let end = __get_end(#kind, &e.unwrap_handle(), std::any::TypeId::of::<Self>());
                            *end.downcast::<Self>().unwrap()
                        }
                        fn relate(&self, _s: Sender, e: Option<&Value>) -> Value {
                            use wit_bindgen::rt::async_support::#ty;
                            let Some(label) = e.map(|e| e.unwrap_handle().into_owned()) else {
                                __fail("a replay relates only the ends the trace has".to_string())
                            };
                            __send_end(#kind, &label, Box::new(#new));
                            Value::make_handle(label.into())
                        }
                    }
                });
            }
        }
        res
    }
}
