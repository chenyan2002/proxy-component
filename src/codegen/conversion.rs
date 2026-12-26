//! The functions of `proxy:conversion`, by which the two generated components exchange resources
//! and the ends of streams and futures. `crate::proxy_wit` declares them, the imports component
//! implements them, and the exports component calls them.
use super::State;
use super::util::FullTypePath;
use gamma::Sender;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Item, Signature, parse_quote, visit_mut::VisitMut};

/// What a function of `proxy:conversion` does.
pub enum Conversion {
    /// `get-id-x` of a borrow of a resource: its identity in Γ.
    Id,
    /// `get-mock-x`: a new mock of a host resource, in the modes that mock the host.
    Mock,
    /// `get-wrapped-x`, in a record: the guest's copy of a host resource the host sends, and
    /// `get-host-x`: the host's, of one the guest sends.
    Wrap(Sender),
    /// `relay-stream-in-n`, in a record: hands over an end the host sends, for one to give the
    /// guest, and `relay-stream-out-n`, one the guest sends.
    Relay(End, Sender),
    /// `get-mock-stream-n`, in a replay: the end of a mock, for the guest.
    GetMockEnd(End),
    /// `send-mock-stream-n`, in a replay: gives a mock an end the guest sent.
    SendMockEnd(End),
}
impl Conversion {
    /// The function of the Rust name `name`.
    pub fn of(name: &str) -> Conversion {
        let parts: Vec<&str> = name.split('_').collect();
        match parts[..] {
            ["relay", end, "in", _] => Conversion::Relay(End::of(end), Sender::Host),
            ["relay", end, "out", _] => Conversion::Relay(End::of(end), Sender::Guest),
            ["send", "mock", end, _] => Conversion::SendMockEnd(End::of(end)),
            // A resource's has its package and interface, so more parts.
            ["get", "mock", end, _] => Conversion::GetMockEnd(End::of(end)),
            ["get", "mock", ..] => Conversion::Mock,
            ["get", "id", ..] => Conversion::Id,
            ["get", "wrapped", ..] => Conversion::Wrap(Sender::Host),
            ["get", "host", ..] => Conversion::Wrap(Sender::Guest),
            _ => panic!("unknown proxy:conversion function {name}"),
        }
    }
}

/// The kinds of ends that cross the proxy.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Stream,
    Future,
}
impl End {
    fn of(name: &str) -> End {
        match name {
            "stream" => End::Stream,
            "future" => End::Future,
            _ => panic!("unknown kind of end {name}"),
        }
    }
    /// In the names of the functions that make or take one.
    pub fn name(self) -> &'static str {
        match self {
            End::Stream => "stream",
            End::Future => "future",
        }
    }
    /// The kind in Γ, a variant of `__gamma::Kind`.
    pub fn kind(self) -> TokenStream {
        match self {
            End::Stream => quote! { Stream },
            End::Future => quote! { Future },
        }
    }
    /// wit-bindgen's type of a readable end, in `wit_bindgen::rt::async_support`.
    pub fn reader(self) -> TokenStream {
        match self {
            End::Stream => quote! { StreamReader },
            End::Future => quote! { FutureReader },
        }
    }
    /// The trait of its payloads in the bindings.
    pub fn payload(self) -> TokenStream {
        match self {
            End::Stream => quote! { wit_stream::StreamPayload },
            End::Future => quote! { wit_future::FuturePayload },
        }
    }
}

/// The module `name` of the source files `sources` of `assets/`, in order, which use what the
/// generated code around it has.
pub fn asset_module(name: &str, sources: &[&str]) -> Item {
    let name = format_ident!("{name}");
    let items = sources
        .iter()
        .flat_map(|source| syn::parse_file(source).expect("an asset parses").items);
    parse_quote! {
        #[allow(dead_code)]
        mod #name {
            use super::*;
            use __gamma::{EndKind, Kind};
            #(#items)*
        }
    }
}

impl State {
    /// The kinds of ends that cross the proxy.
    pub fn ends(&self) -> Vec<End> {
        let ends = [
            (End::Stream, &self.stream_payloads),
            (End::Future, &self.future_payloads),
        ];
        ends.into_iter()
            .filter(|(_, payloads)| !payloads.is_empty())
            .map(|(end, _)| end)
            .collect()
    }
    /// The functions of `proxy:conversion` that the exports component imports.
    pub fn conversion_sigs(&self) -> Vec<(Conversion, Signature)> {
        let path = ["proxy", "conversion", "conversion"].map(String::from);
        let sigs = self.funcs.get(&path[..]).and_then(|f| f.get(&None));
        sigs.into_iter()
            .flatten()
            .map(|sig| {
                let mut sig = sig.clone();
                FullTypePath { module_path: &path }.visit_signature_mut(&mut sig);
                (Conversion::of(&sig.ident.to_string()), sig)
            })
            .collect()
    }
}
