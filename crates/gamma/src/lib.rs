//! Γ, the context that binds trace labels to resources (see `docs/replay-labels.md`).
//!
//! A label is bound when a resource first crosses the boundary between the guest and the host,
//! and the binding is consumed when the resource moves back to its owner or is dropped. While
//! it is bound, every use of the label refers to the same resource, named by its identity: a
//! `u32` that is distinct among the live resources of the same owner.
//!
//! [`Gamma`] keeps the bindings and checks each operation's premises. [`Rule::of`] picks the
//! rule for an occurrence, and [`Gamma::relate`] and [`Gamma::elab`] apply it in the three
//! modes (Check, Synth, Elab), so that every tool that plays the host applies the same rules.
//! What stays with each tool is the walk over a value, which visits its occurrences in WAVE
//! print order.
//!
//! Handle values are WAVE handle labels without the `#`: `L` for an own handle, `borrow-L` for
//! a borrow (see [`handle`] and [`split_handle`]).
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

/// The side that sends a value: the guest for import arguments, export results and the
/// guest's drops, the host for import results, export arguments and the host's drops.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sender {
    Host,
    Guest,
}

impl fmt::Display for Sender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Sender::Host => "the host",
            Sender::Guest => "the guest",
        })
    }
}

/// The resource rules, one of which applies to each occurrence.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rule {
    /// The owner sends its own resource: `Γ, L : τ = id`.
    Bind,
    /// The host lends its own resource for the current export call: `Γ, L : &τ = id`.
    Lend,
    /// The other side gives the resource back to its owner: removes `L : τ = id`.
    Move,
    /// The other side lends the resource back to its owner: requires `L : τ = id` or
    /// `L : &τ = id`.
    Borrow,
}

impl Rule {
    /// The rule for an occurrence of a resource of `ty`, own or `borrow`, that `sender` sends.
    /// The owner invariant: the owner binds, and the other side uses. The guest lending its own
    /// resource has no rule: WIT can't express it, as host interfaces can't name the guest's
    /// resources.
    pub fn of(ty: &ResourceType, borrow: bool, sender: Sender) -> Result<Rule, Error> {
        let owner_sends = matches!(
            (ty.owner, sender),
            (Owner::Host, Sender::Host) | (Owner::Guest, Sender::Guest)
        );
        match (owner_sends, borrow, sender) {
            (true, false, _) => Ok(Rule::Bind),
            (true, true, Sender::Host) => Ok(Rule::Lend),
            (true, true, Sender::Guest) => Err(Error::GuestLends { ty: ty.clone() }),
            (false, false, _) => Ok(Rule::Move),
            (false, true, _) => Ok(Rule::Borrow),
        }
    }
}

/// The handle value of an occurrence: `L`, or `borrow-L` for a borrow.
pub fn handle(label: &str, borrow: bool) -> String {
    if borrow {
        format!("borrow-{label}")
    } else {
        label.to_string()
    }
}

/// Splits a handle value into whether it is a borrow, and its label: `borrow-c` gives
/// `(true, "c")`.
pub fn split_handle(handle: &str) -> (bool, &str) {
    match handle.strip_prefix("borrow-") {
        Some(label) => (true, label),
        None => (false, handle),
    }
}

/// What Elab makes of an occurrence the host sends.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Elaborated {
    /// Bind or Lend: `label` is free. The caller makes the resource, and then calls
    /// [`Gamma::bind`] with its identity.
    New { label: String, scoped: bool },
    /// Move or Borrow: the identity of the resource bound to the label, which Move unbound.
    Existing(u32),
}

/// `L : τ = id`, or `L : &τ = id` when `scoped`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub ty: ResourceType,
    pub id: u32,
    /// Lent by the host for the current export call.
    pub scoped: bool,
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
    /// The guest lends its own resource, which has no rule.
    GuestLends { ty: ResourceType },
    /// Check: the trace's handle value is own where the sender's is a borrow, or the reverse.
    /// `borrow` is the trace's.
    HandleKind {
        label: String,
        borrow: bool,
        sender: Sender,
    },
    /// Check: the trace's label is bound to another resource than the one the sender sent.
    /// `sent` is the label of the resource sent, if it has one.
    Mismatch {
        label: String,
        sent: Option<String>,
        sender: Sender,
    },
    /// Synth: the sender gives back or lends back a resource that has no label.
    Unlabeled { ty: ResourceType, sender: Sender },
    /// The sender drops a resource of its own, which the other side holds.
    CantDrop {
        label: String,
        ty: ResourceType,
        sender: Sender,
    },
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
            Error::GuestLends { ty } => {
                write!(f, "the guest lends its own {ty}, which WIT can't express")
            }
            Error::HandleKind {
                label,
                borrow,
                sender,
            } => {
                let kind = |b: bool| if b { "a borrow" } else { "an own handle" };
                write!(
                    f,
                    "the trace has {} #{label}, where {sender} has {}",
                    kind(*borrow),
                    kind(!*borrow)
                )
            }
            Error::Mismatch {
                label,
                sent,
                sender,
            } => match sent {
                Some(sent) => write!(f, "the trace has #{label}, {sender} sent #{sent}"),
                None => write!(
                    f,
                    "the trace has #{label}, {sender} sent a resource without a label"
                ),
            },
            Error::Unlabeled { ty, sender } => {
                write!(f, "{sender} sent a {} that has no label", ty.name)
            }
            Error::CantDrop { label, ty, sender } => {
                write!(f, "#{label} is a {}, which {sender} can't drop", ty.name)
            }
        }
    }
}

impl std::error::Error for Error {}

/// Γ: the live bindings of a run, and the counter of fresh labels.
#[derive(Default, Debug)]
pub struct Gamma {
    // A `BTreeMap`, so that `live` lists labels in a deterministic order.
    bindings: BTreeMap<String, Binding>,
    /// The highest number of a fresh label, or of a bound label of that form. Never reused.
    last: u32,
}

impl Gamma {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind (`scoped = false`) or Lend (`scoped = true`): `Γ, L : τ = id` or `Γ, L : &τ = id`.
    /// A label of the fresh form, e.g. `counter-3`, advances the counter past its number, so
    /// that a run binding the labels of a recording, and going on past it, counts on as the
    /// recorded run did.
    pub fn bind(&mut self, label: &str, ty: &ResourceType, id: u32, scoped: bool) -> Result<(), Error> {
        if self.bindings.contains_key(label) {
            return Err(Error::AlreadyBound {
                label: label.to_string(),
            });
        }
        if let Some(n) = fresh_number(label, ty) {
            self.last = self.last.max(n);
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

    /// Move: removes `L : τ = id`, which must not be lent, and returns `id`. Private, so that
    /// every Move goes through `relate` or `elab`, which pick the rule.
    fn consume(&mut self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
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
    /// Private, as `consume`.
    fn lookup(&self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
        Ok(self.get(label, ty)?.id)
    }

    /// The host's drop of the own handle value `handle`, e.g. `session-2`: a Move whose type is
    /// known only from Γ, and must be the guest's. Removes `L : τ = id` and returns `τ` and
    /// `id`. (The guest's drops have a type, so they are relate's Move.)
    pub fn take(&mut self, handle: &str) -> Result<(ResourceType, u32), Error> {
        let label = checked_label(handle, false, Sender::Host)?;
        let binding = self.bindings.get(label).ok_or_else(|| Error::NotBound {
            label: label.to_string(),
        })?;
        if Rule::of(&binding.ty, false, Sender::Host)? != Rule::Move {
            return Err(Error::CantDrop {
                label: label.to_string(),
                ty: binding.ty.clone(),
                sender: Sender::Host,
            });
        }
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
    /// among the live resources of the same owner. A host that sends the same resource twice
    /// binds two labels to one identity; the first label, in order, is returned. The two
    /// handles are indistinguishable to the host, so either is right.
    pub fn label_of(&self, ty: &ResourceType, id: u32) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(_, binding)| binding.ty == *ty && binding.id == id)
            .map(|(label, _)| label.as_str())
    }

    /// A label not in `dom(Γ)`: τ's short name and the next value of a counter that is never
    /// reused, e.g. `counter-3`. Numbers whose label is bound are skipped, for a run that binds
    /// labels from a trace and then keeps going past its end. It only returns a name; the
    /// `bind` that follows claims it.
    fn fresh(&mut self, ty: &ResourceType) -> String {
        loop {
            self.last += 1;
            let label = format!("{}-{}", ty.short_name(), self.last);
            if !self.bindings.contains_key(&label) {
                return label;
            }
        }
    }

    /// Check (`expected`, the trace's handle value) or Synth (`None`) of an occurrence that
    /// `sender` sends: the resource `id` of `ty`, own or `borrow`. Applies its rule, and
    /// returns the occurrence's handle value, e.g. `borrow-c`.
    ///
    /// Synth takes the label from Γ: a fresh one for Bind and Lend, the resource's own for
    /// Move and Borrow. Check takes it from the trace, and requires Move and Borrow to find
    /// the resource sent. Relating with the host as the sender and an expected value binds the
    /// trace's label to a resource the host made itself. On an error, Γ is unchanged.
    pub fn relate(
        &mut self,
        ty: &ResourceType,
        id: u32,
        borrow: bool,
        sender: Sender,
        expected: Option<&str>,
    ) -> Result<String, Error> {
        let rule = Rule::of(ty, borrow, sender)?;
        let label = match expected {
            Some(expected) => checked_label(expected, borrow, sender)?.to_string(),
            None => match rule {
                Rule::Bind | Rule::Lend => self.fresh(ty),
                Rule::Move | Rule::Borrow => self
                    .label_of(ty, id)
                    .ok_or_else(|| Error::Unlabeled {
                        ty: ty.clone(),
                        sender,
                    })?
                    .to_string(),
            },
        };
        match rule {
            Rule::Bind | Rule::Lend => self.bind(&label, ty, id, rule == Rule::Lend)?,
            Rule::Move | Rule::Borrow => {
                let binding = self.get(&label, ty)?;
                if rule == Rule::Move && binding.scoped {
                    return Err(Error::Lent { label });
                }
                if binding.id != id {
                    return Err(Error::Mismatch {
                        sent: self.label_of(ty, id).map(str::to_string),
                        label,
                        sender,
                    });
                }
                if rule == Rule::Move {
                    self.bindings.remove(&label);
                }
            }
        }
        Ok(handle(&label, borrow))
    }

    /// Elab of an occurrence the host sends, under the handle value `handle`, e.g. `c` or
    /// `borrow-c`, from the trace or chosen by the tool. Move and Borrow return the identity
    /// bound to the label, and Move unbinds it. Bind and Lend check that the label is free and
    /// return it, for the caller to make the resource and `bind` it. On an error, Γ is
    /// unchanged.
    pub fn elab(&mut self, handle: &str, ty: &ResourceType, borrow: bool) -> Result<Elaborated, Error> {
        let rule = Rule::of(ty, borrow, Sender::Host)?;
        let label = checked_label(handle, borrow, Sender::Host)?;
        match rule {
            Rule::Bind | Rule::Lend => {
                if self.bindings.contains_key(label) {
                    return Err(Error::AlreadyBound {
                        label: label.to_string(),
                    });
                }
                Ok(Elaborated::New {
                    label: label.to_string(),
                    scoped: rule == Rule::Lend,
                })
            }
            Rule::Move => Ok(Elaborated::Existing(self.consume(label, ty)?)),
            Rule::Borrow => Ok(Elaborated::Existing(self.lookup(label, ty)?)),
        }
    }

    /// Elab with the label chosen (fuzz, dialog): the handle values the host may send for an
    /// occurrence of `ty`, own or `borrow`. Bind and Lend: one fresh label. Move and Borrow:
    /// the labels bound, not lent, at τ, except those in `used`, the handle values the same
    /// value already has, so that it doesn't pass a resource twice. Γ is unchanged; Elab of the
    /// chosen value applies the rules.
    pub fn choices(&mut self, ty: &ResourceType, borrow: bool, used: &[impl AsRef<str>]) -> Vec<String> {
        let rule = Rule::of(ty, borrow, Sender::Host).expect("the host has a rule for each occurrence");
        match rule {
            Rule::Bind | Rule::Lend => vec![handle(&self.fresh(ty), borrow)],
            Rule::Move | Rule::Borrow => {
                let used: Vec<&str> = used.iter().map(|h| split_handle(h.as_ref()).1).collect();
                self.live(ty)
                    .into_iter()
                    .filter(|label| !used.contains(label))
                    .map(|label| handle(label, borrow))
                    .collect()
            }
        }
    }

    /// The bindings, lent ones included, in label order.
    pub fn bindings(&self) -> impl Iterator<Item = (&str, &Binding)> {
        self.bindings
            .iter()
            .map(|(label, binding)| (label.as_str(), binding))
    }

    /// The labels bound, not lent, at τ, in order.
    fn live(&self, ty: &ResourceType) -> Vec<&str> {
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

/// The number of a label of the fresh form for τ, e.g. 3 for `counter-3`.
fn fresh_number(label: &str, ty: &ResourceType) -> Option<u32> {
    let n = label.strip_prefix(ty.short_name())?.strip_prefix('-')?;
    if n.starts_with('0') {
        return None;
    }
    n.parse().ok()
}

/// The label of the trace's handle value, which must be own or a borrow as the sender's is.
fn checked_label(handle: &str, borrow: bool, sender: Sender) -> Result<&str, Error> {
    let (is_borrow, label) = split_handle(handle);
    if is_borrow != borrow {
        return Err(Error::HandleKind {
            label: label.to_string(),
            borrow: is_borrow,
            sender,
        });
    }
    Ok(label)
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
        g.bind("a", &counter(), 2, false).unwrap();
        g.bind("c", &counter(), 1, true).unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        assert_eq!(
            g.consume("c", &counter()),
            Err(Error::Lent { label: "c".into() })
        );
        assert!(matches!(g.take("c"), Err(Error::CantDrop { .. })));
        assert_eq!(g.live(&counter()), vec!["a"]);
        // The end of the call removes only the lent binding.
        g.end_scope();
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::NotBound { label: "c".into() })
        );
        assert_eq!(g.lookup("a", &counter()), Ok(2));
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
    fn fresh_skips_bound_labels() {
        let mut g = Gamma::new();
        // As a trace would bind it.
        g.bind("counter-1", &counter(), 1, false).unwrap();
        assert_eq!(g.fresh(&counter()), "counter-2");
    }

    #[test]
    fn binding_a_fresh_form_label_advances_the_counter() {
        let mut g = Gamma::new();
        // A recording's labels, bound as a replay binds them, even once they are gone.
        g.bind("session-3", &session(), 1, false).unwrap();
        g.consume("session-3", &session()).unwrap();
        assert_eq!(g.fresh(&counter()), "counter-4");
        // Not other labels, nor numbers of another form, nor smaller ones.
        for label in ["c", "counter", "counter-x", "counter-07", "session-9", "counter-2"] {
            g.bind(label, &counter(), 2, false).unwrap();
        }
        assert_eq!(g.fresh(&counter()), "counter-5");
    }

    #[test]
    fn rules() {
        use Rule::*;
        use Sender::{Guest, Host};
        let of = |ty: &ResourceType, borrow, s| Rule::of(ty, borrow, s);
        assert_eq!(of(&counter(), false, Host), Ok(Bind));
        assert_eq!(of(&counter(), true, Host), Ok(Lend));
        assert_eq!(of(&counter(), false, Guest), Ok(Move));
        assert_eq!(of(&counter(), true, Guest), Ok(Borrow));
        assert_eq!(of(&session(), false, Guest), Ok(Bind));
        assert_eq!(
            of(&session(), true, Guest),
            Err(Error::GuestLends { ty: session() })
        );
        assert_eq!(of(&session(), false, Host), Ok(Move));
        assert_eq!(of(&session(), true, Host), Ok(Borrow));
    }

    #[test]
    fn handle_values() {
        assert_eq!(handle("c", false), "c");
        assert_eq!(handle("c", true), "borrow-c");
        assert_eq!(split_handle("borrow-c"), (true, "c"));
        assert_eq!(split_handle("c"), (false, "c"));
    }

    #[test]
    fn synth() {
        let mut g = Gamma::new();
        // The host returns a counter, which the guest borrows, then gives back.
        let c = g.relate(&counter(), 7, false, Sender::Host, None).unwrap();
        assert_eq!(c, "counter-1");
        assert_eq!(
            g.relate(&counter(), 7, true, Sender::Guest, None),
            Ok("borrow-counter-1".to_string())
        );
        assert_eq!(
            g.relate(&counter(), 7, false, Sender::Guest, None),
            Ok("counter-1".to_string())
        );
        assert_eq!(g.bindings().count(), 0);
        // A resource that has no label.
        let err = g.relate(&counter(), 7, false, Sender::Guest, None).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest sent a test:host/types@0.1.0.counter that has no label"
        );
    }

    #[test]
    fn synth_lend_ends_with_the_scope() {
        let mut g = Gamma::new();
        let c = g.relate(&counter(), 1, true, Sender::Host, None).unwrap();
        assert_eq!(c, "borrow-counter-1");
        assert_eq!(
            g.relate(&counter(), 1, false, Sender::Guest, None),
            Err(Error::Lent {
                label: "counter-1".into()
            })
        );
        g.end_scope();
        assert_eq!(g.bindings().count(), 0);
    }

    #[test]
    fn guest_lending_takes_no_label() {
        let mut g = Gamma::new();
        let err = g.relate(&session(), 1, true, Sender::Guest, None).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest lends its own session, which WIT can't express"
        );
        assert_eq!(g.fresh(&session()), "session-1");
    }

    #[test]
    fn check() {
        let mut g = Gamma::new();
        // The guest returns a session; the trace names it `s`.
        assert_eq!(
            g.relate(&session(), 3, false, Sender::Guest, Some("s")),
            Ok("s".to_string())
        );
        assert_eq!(g.lookup("s", &session()), Ok(3));
        // A borrow the guest sends must find the resource the trace names.
        g.bind("c", &counter(), 1, false).unwrap();
        g.bind("d", &counter(), 2, false).unwrap();
        assert_eq!(
            g.relate(&counter(), 1, true, Sender::Guest, Some("borrow-c")),
            Ok("borrow-c".to_string())
        );
        let err = g
            .relate(&counter(), 2, false, Sender::Guest, Some("c"))
            .unwrap_err();
        assert_eq!(err.to_string(), "the trace has #c, the guest sent #d");
        // A failed Move leaves Γ unchanged.
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        let err = g
            .relate(&counter(), 9, true, Sender::Guest, Some("borrow-c"))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the trace has #c, the guest sent a resource without a label"
        );
    }

    #[test]
    fn check_handle_kind() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, false).unwrap();
        let err = g
            .relate(&counter(), 1, false, Sender::Guest, Some("borrow-c"))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the trace has a borrow #c, where the guest has an own handle"
        );
        assert_eq!(g.lookup("c", &counter()), Ok(1));
    }

    #[test]
    fn check_from_the_host() {
        // A resource the host made itself, e.g. a WASI stream, under the trace's label.
        let mut g = Gamma::new();
        assert_eq!(
            g.relate(&counter(), 5, false, Sender::Host, Some("out")),
            Ok("out".to_string())
        );
        assert_eq!(g.lookup("out", &counter()), Ok(5));
    }

    #[test]
    fn elab() {
        let mut g = Gamma::new();
        // Bind: a host resource under a free label, which the caller then binds.
        assert_eq!(
            g.elab("c", &counter(), false),
            Ok(Elaborated::New {
                label: "c".into(),
                scoped: false
            })
        );
        g.bind("c", &counter(), 1, false).unwrap();
        assert_eq!(
            g.elab("c", &counter(), false),
            Err(Error::AlreadyBound { label: "c".into() })
        );
        // Lend.
        assert_eq!(
            g.elab("borrow-d", &counter(), true),
            Ok(Elaborated::New {
                label: "d".into(),
                scoped: true
            })
        );
        // Borrow and Move: a guest resource the host holds.
        g.bind("s", &session(), 4, false).unwrap();
        assert_eq!(g.elab("borrow-s", &session(), true), Ok(Elaborated::Existing(4)));
        assert_eq!(g.elab("s", &session(), false), Ok(Elaborated::Existing(4)));
        assert_eq!(
            g.elab("s", &session(), false),
            Err(Error::NotBound { label: "s".into() })
        );
        assert!(matches!(
            g.elab("c", &session(), false),
            Err(Error::WrongType { .. })
        ));
        assert!(matches!(
            g.elab("s", &session(), true),
            Err(Error::HandleKind { .. })
        ));
    }

    #[test]
    fn take_is_the_hosts_drop() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, false).unwrap();
        g.bind("s", &session(), 2, false).unwrap();
        assert_eq!(
            g.take("c").unwrap_err().to_string(),
            "#c is a test:host/types@0.1.0.counter, which the host can't drop"
        );
        assert_eq!(
            g.take("borrow-s").unwrap_err().to_string(),
            "the trace has a borrow #s, where the host has an own handle"
        );
        // Failed drops leave Γ unchanged.
        assert_eq!(g.bindings().count(), 2);
        assert_eq!(g.take("s"), Ok((session(), 2)));
    }

    #[test]
    fn choices() {
        let mut g = Gamma::new();
        let none: &[&str] = &[];
        // Bind and Lend: a fresh label, not yet bound.
        assert_eq!(g.choices(&counter(), false, none), vec!["counter-1"]);
        assert_eq!(g.choices(&counter(), true, none), vec!["borrow-counter-2"]);
        assert_eq!(g.bindings().count(), 0);
        // Move and Borrow: the live labels at τ the value doesn't use already.
        g.bind("a", &session(), 1, false).unwrap();
        g.bind("b", &session(), 2, false).unwrap();
        g.bind("c", &counter(), 3, false).unwrap();
        assert_eq!(g.choices(&session(), false, none), vec!["a", "b"]);
        assert_eq!(g.choices(&session(), true, &["a"]), vec!["borrow-b"]);
        assert_eq!(g.choices(&session(), false, &["borrow-a", "b"]), Vec::<String>::new());
    }

    #[test]
    fn bindings() {
        let mut g = Gamma::new();
        g.bind("b", &session(), 2, false).unwrap();
        g.bind("a", &counter(), 1, true).unwrap();
        let all: Vec<_> = g.bindings().map(|(l, b)| (l, b.id, b.scoped)).collect();
        assert_eq!(all, vec![("a", 1, true), ("b", 2, false)]);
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
