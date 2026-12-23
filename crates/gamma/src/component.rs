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

/// Traps with the error's message: a premise of a rule doesn't hold.
pub fn expect<T>(result: Result<T, Error>) -> T {
    result.unwrap_or_else(|err| panic!("{err}"))
}

/// Implements the `proxy:util/gamma` interface of wit-bindgen bindings for `$component`, on
/// this instance's Γ. `$iface` is the module of the exported interface, e.g.
/// `bindings::exports::proxy::util::gamma`.
#[macro_export]
macro_rules! export_gamma {
    ($component:ty, $($iface:ident)::+) => {
        const _: () = {
            use $($iface)::+ as iface;
            fn from_wit(ty: iface::ResourceType) -> $crate::ResourceType {
                let owner = match ty.owner {
                    iface::Owner::Host => $crate::Owner::Host,
                    iface::Owner::Guest => $crate::Owner::Guest,
                };
                $crate::ResourceType::new(owner, ty.name)
            }
            fn to_wit(ty: $crate::ResourceType) -> iface::ResourceType {
                let owner = match ty.owner {
                    $crate::Owner::Host => iface::Owner::Host,
                    $crate::Owner::Guest => iface::Owner::Guest,
                };
                iface::ResourceType { owner, name: ty.name }
            }
            impl iface::Guest for $component {
                fn bind(label: String, ty: iface::ResourceType, id: u32, scoped: bool) {
                    let ty = from_wit(ty);
                    $crate::expect($crate::with(|g| g.bind(&label, &ty, id, scoped)))
                }
                fn take(handle: String) -> (iface::ResourceType, u32) {
                    let (ty, id) = $crate::expect($crate::with(|g| g.take(&handle)));
                    (to_wit(ty), id)
                }
                fn end_scope() {
                    $crate::with(|g| g.end_scope())
                }
                fn label_of(ty: iface::ResourceType, id: u32) -> Option<String> {
                    let ty = from_wit(ty);
                    $crate::with(|g| g.label_of(&ty, id).map(str::to_string))
                }
                fn choices(ty: iface::ResourceType, borrow: bool, used: Vec<String>) -> Vec<String> {
                    let ty = from_wit(ty);
                    $crate::with(|g| g.choices(&ty, borrow, &used))
                }
                fn relate(
                    ty: iface::ResourceType,
                    id: u32,
                    borrow: bool,
                    sender: iface::Sender,
                    expected: Option<String>,
                ) -> String {
                    let ty = from_wit(ty);
                    let sender = match sender {
                        iface::Sender::Host => $crate::Sender::Host,
                        iface::Sender::Guest => $crate::Sender::Guest,
                    };
                    $crate::expect($crate::with(|g| {
                        g.relate(&ty, id, borrow, sender, expected.as_deref())
                    }))
                }
                fn elab(handle: String, ty: iface::ResourceType, borrow: bool) -> iface::Elaborated {
                    let ty = from_wit(ty);
                    match $crate::expect($crate::with(|g| g.elab(&handle, &ty, borrow))) {
                        $crate::Elaborated::New { label, scoped } => {
                            iface::Elaborated::New(iface::Pending { label, scoped })
                        }
                        $crate::Elaborated::Existing(id) => iface::Elaborated::Existing(id),
                    }
                }
                fn fail(message: String) {
                    panic!("{message}")
                }
            }
        };
    };
}
