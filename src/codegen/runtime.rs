//! The runtime of record and replay (`abi_proxy::component`), which the imports component holds
//! (see docs/p3-thin-abi.md). The imports component exports the hooks a rewritten guest calls and
//! what the exports component asks of it. A guest the rewriter found no sites in calls no
//! hook.
//!
//! The runtime has to be in the imports component, not in a component of its own, because of
//! replay's scheduling. When the trace delivers a pending import, the hook at the end of the
//! guest's turn completes the parked call by yielding (Rule 2), so that the guest's next poll
//! sees the result. A yield only runs work of the hook's own instance (spike S1), so the hooks
//! and the forwarding code that parks the guest's calls must share one. Γ and the trace have no
//! such constraint, and are the recorder component's.
use super::State;
use crate::Mode;
use abi_instrument::HookSite;
use quote::quote;
use syn::{Item, parse_quote};

impl State {
    /// The hook exports, and the runtime's host: the site table, the clock and the traps.
    pub fn generate_hooks(&self) -> Vec<Item> {
        let replay = matches!(self.mode, Mode::Replay);
        let sites = self.sites.iter().map(|site| {
            let HookSite {
                op,
                instance,
                functions,
                ..
            } = site;
            quote! { (#op, #instance, &[#(#functions),*]) }
        });
        let file: syn::File = parse_quote! {
            /// The runtime's host.
            struct Io;
            impl abi_proxy::component::Host for Io {
                const REPLAY: bool = #replay;
                const SITES: &'static [(&'static str, u32, &'static [&'static str])] = &[#(#sites),*];
                fn fail(message: &str) -> ! {
                    proxy::util::debug::eprint(message);
                    // A trap, without the panic hook, which reports through here.
                    std::process::abort()
                }
                fn yield_now() {
                    wit_bindgen::yield_blocking();
                }
                fn now() -> u64 {
                    proxy::util::debug::now()
                }
                fn exit(code: i32) -> ! {
                    proxy::util::debug::exit(code);
                    std::process::abort()
                }
            }
            impl exports::proxy::abi::hooks::Guest for Stub {
                fn before(site: u32, thread: u32, a: u32, b: u32, c: u32) {
                    abi_proxy::component::before::<Io>(site, thread, a, b, c)
                }
                fn after(site: u32, thread: u32, a: u32, b: u32, c: u32, result: u64) {
                    abi_proxy::component::after::<Io>(site, thread, a, b, c, result)
                }
                fn event(site: u32, thread: u32, set: u32, code: u32, payload: Vec<(u32, u32)>) {
                    abi_proxy::component::event::<Io>(site, thread, set, code, &payload)
                }
            }
        };
        file.items
    }

    /// A record's exports for the exports component, which reports the host's calls and drops.
    pub fn generate_export_record(&self) -> Item {
        parse_quote! {
            impl exports::proxy::recorder::export_record::Guest for Stub {
                fn open_export() -> String {
                    abi_proxy::component::open_export::<Io>()
                }
                fn export(task: String, method: String, args: Vec<String>) {
                    abi_proxy::component::export::<Io>(&task, &method, args)
                }
                fn begin_ret() {
                    abi_proxy::component::begin_ret::<Io>()
                }
                fn export_ret(task: String, ret: Option<String>) {
                    abi_proxy::component::export_ret::<Io>(&task, ret)
                }
                fn host_drop(handle: String) {
                    abi_proxy::component::host_drop::<Io>(&handle)
                }
                fn host_dropped() {
                    abi_proxy::component::host_dropped::<Io>()
                }
            }
        }
    }

    /// A replay's exports for the exports component, which makes the trace's calls and drops.
    pub fn generate_export_replay(&self) -> Item {
        parse_quote! {
            impl exports::proxy::recorder::export_replay::Guest for Stub {
                async fn next_export() -> Option<exports::proxy::recorder::export_replay::ExportEvent> {
                    use exports::proxy::recorder::export_replay::{ExportCall, ExportEvent};
                    Some(match abi_proxy::component::next_export::<Io>().await? {
                        abi_proxy::ExportEvent::Call(export) => ExportEvent::Call(ExportCall {
                            task: export.task,
                            method: export.method,
                            args: export.args,
                            expected_ret: export.expected_ret,
                        }),
                        abi_proxy::ExportEvent::Drop(handle) => ExportEvent::Drop(handle),
                    })
                }
                fn export_ret(task: String) {
                    abi_proxy::component::replay_export_ret::<Io>(&task)
                }
                fn host_dropped() {
                    abi_proxy::component::host_dropped::<Io>()
                }
                fn finish() {
                    abi_proxy::component::finish::<Io>()
                }
            }
        }
    }
}
