//! The spikes of docs/p3-thin-abi.md's "Spikes" section that still guard a design decision: each
//! is a small fixture on stock Wasmtime that pins down a behavior the runtime relies on. They
//! are one test target, so Wasmtime is linked once.
//!
//! - `s1`: a sync hook returns a parked call to the guest by yielding.
//! - `s4`: a wait whose event is pending returns at once.
//! - `s8`: Γ calls never land inside a hook.
mod s1;
mod s4;
mod s8;

use wasmtime::{Config, Engine, Result};

/// An engine with the features every host of an instrumented guest enables.
fn engine() -> Result<Engine> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    Engine::new(&config)
}
