//! Streams and futures in a replay's proxies (see `docs/p3-thin-abi.md`, "Replay"): the mocks of
//! `assets/mock*.rs`, which the imports proxy holds for both proxies, and the `Relate` of an
//! end, whose Elab and Check make one. The exports proxy gets the ends it gives the guest, and
//! sends the ones it gets, through `proxy:conversion`.
use super::conversion::{Conversion, End, asset_module};
use super::util::{extract_arg_info, get_return_type};
use super::{Proxy, State};
use quote::{format_ident, quote};
use syn::{Item, parse_quote};

impl State {
    /// The mocks and the traits of the ends, in a replay whose world has streams or futures.
    pub fn mock_items(&self) -> Vec<Item> {
        match self.proxy {
            Proxy::Imports => self.imports_mocks(),
            Proxy::Exports => self.exports_ends(),
        }
    }

    /// The imports proxy's mocks: an end the guest gets is a new pair's readable end, and an
    /// end it sends is the mock's.
    fn imports_mocks(&self) -> Vec<Item> {
        let mut sources = vec![
            include_str!("../../assets/copy.rs"),
            include_str!("../../assets/mock.rs"),
        ];
        sources.extend(self.ends().into_iter().map(|end| match end {
            End::Stream => include_str!("../../assets/mock_stream.rs"),
            End::Future => include_str!("../../assets/mock_future.rs"),
        }));
        let mut res = vec![asset_module("mock", &sources)];
        for end in self.ends() {
            let (reader, payload) = (end.reader(), end.payload());
            let mock = format_ident!("{}", end.name());
            let take = format_ident!("take_{}", end.name());
            res.push(parse_quote! {
                impl<T> Relate for wit_bindgen::rt::async_support::#reader<T>
                where
                    T: bindings::#payload + mock::Item,
                {
                    const HAS: bool = true;
                    /// An end the guest gets: the readable end of a mock's pair.
                    fn elab(e: &Value, _task: Option<&str>) -> Self {
                        mock::#mock::<T>(&mock::label(Some(e)))
                    }
                    fn relate(&self, _s: Sender, _task: Option<&str>, e: Option<&Value>) -> Value {
                        let label = mock::label(e);
                        mock::#take(self, &label);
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
        let (mut gets, mut get_tys, mut sends, mut send_tys) = (vec![], vec![], vec![], vec![]);
        for (conversion, sig) in self.conversion_sigs() {
            match conversion {
                Conversion::GetMockEnd(_) => {
                    get_tys.push(get_return_type(&sig.output).unwrap());
                    gets.push(sig.ident);
                }
                Conversion::SendMockEnd(_) => {
                    send_tys.push(extract_arg_info(&sig).remove(1).ty);
                    sends.push(sig.ident);
                }
                _ => {}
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
        for end in self.ends() {
            let (kind, reader, payload) = (end.name(), end.reader(), end.payload());
            let new = match end {
                End::Stream => quote! { StreamReader::<T>::new(self.take_handle(), T::VTABLE) },
                End::Future => {
                    quote! { unsafe { FutureReader::<T>::new(self.take_handle(), T::VTABLE) } }
                }
            };
            res.push(parse_quote! {
                impl<T: bindings::#payload + 'static> Relate for wit_bindgen::rt::async_support::#reader<T> {
                    const HAS: bool = true;
                    fn elab(e: &Value, _task: Option<&str>) -> Self {
                        let end = __get_end(#kind, &e.unwrap_handle(), std::any::TypeId::of::<Self>());
                        *end.downcast::<Self>().unwrap()
                    }
                    fn relate(&self, _s: Sender, _task: Option<&str>, e: Option<&Value>) -> Value {
                        use wit_bindgen::rt::async_support::#reader;
                        let Some(label) = e.map(|e| e.unwrap_handle().into_owned()) else {
                            __fail("a replay relates only the ends the trace has".to_string())
                        };
                        __send_end(#kind, &label, Box::new(#new));
                        Value::make_handle(label.into())
                    }
                }
            });
        }
        res
    }
}
