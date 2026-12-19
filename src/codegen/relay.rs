//! Streams and futures in a record's proxies (see `docs/p3-thin-abi.md`, "Recording"): the
//! relays of `assets/relay*.rs`, and the `ToProxy` and `Relate` of an end, which start one and
//! label it.
use super::{EXPORT_RECORD_MODULE, State};
use crate::Mode;
use syn::{Item, parse_quote};

impl State {
    /// Whether a stream or future end may cross the proxy.
    pub fn has_ends(&self) -> bool {
        self.has_streams || self.has_futures
    }

    /// Whether the proxy's world has `wit_bindgen`'s `module`, `wit_stream` or `wit_future`:
    /// whether a stream or future of some payload crosses it.
    pub fn has_payloads(bindings: &str, module: &str) -> bool {
        bindings.contains(&format!("pub mod {module} {{"))
    }

    /// The relays and the traits of the ends, in a record whose world has streams or futures.
    /// Other modes don't relay yet: an end fails there when it crosses.
    pub fn relay_items(&self) -> Vec<Item> {
        if !self.has_ends() {
            return Vec::new();
        }
        if !matches!(self.mode, Mode::Record) {
            return self.unsupported_ends();
        }
        let mut source = include_str!("../../assets/relay.rs").to_string();
        if self.has_streams {
            source.push_str(include_str!("../../assets/relay_stream.rs"));
        }
        if self.has_futures {
            source.push_str(include_str!("../../assets/relay_future.rs"));
        }
        let relay = syn::parse_file(&source).expect("assets/relay*.rs parse");
        let items = relay.items;
        let mut res: Vec<Item> = vec![parse_quote! {
            #[allow(dead_code)]
            mod relay { #(#items)* }
        }];
        res.push(self.relay_note());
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
        if self.has_streams {
            res.push(parse_quote! {
                impl<T> ToProxy for wit_bindgen::rt::async_support::StreamReader<T>
                where
                    T: bindings::wit_stream::StreamPayload + ToProxy + Relate,
                    T::Output: bindings::wit_stream::StreamPayload,
                {
                    type Output = wit_bindgen::rt::async_support::StreamReader<T::Output>;
                    fn to_proxy(self) -> Self::Output {
                        relay::stream(self)
                    }
                }
            });
            res.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::rt::async_support::StreamReader<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, _e: Option<&Value>) -> Value {
                        relay::relate_end(__gamma::Kind::Stream, self.handle(), s)
                    }
                }
            });
        }
        if self.has_futures {
            res.push(parse_quote! {
                impl<T> ToProxy for wit_bindgen::rt::async_support::FutureReader<T>
                where
                    T: bindings::wit_future::FuturePayload + ToProxy + Relate,
                    T::Output: bindings::wit_future::FuturePayload,
                {
                    type Output = wit_bindgen::rt::async_support::FutureReader<T::Output>;
                    fn to_proxy(self) -> Self::Output {
                        relay::future(self)
                    }
                }
            });
            res.push(parse_quote! {
                impl<T: 'static> Relate for wit_bindgen::rt::async_support::FutureReader<T> {
                    const HAS: bool = true;
                    fn relate(&self, s: Sender, _e: Option<&Value>) -> Value {
                        relay::relate_end(__gamma::Kind::Future, self.handle(), s)
                    }
                }
            });
        }
        res
    }

    /// `__relay_note`, which writes a relay's line: the imports proxy holds the runtime, and the
    /// exports proxy reports to it.
    fn relay_note(&self) -> Item {
        let in_imports = self
            .traits
            .keys()
            .any(|path| path.join("::") == EXPORT_RECORD_MODULE);
        if in_imports {
            parse_quote! {
                fn __relay_note(note: relay::Note) {
                    use abi_proxy::component as c;
                    match note {
                        relay::Note::Write { end, items } => c::host_write::<Io>(end, items),
                        relay::Note::Read { end, capacity } => c::host_read::<Io>(end, capacity),
                        relay::Note::Done { end, count, items, result } => {
                            c::host_done::<Io>(end, count, items, result)
                        }
                        relay::Note::Drop { end } => c::host_drop::<Io>(&end),
                    }
                }
            }
        } else {
            parse_quote! {
                fn __relay_note(note: relay::Note) {
                    use proxy::recorder::export_record as r;
                    match note {
                        relay::Note::Write { end, items } => r::host_write(&end, &items),
                        relay::Note::Read { end, capacity } => r::host_read(&end, capacity),
                        relay::Note::Done { end, count, items, result } => {
                            r::host_done(&end, count, items.as_deref(), result)
                        }
                        relay::Note::Drop { end } => r::host_drop(&end),
                    }
                }
            }
        }
    }

    /// `Relate` of an end in the modes that don't relay yet: it fails when it crosses.
    fn unsupported_ends(&self) -> Vec<Item> {
        let mut res = Vec::new();
        for (cond, ty) in [
            (self.has_streams, quote::quote! { StreamReader }),
            (self.has_futures, quote::quote! { FutureReader }),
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
