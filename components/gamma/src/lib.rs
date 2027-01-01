//! Γ for dialog, the one mode without the bundled recorder, which holds Γ in the others (see
//! docs/replay-labels.md).

// Regular builds use stock wasi-libc malloc. With 1-byte pages, libc_alloc makes it work;
// either way, don't add a #[global_allocator] (see crates/libc-alloc).
#[cfg(feature = "one-byte-page")]
extern crate libc_alloc;

mod bindings {
    wit_bindgen::generate!({
        path: "../../assets/util.wit",
        world: "crate-gamma",
        // Γ's types are the crate's.
        with: { "proxy:util/gamma-types": gamma::types },
    });
}

struct Component;
gamma::export_gamma!(Component, bindings::exports::proxy::util::gamma);
bindings::export!(Component with_types_in bindings);
