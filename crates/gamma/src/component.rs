//! Γ in a component: the one of its instance, and its export as `proxy:util/gamma`.
use crate::{Error, Gamma};
use std::cell::RefCell;

thread_local! {
    /// The Γ of the component instance that links this crate: one per run.
    static GAMMA: RefCell<Gamma> = RefCell::new(Gamma::new());
}

/// Runs `f` on this instance's Γ.
pub fn with<R>(f: impl FnOnce(&mut Gamma) -> R) -> R {
    GAMMA.with_borrow_mut(f)
}

/// Panics with `message`, for a component whose panics print it.
pub fn panic(message: &str) -> ! {
    panic!("{message}")
}

/// Traps with the error's message: a premise of a rule doesn't hold.
pub fn expect<T>(result: Result<T, Error>) -> T {
    result.unwrap_or_else(|err| panic!("{err}"))
}

/// Implements the `proxy:util/gamma` interface of wit-bindgen bindings for `$component`, on
/// this instance's Γ. `$iface` is the module of the exported interface, e.g.
/// `bindings::exports::proxy::util::gamma`, whose bindings take Γ's types from this crate:
/// `with: { "proxy:util/gamma-types": gamma::types }`.
#[macro_export]
macro_rules! export_gamma {
    ($component:ty, $($iface:ident)::+) => {
        const _: () = {
            use $($iface)::+ as iface;
            fn __expect<T>(result: Result<T, $crate::Error>) -> T {
                $crate::expect(result)
            }
            impl iface::Guest for $component {
                fn open(
                    kind: $crate::Kind,
                    label: Option<String>,
                    scope: Option<String>,
                ) -> Result<String, String> {
                    if let $crate::Kind::Resource(ty) = &kind {
                        return Err(format!("a {ty} is bound by its rules"));
                    }
                    if kind.has_ends() && scope.is_some() {
                        return Err(format!("a {} is in no task", kind.name()));
                    }
                    $crate::with(|g| g.open(kind, label.as_deref(), scope.as_deref()))
                        .map_err(|e| e.to_string())
                }
                fn attach(
                    label: String,
                    kind: $crate::Kind,
                    location: $crate::Location,
                ) -> Result<(), String> {
                    if kind.has_ends() {
                        return Err(format!("a {}'s ends are attached one at a time", kind.name()));
                    }
                    $crate::with(|g| g.attach(&label, &kind, location)).map_err(|e| e.to_string())
                }
                fn close(label: String, kind: $crate::Kind) -> Result<(), String> {
                    if let $crate::Kind::Resource(ty) = &kind {
                        return Err(format!("a {ty} is consumed by its rules"));
                    }
                    $crate::with(|g| g.close(&label, &kind).map(drop)).map_err(|e| e.to_string())
                }
                fn label_of(kind: $crate::Kind, location: $crate::Location) -> Option<String> {
                    $crate::with(|g| g.label_of(&kind, location).map(str::to_string))
                }
                fn end_scope(task: String) {
                    $crate::with(|g| g.end_lends(&task))
                }
                fn attach_end(
                    label: String,
                    kind: $crate::Kind,
                    end: $crate::EndKind,
                ) -> Result<(), String> {
                    if !kind.has_ends() {
                        return Err(format!("a {} has no ends", kind.name()));
                    }
                    $crate::with(|g| g.attach_end(&label, &kind, end)).map_err(|e| e.to_string())
                }
                fn detach_end(
                    label: String,
                    kind: $crate::Kind,
                    end: $crate::EndKind,
                ) -> Result<(), String> {
                    if !kind.has_ends() {
                        return Err(format!("a {} has no ends", kind.name()));
                    }
                    $crate::with(|g| g.detach_end(&label, &kind, end)).map_err(|e| e.to_string())
                }
                fn drop_end(label: String, end: $crate::EndKind) -> Result<bool, String> {
                    $crate::with(|g| g.drop_end(&label, end)).map_err(|e| e.to_string())
                }
                fn ends_in_guest(kind: $crate::Kind, end: $crate::EndKind) -> Vec<String> {
                    $crate::with(|g| {
                        g.ends_in_guest(&kind, end)
                            .into_iter()
                            .map(str::to_string)
                            .collect()
                    })
                }
                fn relate(
                    ty: $crate::ResourceType,
                    id: u32,
                    borrow: bool,
                    sender: $crate::Sender,
                    expected: Option<String>,
                    scope: Option<String>,
                ) -> String {
                    __expect($crate::with(|g| {
                        g.relate(&ty, id, borrow, sender, expected.as_deref(), scope.as_deref())
                    }))
                }
                fn elab(
                    handle: String,
                    ty: $crate::ResourceType,
                    borrow: bool,
                    scope: Option<String>,
                ) -> $crate::Elaborated {
                    __expect($crate::with(|g| g.elab(&handle, &ty, borrow, scope.as_deref())))
                }
                fn take(handle: String) -> ($crate::ResourceType, u32) {
                    __expect($crate::with(|g| g.take(&handle)))
                }
                fn choices(ty: $crate::ResourceType, borrow: bool, used: Vec<String>) -> Vec<String> {
                    $crate::with(|g| g.choices(&ty, borrow, &used))
                }
                fn fail(message: String) {
                    $crate::panic(&message)
                }
                fn running(thread: $crate::Slot) -> Option<(String, Option<String>)> {
                    $crate::with(|g| {
                        g.running(thread)
                            .map(|(task, thread)| (task.to_string(), thread.map(str::to_string)))
                    })
                }
                fn has_task() -> bool {
                    $crate::with(|g| g.bindings().any(|(_, b)| b.kind == $crate::Kind::Task))
                }
            }
        };
    };
}
