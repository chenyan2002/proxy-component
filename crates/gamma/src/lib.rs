//! Γ, the context that binds trace labels to resources (see `docs/replay-labels.md`).
//!
//! A label is bound when a resource first crosses the boundary between the guest and the host,
//! and the binding is consumed when the resource moves back to its owner or is dropped. While
//! it is bound, every use of the label refers to the same resource, named by its identity: a
//! `u32` that is distinct among the live resources of the same owner.
//!
//! The generated components apply the rules: they pick, for each resource position, which
//! operation to call. This crate only keeps the bindings and checks each operation's premises.
use std::collections::BTreeMap;
use std::fmt;

/// Whose resource it is: `Host` for a type in an interface the guest imports, `Guest` for one
/// in an interface it exports. The owner creates and destroys the resources of its types.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Owner {
    Host,
    Guest,
}

/// τ: a resource type of the guest's world. Both fields matter: a guest that imports and
/// exports the same interface has two types with each name.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ResourceType {
    pub owner: Owner,
    /// The qualified WIT name, e.g. `test:host/types@0.1.0.counter`.
    pub name: String,
}

impl ResourceType {
    pub fn new(owner: Owner, name: impl Into<String>) -> Self {
        Self {
            owner,
            name: name.into(),
        }
    }
    /// The resource's own name, the last part of `name`, e.g. `counter`.
    pub fn short_name(&self) -> &str {
        self.name.rsplit('.').next().unwrap_or(&self.name)
    }
}

impl fmt::Display for ResourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.short_name())
    }
}

/// `L : τ = id`, or `L : &τ = id` when `scoped`.
#[derive(Clone, Debug)]
struct Binding {
    ty: ResourceType,
    id: u32,
    /// Lent by the host for the current export call.
    scoped: bool,
}

/// An operation whose premises don't hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// The label is used before it is bound, or after a move or drop.
    NotBound { label: String },
    /// The label is bound again while live.
    AlreadyBound { label: String },
    /// The label is bound at one type and used at another.
    WrongType {
        label: String,
        bound: ResourceType,
        used: ResourceType,
    },
    /// A lent label is moved or dropped.
    Lent { label: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotBound { label } => write!(f, "#{label} is not bound"),
            Error::AlreadyBound { label } => write!(f, "#{label} is already bound"),
            // With the same short name, say which is which.
            Error::WrongType { label, bound, used } if bound.short_name() == used.short_name() => {
                let whose = |ty: &ResourceType| match ty.owner {
                    Owner::Host => "the host's",
                    Owner::Guest => "the guest's",
                };
                write!(
                    f,
                    "#{label} is bound at {} ({}), used at {} ({})",
                    bound.name,
                    whose(bound),
                    used.name,
                    whose(used)
                )
            }
            Error::WrongType { label, bound, used } => {
                write!(f, "#{label} is bound at {bound}, used at {used}")
            }
            Error::Lent { label } => write!(f, "#{label} is lent; it can't be moved or dropped"),
        }
    }
}

impl std::error::Error for Error {}

/// Γ: the live bindings of a run, and the counter of fresh labels.
#[derive(Default, Debug)]
pub struct Gamma {
    // A `BTreeMap`, so that `live` lists labels in a deterministic order.
    bindings: BTreeMap<String, Binding>,
    /// The number of the last fresh label. Never reused.
    last: u32,
}

impl Gamma {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind (`scoped = false`) or Lend (`scoped = true`): `Γ, L : τ = id` or `Γ, L : &τ = id`.
    pub fn bind(&mut self, label: &str, ty: &ResourceType, id: u32, scoped: bool) -> Result<(), Error> {
        if self.bindings.contains_key(label) {
            return Err(Error::AlreadyBound {
                label: label.to_string(),
            });
        }
        self.bindings.insert(
            label.to_string(),
            Binding {
                ty: ty.clone(),
                id,
                scoped,
            },
        );
        Ok(())
    }

    /// Move: removes `L : τ = id`, which must not be lent, and returns `id`.
    pub fn consume(&mut self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
        let binding = self.get(label, ty)?;
        if binding.scoped {
            return Err(Error::Lent {
                label: label.to_string(),
            });
        }
        let id = binding.id;
        self.bindings.remove(label);
        Ok(id)
    }

    /// Borrow: requires `L : τ = id` or `L : &τ = id`, and returns `id`. Γ is unchanged.
    pub fn lookup(&self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
        Ok(self.get(label, ty)?.id)
    }

    /// Move, for the host's `drop #L`, whose type is known only from Γ: removes `L : τ = id`
    /// and returns `τ` and `id`.
    pub fn take(&mut self, label: &str) -> Result<(ResourceType, u32), Error> {
        let binding = self.bindings.get(label).ok_or_else(|| Error::NotBound {
            label: label.to_string(),
        })?;
        if binding.scoped {
            return Err(Error::Lent {
                label: label.to_string(),
            });
        }
        let binding = self.bindings.remove(label).unwrap();
        Ok((binding.ty, binding.id))
    }

    /// Ends the current export call: removes its lent bindings, `Γ ∖ lent(Γ)`.
    pub fn end_scope(&mut self) {
        self.bindings.retain(|_, binding| !binding.scoped);
    }

    /// Γ⁻¹: the label bound to `(τ, id)`, lent or not. Unique, because identities are distinct
    /// among the live resources of the same owner.
    pub fn label_of(&self, ty: &ResourceType, id: u32) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(_, binding)| binding.ty == *ty && binding.id == id)
            .map(|(label, _)| label.as_str())
    }

    /// A label not in `dom(Γ)`: τ's short name and the next value of a counter that is never
    /// reused, e.g. `counter-3`. It only returns a name; the `bind` that follows claims it.
    pub fn fresh(&mut self, ty: &ResourceType) -> String {
        loop {
            self.last += 1;
            let label = format!("{}-{}", ty.short_name(), self.last);
            // Every label of the modes that call `fresh` comes from it, so this always holds
            // the first time. The loop only guards labels bound by hand, e.g. in tests.
            if !self.bindings.contains_key(&label) {
                return label;
            }
        }
    }

    /// The labels bound, not lent, at τ, in order.
    pub fn live(&self, ty: &ResourceType) -> Vec<&str> {
        self.bindings
            .iter()
            .filter(|(_, binding)| binding.ty == *ty && !binding.scoped)
            .map(|(label, _)| label.as_str())
            .collect()
    }

    fn get(&self, label: &str, ty: &ResourceType) -> Result<&Binding, Error> {
        let binding = self.bindings.get(label).ok_or_else(|| Error::NotBound {
            label: label.to_string(),
        })?;
        if binding.ty != *ty {
            return Err(Error::WrongType {
                label: label.to_string(),
                bound: binding.ty.clone(),
                used: ty.clone(),
            });
        }
        Ok(binding)
    }
}

/// Splits a handle value's label, as `Value::unwrap_handle` returns it, into whether it is a
/// borrow and the label it refers to: `borrow-c` is a borrow of `c`.
pub fn split_borrow(label: &str) -> (bool, &str) {
    match label.strip_prefix("borrow-") {
        Some(label) => (true, label),
        None => (false, label),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter() -> ResourceType {
        ResourceType::new(Owner::Host, "test:host/types@0.1.0.counter")
    }
    fn session() -> ResourceType {
        ResourceType::new(Owner::Guest, "test:guest/api@0.1.0.session")
    }

    #[test]
    fn bind_then_move() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 7, false).unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(7));
        assert_eq!(g.consume("c", &counter()), Ok(7));
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::NotBound { label: "c".into() })
        );
    }

    #[test]
    fn label_reused_after_its_lifetime() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, false).unwrap();
        g.consume("c", &counter()).unwrap();
        // The same label now names another resource, even of another type.
        g.bind("c", &session(), 2, false).unwrap();
        assert_eq!(g.lookup("c", &session()), Ok(2));
    }

    #[test]
    fn no_shadowing() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, false).unwrap();
        assert_eq!(
            g.bind("c", &session(), 1, false),
            Err(Error::AlreadyBound { label: "c".into() })
        );
    }

    #[test]
    fn wrong_type() {
        let mut g = Gamma::new();
        g.bind("s", &session(), 1, false).unwrap();
        let err = g.consume("s", &counter()).unwrap_err();
        assert_eq!(err.to_string(), "#s is bound at session, used at counter");
        // A failed operation leaves Γ unchanged.
        assert_eq!(g.lookup("s", &session()), Ok(1));
    }

    #[test]
    fn wrong_type_with_the_same_short_name() {
        let mut g = Gamma::new();
        let tally = ResourceType::new(Owner::Guest, "test:guest/tally@0.1.0.counter");
        g.bind("c", &counter(), 1, false).unwrap();
        let err = g.lookup("c", &tally).unwrap_err();
        assert_eq!(
            err.to_string(),
            "#c is bound at test:host/types@0.1.0.counter (the host's), \
             used at test:guest/tally@0.1.0.counter (the guest's)"
        );
    }

    #[test]
    fn same_name_different_owner() {
        let imported = ResourceType::new(Owner::Host, "foo:bar/x.r");
        let exported = ResourceType::new(Owner::Guest, "foo:bar/x.r");
        let mut g = Gamma::new();
        g.bind("r", &imported, 3, false).unwrap();
        assert!(matches!(
            g.lookup("r", &exported),
            Err(Error::WrongType { .. })
        ));
        // Equal identities in the two spaces don't meet.
        g.bind("s", &exported, 3, false).unwrap();
        assert_eq!(g.label_of(&imported, 3), Some("r"));
        assert_eq!(g.label_of(&exported, 3), Some("s"));
    }

    #[test]
    fn lend_is_scoped() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, true).unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        assert_eq!(
            g.consume("c", &counter()),
            Err(Error::Lent { label: "c".into() })
        );
        assert_eq!(g.take("c"), Err(Error::Lent { label: "c".into() }));
        assert!(g.live(&counter()).is_empty());
        g.end_scope();
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::NotBound { label: "c".into() })
        );
    }

    #[test]
    fn end_scope_keeps_bindings() {
        let mut g = Gamma::new();
        g.bind("a", &counter(), 1, false).unwrap();
        g.bind("b", &counter(), 2, true).unwrap();
        g.end_scope();
        assert_eq!(g.lookup("a", &counter()), Ok(1));
        assert!(g.lookup("b", &counter()).is_err());
    }

    #[test]
    fn take_returns_the_type() {
        let mut g = Gamma::new();
        g.bind("s", &session(), 4, false).unwrap();
        assert_eq!(g.take("s"), Ok((session(), 4)));
        assert_eq!(g.take("s"), Err(Error::NotBound { label: "s".into() }));
    }

    #[test]
    fn fresh_labels() {
        let mut g = Gamma::new();
        let a = g.fresh(&counter());
        g.bind(&a, &counter(), 1, false).unwrap();
        let b = g.fresh(&session());
        assert_eq!(a, "counter-1");
        assert_eq!(b, "session-2");
        // Skipped when nobody binds it, and never reused.
        let c = g.fresh(&counter());
        assert_eq!(c, "counter-3");
        g.consume("counter-1", &counter()).unwrap();
        assert_eq!(g.fresh(&counter()), "counter-4");
    }

    #[test]
    fn fresh_avoids_bound_labels() {
        let mut g = Gamma::new();
        g.bind("counter-1", &counter(), 1, false).unwrap();
        assert_eq!(g.fresh(&counter()), "counter-2");
    }

    #[test]
    fn fresh_is_unique_across_same_short_names() {
        let v1 = ResourceType::new(Owner::Host, "wasi:io/streams@0.2.0.output-stream");
        let v2 = ResourceType::new(Owner::Host, "wasi:io/streams@0.2.6.output-stream");
        let mut g = Gamma::new();
        let a = g.fresh(&v1);
        g.bind(&a, &v1, 1, false).unwrap();
        let b = g.fresh(&v2);
        assert_ne!(a, b);
    }

    #[test]
    fn live_and_label_of() {
        let mut g = Gamma::new();
        g.bind("b", &session(), 2, false).unwrap();
        g.bind("a", &session(), 1, false).unwrap();
        g.bind("c", &counter(), 1, false).unwrap();
        assert_eq!(g.live(&session()), vec!["a", "b"]);
        assert_eq!(g.label_of(&session(), 2), Some("b"));
        assert_eq!(g.label_of(&counter(), 2), None);
    }

    #[test]
    fn split() {
        assert_eq!(split_borrow("borrow-c"), (true, "c"));
        assert_eq!(split_borrow("c"), (false, "c"));
    }
}

thread_local! {
    /// The Γ of the component instance that links this crate: one per run.
    static GAMMA: std::cell::RefCell<Gamma> = std::cell::RefCell::new(Gamma::new());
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
                fn consume(label: String, ty: iface::ResourceType) -> u32 {
                    let ty = from_wit(ty);
                    $crate::expect($crate::with(|g| g.consume(&label, &ty)))
                }
                fn lookup(label: String, ty: iface::ResourceType) -> u32 {
                    let ty = from_wit(ty);
                    $crate::expect($crate::with(|g| g.lookup(&label, &ty)))
                }
                fn take(label: String) -> (iface::ResourceType, u32) {
                    let (ty, id) = $crate::expect($crate::with(|g| g.take(&label)));
                    (to_wit(ty), id)
                }
                fn end_scope() {
                    $crate::with(|g| g.end_scope())
                }
                fn label_of(ty: iface::ResourceType, id: u32) -> Option<String> {
                    let ty = from_wit(ty);
                    $crate::with(|g| g.label_of(&ty, id).map(str::to_string))
                }
                fn fresh(ty: iface::ResourceType) -> String {
                    let ty = from_wit(ty);
                    $crate::with(|g| g.fresh(&ty))
                }
                fn live(ty: iface::ResourceType) -> Vec<String> {
                    let ty = from_wit(ty);
                    $crate::with(|g| g.live(&ty).into_iter().map(str::to_string).collect())
                }
                fn fail(message: String) {
                    panic!("{message}")
                }
            }
        };
    };
}
