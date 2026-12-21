//! Streams and futures in a record's proxies (see `docs/p3-thin-abi.md`, "Recording"): the
//! relays of `assets/relay*.rs`, and the `ToProxy` and `Relate` of an end, which start one and
//! label it. The relays are all the imports proxy's: the exports proxy hands its ends over
//! through `proxy:conversion`.
use super::State;
use super::util::{FullTypePath, extract_arg_info};
use crate::Mode;
use syn::visit_mut::VisitMut;
use syn::{Item, parse_quote};

impl State {
    /// Whether a stream or future end may cross the proxy.
    pub fn has_ends(&self) -> bool {
        self.has_streams() || self.has_futures()
    }
    pub fn has_streams(&self) -> bool {
        !self.stream_payloads.is_empty()
    }
    pub fn has_futures(&self) -> bool {
        !self.future_payloads.is_empty()
    }

    /// The relays and the traits of the ends, in a record whose world has streams or futures,
    /// and the mocks of a replay's. Fuzz and dialog have no ends yet: an end fails there when
    /// it crosses.
    pub fn relay_items(&self) -> Vec<Item> {
        if !self.has_ends() {
            return Vec::new();
        }
        match self.mode {
            Mode::Record => {}
            Mode::Replay => return self.mock_items(),
            Mode::Fuzz | Mode::Dialog => return self.unsupported_ends(),
        }
        // The relays are the imports proxy's; the exports proxy hands its ends over.
        let in_imports = self.in_imports();
        let mut source = include_str!("../../assets/ends.rs").to_string();
        if in_imports {
            source.push_str(include_str!("../../assets/relay.rs"));
            if self.has_streams() {
                source.push_str(include_str!("../../assets/relay_stream.rs"));
            }
            if self.has_futures() {
                source.push_str(include_str!("../../assets/relay_future.rs"));
            }
        }
        let relay = syn::parse_file(&source).expect("assets/relay*.rs parse");
        let items = relay.items;
        let mut res: Vec<Item> = vec![parse_quote! {
            #[allow(dead_code)]
            mod relay { #(#items)* }
        }];
        if in_imports {
            res.push(self.relay_note());
        } else {
            res.push(self.relay_end());
        }
        let sender: syn::File = parse_quote! {
            thread_local! {
                /// Who sends the values the forwarding code converts now: a stream or future end
                /// in them gets a relay that faces the guest on the other side.
                static __SENDER: std::cell::Cell<Option<__gamma::Sender>> =
                    const { std::cell::Cell::new(None) };
            }
            fn __set_sender(sender: __gamma::Sender) {
                __SENDER.set(Some(sender));
            }
            fn __sender() -> __gamma::Sender {
                __SENDER.get().expect("an end crosses outside of a call")
            }
        };
        res.extend(sender.items);
        for (cond, kind, ty, payload, relay) in [
            (
                self.has_streams(),
                quote::quote! { Stream },
                quote::quote! { StreamReader },
                quote::quote! { wit_stream::StreamPayload },
                quote::quote! { relay::stream(self) },
            ),
            (
                self.has_futures(),
                quote::quote! { Future },
                quote::quote! { FutureReader },
                quote::quote! { wit_future::FuturePayload },
                quote::quote! { relay::future(self) },
            ),
        ] {
            if !cond {
                continue;
            }
            // The exports proxy's end goes to the imports proxy's relay, with the label `Relate`
            // gave it, if it related it first.
            let to_proxy = match in_imports {
                true => relay,
                false => quote::quote! {
                    let label = relay::take_label(self.handle());
                    let related = label.is_some();
                    let (end, label) = __relay_end(__sender(), label, Box::new(self));
                    let end = *end.downcast::<Self::Output>().unwrap();
                    if !related {
                        relay::put_label(end.handle(), label);
                    }
                    end
                },
            };
            res.push(parse_quote! {
                impl<T> ToProxy for wit_bindgen::rt::async_support::#ty<T>
                where
                    T: bindings::#payload + ToProxy + Relate + ValueTyped,
                    T::Output: bindings::#payload,
                {
                    type Output = wit_bindgen::rt::async_support::#ty<T::Output>;
                    fn to_proxy(self) -> Self::Output {
                        #to_proxy
                    }
                }
            });
            res.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::rt::async_support::#ty<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, _e: Option<&Value>) -> Value {
                        relay::relate_end(__gamma::Kind::#kind, self.handle(), s)
                    }
                }
            });
        }
        res
    }

    /// `__relay_end` of the exports proxy, which hands an end that `sender` sends to the
    /// imports proxy's relay, by its type, through `proxy:conversion`: the guest's end of an
    /// argument's, and the host's of a result's. Returns the end to pass on, and the label.
    fn relay_end(&self) -> Item {
        let path: Vec<String> = ["proxy", "conversion", "conversion"]
            .map(String::from)
            .into();
        let sigs = self.funcs.get(&path).and_then(|f| f.get(&None));
        let (mut ins, mut in_tys, mut outs, mut out_tys) = (vec![], vec![], vec![], vec![]);
        for sig in sigs.into_iter().flatten() {
            let mut sig = sig.clone();
            FullTypePath { module_path: &path }.visit_signature_mut(&mut sig);
            let name = sig.ident.to_string();
            let (names, tys) = match name.split('_').nth(2) {
                _ if !name.starts_with("relay_") => continue,
                Some("in") => (&mut ins, &mut in_tys),
                _ => (&mut outs, &mut out_tys),
            };
            tys.push(extract_arg_info(&sig).remove(1).ty);
            names.push(sig.ident);
        }
        parse_quote! {
            #[allow(unused_variables)]
            fn __relay_end(
                sender: Sender,
                label: Option<String>,
                end: Box<dyn std::any::Any>,
            ) -> (Box<dyn std::any::Any>, String) {
                match sender {
                    Sender::Host => {
                        #(
                            let end = match end.downcast::<#in_tys>() {
                                Ok(end) => {
                                    let (end, label) = proxy::conversion::conversion::#ins(label.as_deref(), *end);
                                    return (Box::new(end), label);
                                }
                                Err(end) => end,
                            };
                        )*
                        drop(end);
                    }
                    Sender::Guest => {
                        #(
                            let end = match end.downcast::<#out_tys>() {
                                Ok(end) => {
                                    let (end, label) = proxy::conversion::conversion::#outs(label.as_deref(), *end);
                                    return (Box::new(end), label);
                                }
                                Err(end) => end,
                            };
                        )*
                        drop(end);
                    }
                }
                __fail("no stream or future of that payload crosses the proxy".to_string())
            }
        }
    }

    /// `__relay_note`, which writes a relay's line to the runtime.
    fn relay_note(&self) -> Item {
        parse_quote! {
            fn __relay_note(note: relay::Note) {
                use abi_proxy::component as c;
                match note {
                    relay::Note::Write { end, items } => c::host_write::<Io>(end, items),
                    relay::Note::Read { end, capacity } => c::host_read::<Io>(end, capacity),
                    relay::Note::Done { end, count, items, result } => {
                        c::host_done::<Io>(end, count, items, result)
                    }
                    relay::Note::Drop { end } => c::host_end_drop::<Io>(end),
                }
            }
        }
    }

    /// `Relate` of an end in the modes that have no ends yet: it fails when it crosses.
    fn unsupported_ends(&self) -> Vec<Item> {
        let mut res = Vec::new();
        for (cond, ty) in [
            (self.has_streams(), quote::quote! { StreamReader }),
            (self.has_futures(), quote::quote! { FutureReader }),
        ] {
            if cond {
                res.push(parse_quote! {
                    impl<T: 'static> Relate for wit_bindgen::rt::async_support::#ty<T> {
                        const HAS: bool = true;
                        fn relate(&self, _s: Sender, _e: Option<&Value>) -> Value {
                            __gamma::fail("streams and futures are only recorded yet");
                            unreachable!()
                        }
                    }
                });
            }
        }
        res
    }
}
