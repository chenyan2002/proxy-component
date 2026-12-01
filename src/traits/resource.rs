//! What the generated code needs to apply Γ's rules at a resource position: the resource's type
//! τ, its identity, and how the host side makes one (see `docs/replay-labels.md`).
use crate::Mode;
use crate::codegen::State;
use crate::codegen::util::{is_wrapped_module, make_path};
use crate::codegen::wit::WitType;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::Ident;

/// Whether τ is the host's: a type in an interface the guest imports. Only those have
/// `proxy:conversion` functions, as the host side can mock or wrap them.
pub fn is_host_owned(wit: &WitType) -> bool {
    wit.conversion.is_some()
}

/// τ, as a `proxy::util::gamma::ResourceType` value.
pub fn ty(wit: &WitType) -> TokenStream {
    let owner = if is_host_owned(wit) {
        quote! { proxy::util::gamma::Owner::Host }
    } else {
        quote! { proxy::util::gamma::Owner::Guest }
    };
    let name = &wit.qualified_name;
    quote! { __ty(#owner, #name) }
}

/// The `proxy:conversion` function returning a resource's identity, from the one returning the
/// resource: `get-mock-x` gives `get-id-x`, and record's `get-wrapped-x` gives `get-id-wrapped-x`.
pub fn id_func(conversion: &Ident) -> Ident {
    let name = conversion.to_string();
    let rest = name
        .strip_prefix("get_mock_")
        .or_else(|| name.strip_prefix("get_"))
        .unwrap();
    format_ident!("get_id_{rest}")
}

/// The `proxy:conversion` function making a mock of a host resource.
fn mock_func(wit: &WitType) -> &Ident {
    wit.conversion.as_ref().unwrap()
}

/// The identity ⌊r⌋ of the resource `this` of the Rust type `resource` in `module_path`: an
/// expression of type `u32`. `this` is a reference to the resource, or the borrow type of an
/// exported resource.
pub fn identity(
    state: &State,
    module_path: &[String],
    resource: &Ident,
    wit: &WitType,
    this: TokenStream,
) -> TokenStream {
    let in_import = module_path[0] != "exports";
    let host = is_host_owned(wit);
    match (&state.mode, in_import, host) {
        // In record, a host resource's identity is the host handle the imports component holds.
        (Mode::Record, true, true) if is_wrapped_module(&module_path[0]) => {
            let func = id_func(wit.conversion.as_ref().unwrap());
            quote! { proxy::conversion::conversion::#func(#this) }
        }
        (Mode::Record, true, _) => quote! { #this.handle() },
        // An exported wrapper, whose representation is the resource it wraps.
        (Mode::Record, false, _) => {
            let rep = crate::codegen::get_proxy_path(module_path);
            let rep = make_path(&rep, &resource.to_string());
            quote! { #this.get::<#rep>().handle() }
        }
        // The host side's mocks, numbered by the imports component.
        (Mode::Replay | Mode::Fuzz | Mode::Dialog, false, true) => {
            quote! { #this.get::<MockedResource>().id }
        }
        (Mode::Replay | Mode::Fuzz | Mode::Dialog, true, true) => {
            let func = id_func(mock_func(wit));
            quote! { proxy::conversion::conversion::#func(#this) }
        }
        // A guest resource, opaque to the host side: the handle the exports component holds.
        (Mode::Replay | Mode::Fuzz | Mode::Dialog, true, false) => quote! { #this.handle() },
        // The generated components don't export the guest's resources in these modes.
        (Mode::Replay | Mode::Fuzz | Mode::Dialog, false, false) => {
            quote! { unreachable!() }
        }
    }
}

/// Elab of a resource the host sends, under `label` (a `&str` expression): an expression of the
/// resource's Rust type, its reference type for a borrow. Replay, fuzz and dialog only.
pub fn elab(
    module_path: &[String],
    resource: &Ident,
    wit: &WitType,
    borrow: bool,
    label: TokenStream,
) -> TokenStream {
    let path = make_path(module_path, &resource.to_string());
    let ty = ty(wit);
    let in_import = module_path[0] != "exports";
    match (in_import, is_host_owned(wit), borrow) {
        // Bind: the imports component's own mock, in an import's result.
        (false, true, false) => quote! {{
            let __m = MockedResource::new();
            proxy::util::gamma::bind(#label, &#ty, __m.id, false);
            #path::new(__m)
        }},
        // The host can't return a borrow.
        (false, _, _) => quote! { unreachable!() },
        // Bind: a mock, in an export's argument.
        (true, true, false) => {
            let mock = mock_func(wit);
            let id = id_func(mock);
            quote! {{
                let __r = proxy::conversion::conversion::#mock();
                proxy::util::gamma::bind(#label, &#ty, proxy::conversion::conversion::#id(&__r), false);
                __r
            }}
        }
        // Lend: a mock for one export call. Its binding ends at `end-scope`, so its drop, when
        // SCOPED_ALLOC clears, isn't a drop.
        (true, true, true) => {
            let mock = mock_func(wit);
            let id = id_func(mock);
            quote! {{
                let __r = proxy::conversion::conversion::#mock();
                proxy::util::gamma::bind(#label, &#ty, proxy::conversion::conversion::#id(&__r), true);
                SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().alloc(__r))
            }}
        }
        // Move: a guest resource the host passes back.
        (true, false, false) => quote! {
            unsafe { #path::from_handle(proxy::util::gamma::consume(#label, &#ty)) }
        },
        // Borrow: a guest resource the host lends, which it keeps after the call.
        (true, false, true) => quote! {{
            let __r = unsafe { #path::from_handle(proxy::util::gamma::lookup(#label, &#ty)) };
            &**SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().alloc(std::mem::ManuallyDrop::new(__r)))
        }},
    }
}

/// Bind of a constructor's result in the imports component, whose type is the mock itself.
pub fn elab_constructor(wit: &WitType, label: TokenStream) -> TokenStream {
    let ty = ty(wit);
    quote! {{
        let __m = MockedResource::new();
        proxy::util::gamma::bind(#label, &#ty, __m.id, false);
        __m
    }}
}

/// The WIT type of the Rust resource `resource` in `module_path`.
pub fn wit_type(state: &State, module_path: &[String], resource: &str) -> WitType {
    let id = state
        .wit_type_id(module_path, resource)
        .unwrap_or_else(|| panic!("no WIT type for {}::{resource}", module_path.join("::")));
    state.wit_type(module_path, id)
}
