//! Streams and futures in a record's proxies (see `docs/p3-thin-abi.md`, "Recording"): the
//! relays of `assets/relay*.rs`, and the `ToProxy` and `Relate` of an end, which start one and
//! label it. The relays are all the imports proxy's: the exports proxy hands its ends over
//! through `proxy:conversion`.
use super::conversion::{Conversion, End, asset_module};
use super::util::extract_arg_info;
use super::{Proxy, State};
use crate::Mode;
use gamma::Sender;
use quote::{format_ident, quote};
use syn::{Item, parse_quote};

impl State {
    /// The relays and the traits of the ends, in a record whose world has streams or futures,
    /// and the mocks of a replay's. Fuzz and dialog have no ends yet: an end fails there when
    /// it crosses.
    pub fn relay_items(&self) -> Vec<Item> {
        let ends = self.ends();
        if ends.is_empty() {
            return Vec::new();
        }
        match self.mode {
            Mode::Record => {}
            Mode::Replay => return self.mock_items(),
            Mode::Fuzz | Mode::Dialog => return self.unsupported_ends(),
        }
        // The relays are the imports proxy's; the exports proxy hands its ends over.
        let mut sources = vec![include_str!("../../assets/ends.rs")];
        if self.proxy == Proxy::Imports {
            sources.push(include_str!("../../assets/copy.rs"));
            sources.push(include_str!("../../assets/relay.rs"));
            sources.extend(ends.iter().map(|end| match end {
                End::Stream => include_str!("../../assets/relay_stream.rs"),
                End::Future => include_str!("../../assets/relay_future.rs"),
            }));
        }
        let mut res = vec![asset_module("relay", &sources)];
        res.push(match self.proxy {
            Proxy::Imports => self.relay_note(),
            Proxy::Exports => self.relay_end(),
        });
        for end in ends {
            let (kind, reader, payload) = (end.kind(), end.reader(), end.payload());
            let to_proxy = match self.proxy {
                Proxy::Imports => {
                    let relay = format_ident!("{}", end.name());
                    quote! { relay::#relay(self, s) }
                }
                // The end goes to the imports proxy's relay, with the label `Relate` gave it,
                // if it related it first.
                Proxy::Exports => quote! {
                    let label = relay::take_label(self.handle());
                    let related = label.is_some();
                    let (end, label) = __relay_end(s, label, Box::new(self));
                    let end = *end.downcast::<Self::Output>().unwrap();
                    if !related {
                        relay::put_label(end.handle(), label);
                    }
                    end
                },
            };
            res.push(parse_quote! {
                impl<T> ToProxy for wit_bindgen::rt::async_support::#reader<T>
                where
                    T: bindings::#payload + ToProxy + Relate + ValueTyped,
                    T::Output: bindings::#payload,
                {
                    type Output = wit_bindgen::rt::async_support::#reader<T::Output>;
                    fn to_proxy(self, s: Sender) -> Self::Output {
                        #to_proxy
                    }
                }
            });
            res.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::rt::async_support::#reader<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, _task: Option<&str>, _e: Option<&Value>) -> Value {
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
        let (mut ins, mut in_tys, mut outs, mut out_tys) = (vec![], vec![], vec![], vec![]);
        for (conversion, sig) in self.conversion_sigs() {
            let (names, tys) = match conversion {
                Conversion::Relay(_, Sender::Host) => (&mut ins, &mut in_tys),
                Conversion::Relay(_, Sender::Guest) => (&mut outs, &mut out_tys),
                _ => continue,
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
                    relay::Note::Drop { end, readable } => c::host_end_drop::<Io>(end, readable),
                }
            }
        }
    }

    /// `Relate` of an end in the modes that have no ends yet: it fails when it crosses.
    fn unsupported_ends(&self) -> Vec<Item> {
        let readers = self.ends().into_iter().map(End::reader);
        readers
            .map(|reader| {
                parse_quote! {
                    impl<T: 'static> Relate for wit_bindgen::rt::async_support::#reader<T> {
                        const HAS: bool = true;
                        fn relate(&self, _s: Sender, _task: Option<&str>, _e: Option<&Value>) -> Value {
                            __gamma::fail("streams and futures are only recorded yet");
                            unreachable!()
                        }
                    }
                }
            })
            .collect()
    }
}
