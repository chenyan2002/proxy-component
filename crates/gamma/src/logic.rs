//! Γ's bindings and rules, and the glue that exports them as `proxy:util/gamma`.
use std::collections::BTreeMap;
use std::fmt;

use crate::*;

/// The resource rules, one of which applies to each occurrence.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rule {
    /// The owner sends its own resource: `Γ, L : τ = id`.
    Bind,
    /// The host lends its own resource to a task: `Γ, L : &τ = id`, until the task returns.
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

/// `L : τ = ι`, or `L : τ` while ι is not known yet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub kind: Kind,
    /// Its location, once known. A stream or future has one from when it is bound.
    pub location: Option<Location>,
    /// The task it belongs to: the one a resource is lent to, or the one a subtask or thread
    /// runs in.
    pub scope: Option<String>,
}

impl Binding {
    fn new(kind: Kind, scope: Option<&str>) -> Self {
        let location = kind.has_ends().then(|| Location::Pair(EndPair::out()));
        Binding {
            kind,
            location,
            scope: scope.map(str::to_string),
        }
    }
    /// The guest handles it holds now: a subtask's, or a stream's or future's ends in the
    /// guest.
    fn handles(&self) -> impl Iterator<Item = Slot> {
        self.location.into_iter().flat_map(|l| l.handles())
    }
    /// A resource lent for its scope, `L : &τ`.
    pub fn lent(&self) -> bool {
        matches!(self.kind, Kind::Resource(_)) && self.scope.is_some()
    }
}

/// An operation whose premises don't hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// The label is used before it is bound, or after it was consumed.
    NotBound { label: String },
    /// The label is bound again while live.
    AlreadyBound { label: String },
    /// The label is bound at one type and used at another.
    WrongType {
        label: String,
        bound: Kind,
        used: Kind,
    },
    /// The label is bound, but its location is not known yet.
    Unmade { label: String },
    /// A lent label is moved or dropped.
    Lent { label: String },
    /// The guest lends its own resource, which has no rule.
    GuestLends { ty: ResourceType },
    /// The host lends a resource outside of any task.
    Unscoped { ty: ResourceType },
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
    /// The sender drops what it can't: a resource of its own, which the other side holds, or
    /// something that is not a resource.
    CantDrop {
        label: String,
        kind: Kind,
        sender: Sender,
    },
    /// The binding is given a second location.
    Attached { label: String, location: Location },
    /// The binding is given a guest slot that another live binding has.
    Taken {
        label: String,
        location: Location,
        by: String,
    },
    /// An end of a stream or future is used where it isn't: put in the guest, or dropped, where
    /// it is `place`, or after it was dropped (`None`).
    EndAt {
        label: String,
        end: EndKind,
        place: Option<Place>,
    },
    /// The guest's handle names no stream or future end.
    NoEnd { slot: Slot },
    /// The label is not a stream or future, which has ends.
    NoEnds { label: String, kind: Kind },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotBound { label } => write!(f, "#{label} is not bound"),
            Error::AlreadyBound { label } => write!(f, "#{label} is already bound"),
            Error::WrongType { label, bound, used } => match (bound, used) {
                // With the same short name, say which is which.
                (Kind::Resource(b), Kind::Resource(u)) if b.short_name() == u.short_name() => {
                    let whose = |ty: &ResourceType| match ty.owner {
                        Owner::Host => "the host's",
                        Owner::Guest => "the guest's",
                    };
                    write!(
                        f,
                        "#{label} is bound at {} ({}), used at {} ({})",
                        b.name,
                        whose(b),
                        u.name,
                        whose(u)
                    )
                }
                (Kind::Resource(_), Kind::Resource(_)) => {
                    write!(f, "#{label} is bound at {bound}, used at {used}")
                }
                _ => write!(
                    f,
                    "#{label} is a {}, used as a {}",
                    bound.name(),
                    used.name()
                ),
            },
            Error::Unmade { label } => write!(f, "#{label} is bound, but not made yet"),
            Error::Lent { label } => write!(f, "#{label} is lent; it can't be moved or dropped"),
            Error::GuestLends { ty } => {
                write!(f, "the guest lends its own {ty}, which WIT can't express")
            }
            Error::Unscoped { ty } => write!(f, "the host lends a {ty} outside of any task"),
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
            Error::CantDrop {
                label,
                kind,
                sender,
            } => {
                write!(
                    f,
                    "#{label} is a {}, which {sender} can't drop",
                    kind.name()
                )
            }
            Error::Attached { label, location } => {
                write!(
                    f,
                    "#{label} already has its location, and is given {location}"
                )
            }
            Error::Taken {
                label,
                location,
                by,
            } => {
                write!(f, "#{label} is given {location}, which is #{by}'s")
            }
            Error::EndAt { label, end, place } => {
                write!(f, "#{label}'s {end} end is {}", place_text(*place))
            }
            Error::NoEnd { slot } => write!(
                f,
                "the guest's handle {} in instance {} is no stream or future end",
                slot.index, slot.instance
            ),
            Error::NoEnds { label, kind } => {
                write!(f, "#{label} is a {}, which has no ends", kind.name())
            }
        }
    }
}

impl std::error::Error for Error {}

/// Γ: the live bindings of a run, and the counters of fresh labels.
#[derive(Default, Debug)]
pub struct Gamma {
    // A `BTreeMap`, so that lookups and `live` go in a deterministic order.
    bindings: BTreeMap<String, Binding>,
    /// Per prefix, the highest number of a fresh label, or of a bound label of that form.
    /// Never reused.
    last: BTreeMap<String, u32>,
}

impl Gamma {
    pub fn new() -> Self {
        Self::default()
    }

    // The bindings, whatever their type.

    /// Binds `label`, which must be free. A label of the fresh form for its type, e.g.
    /// `counter-3`, advances that counter past its number, so that a run binding the labels of
    /// a recording, and going on past it, counts on as the recorded run did.
    fn insert(&mut self, label: &str, binding: Binding) -> Result<(), Error> {
        if self.bindings.contains_key(label) {
            return Err(Error::AlreadyBound {
                label: label.to_string(),
            });
        }
        let prefix = binding.kind.prefix();
        if let Some(n) = fresh_number(label, prefix) {
            let last = self.last.entry(prefix.to_string()).or_default();
            *last = (*last).max(n);
        }
        self.bindings.insert(label.to_string(), binding);
        Ok(())
    }

    /// A label not in `dom(Γ)`: τ's prefix and the next value of its counter, which is never
    /// reused, e.g. `counter-3`. Numbers whose label is bound are skipped, for a run that binds
    /// labels from a trace and then keeps going past its end. It only returns a name; the
    /// binding that follows claims it.
    fn fresh(&mut self, kind: &Kind) -> String {
        let prefix = kind.prefix();
        loop {
            let last = self.last.entry(prefix.to_string()).or_default();
            *last += 1;
            let label = format!("{prefix}-{last}");
            if !self.bindings.contains_key(&label) {
                return label;
            }
        }
    }

    /// The live binding of `label`, which must be at `ty`.
    fn get(&self, label: &str, kind: &Kind) -> Result<&Binding, Error> {
        let binding = self.bindings.get(label).ok_or_else(|| Error::NotBound {
            label: label.to_string(),
        })?;
        if binding.kind != *kind {
            return Err(Error::WrongType {
                label: label.to_string(),
                bound: binding.kind.clone(),
                used: kind.clone(),
            });
        }
        Ok(binding)
    }

    /// The scope of a resource the rule `rule` binds at `ty`: a Lend's is `scope`, which must
    /// be a live task, and other rules' none.
    fn lend_scope<'a>(
        &self,
        rule: Rule,
        ty: &ResourceType,
        scope: Option<&'a str>,
    ) -> Result<Option<&'a str>, Error> {
        match (rule, scope) {
            (Rule::Lend, None) => Err(Error::Unscoped { ty: ty.clone() }),
            (Rule::Lend, Some(task)) => {
                self.get(task, &Kind::Task)?;
                Ok(Some(task))
            }
            _ => Ok(None),
        }
    }

    /// The first live binding, in label order, that `f` accepts.
    fn find(&self, f: impl Fn(&Binding) -> bool) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(_, binding)| f(binding))
            .map(|(label, _)| label.as_str())
    }

    /// The binding of `label`, if live.
    pub fn binding(&self, label: &str) -> Option<&Binding> {
        self.bindings.get(label)
    }

    /// The bindings, in label order.
    pub fn bindings(&self) -> impl Iterator<Item = (&str, &Binding)> {
        self.bindings
            .iter()
            .map(|(label, binding)| (label.as_str(), binding))
    }

    /// Binds a new `label` of `kind`, with no location yet: Synth (`label` is `None`) takes a
    /// fresh one, e.g. `subtask-3`; Check and Elab take the trace's, which must be free. A
    /// thread runs in `task`, which must be a live task; a task runs in none. A subtask runs in
    /// `task`, or in none when no export is running: a call by a destructor of a resource the
    /// host drops. A stream or future is in no task, as it outlives the call it crosses in, and
    /// starts with both ends out of the guest. Returns the label. Resources are bound by their
    /// rules instead.
    pub fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error> {
        assert!(
            !matches!(kind, Kind::Resource(_)),
            "a resource is bound by its rules"
        );
        match kind {
            Kind::Task => assert!(task.is_none(), "a task runs in no task"),
            Kind::Thread => assert!(task.is_some(), "a thread runs in a task"),
            Kind::Stream | Kind::Future => {
                assert!(task.is_none(), "a {} is in no task", kind.prefix())
            }
            _ => {}
        }
        if let Some(task) = task {
            self.get(task, &Kind::Task)?;
        }
        let label = match label {
            Some(label) => label.to_string(),
            None => self.fresh(&kind),
        };
        self.insert(&label, Binding::new(kind, task))?;
        Ok(label)
    }

    /// Gives `label`, of `kind`, its location, once: a resource's proxy number once it is
    /// made, an object's slot once a hook sees it. A slot must be no other live binding's: the
    /// guest reuses a thread index or a handle only after its object is gone. A stream's or
    /// future's ends are put in the guest one at a time instead, by [`Gamma::attach_end`].
    pub fn attach(&mut self, label: &str, kind: &Kind, location: Location) -> Result<(), Error> {
        assert!(
            !kind.has_ends(),
            "a {kind}'s ends are attached one at a time"
        );
        assert!(kind.fits(&location), "a {kind} is never at {location}");
        if self.get(label, kind)?.location.is_some() {
            return Err(Error::Attached {
                label: label.to_string(),
                location,
            });
        }
        self.free(label, location)?;
        self.bindings.get_mut(label).unwrap().location = Some(location);
        Ok(())
    }

    /// Requires the guest slots of `location`, which `label` is to be at, to be no live
    /// binding's.
    fn free(&self, label: &str, location: Location) -> Result<(), Error> {
        let by = match location {
            Location::Thread(slot) => self.thread_holder(slot),
            _ => location.handles().find_map(|slot| self.handle_holder(slot)),
        };
        match by {
            Some(by) => Err(Error::Taken {
                label: label.to_string(),
                location,
                by: by.to_string(),
            }),
            None => Ok(()),
        }
    }

    /// The live binding that has the guest's handle `slot`: a subtask, or a stream or future
    /// with an end there.
    fn handle_holder(&self, slot: Slot) -> Option<&str> {
        self.find(|b| b.handles().any(|s| s == slot))
    }

    /// The live task or thread that has the guest's thread index `slot`.
    fn thread_holder(&self, slot: Slot) -> Option<&str> {
        self.find(|b| b.location == Some(Location::Thread(slot)))
    }

    /// The task, and the spawned thread if it is one, that the guest's thread `slot` runs: what
    /// a hook's `thread` names. `None` if no live task or thread has the slot.
    pub fn running(&self, slot: Slot) -> Option<(&str, Option<&str>)> {
        let label = self.thread_holder(slot)?;
        let binding = &self.bindings[label];
        match binding.kind {
            Kind::Task => Some((label, None)),
            Kind::Thread => Some((binding.scope.as_deref().unwrap(), Some(label))),
            _ => unreachable!("only a task or thread has a thread index"),
        }
    }

    /// Consumes `label`, which must be live at `kind`, and returns its binding. A resource's
    /// rules consume it instead, by Move.
    pub fn close(&mut self, label: &str, kind: &Kind) -> Result<Binding, Error> {
        self.get(label, kind)?;
        Ok(self.bindings.remove(label).unwrap())
    }

    /// Ends `task`'s lends: removes the resources lent to it, `Γ ∖ lent(Γ)`. Its subtasks and
    /// threads stay: the task may run on after it returns.
    pub fn end_lends(&mut self, task: &str) {
        self.bindings
            .retain(|_, binding| !(binding.lent() && binding.scope.as_deref() == Some(task)));
    }

    // Resources.

    /// Bind (`scope` is `None`) or Lend to the task `scope`: `Γ, L : τ = id` or
    /// `Γ, L : &τ = id`.
    pub fn bind(
        &mut self,
        label: &str,
        ty: &ResourceType,
        id: u32,
        scope: Option<&str>,
    ) -> Result<(), Error> {
        let mut binding = Binding::new(Kind::Resource(ty.clone()), scope);
        binding.location = Some(Location::ProxyHandle(id));
        self.insert(label, binding)
    }

    /// The proxy handle of a resource binding, its location.
    fn made(label: &str, binding: &Binding) -> Result<u32, Error> {
        match binding.location {
            Some(Location::ProxyHandle(id)) => Ok(id),
            _ => Err(Error::Unmade {
                label: label.to_string(),
            }),
        }
    }

    /// Move: removes `L : τ = id`, which must not be lent, and returns `id`. Private, so that
    /// every Move goes through `relate` or `elab`, which pick the rule.
    fn consume(&mut self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
        let binding = self.get(label, &Kind::Resource(ty.clone()))?;
        if binding.lent() {
            return Err(Error::Lent {
                label: label.to_string(),
            });
        }
        let id = Self::made(label, binding)?;
        self.bindings.remove(label);
        Ok(id)
    }

    /// Borrow: requires `L : τ = id` or `L : &τ = id`, and returns `id`. Γ is unchanged.
    /// Private, as `consume`.
    fn lookup(&self, label: &str, ty: &ResourceType) -> Result<u32, Error> {
        Self::made(label, self.get(label, &Kind::Resource(ty.clone()))?)
    }

    /// The host's drop of the own handle value `handle`, e.g. `session-2`: a Move whose type is
    /// known only from Γ, and must be the guest's. Removes `L : τ = id` and returns `τ` and
    /// `id`. (The guest's drops have a type, so they are relate's Move.)
    pub fn take(&mut self, handle: &str) -> Result<(ResourceType, u32), Error> {
        let label = checked_label(handle, false, Sender::Host)?;
        let binding = self.bindings.get(label).ok_or_else(|| Error::NotBound {
            label: label.to_string(),
        })?;
        let cant_drop = || Error::CantDrop {
            label: label.to_string(),
            kind: binding.kind.clone(),
            sender: Sender::Host,
        };
        let Kind::Resource(ty) = &binding.kind else {
            return Err(cant_drop());
        };
        if Rule::of(ty, false, Sender::Host)? != Rule::Move {
            return Err(cant_drop());
        }
        let ty = ty.clone();
        let id = self.consume(label, &ty)?;
        Ok((ty, id))
    }

    /// Γ⁻¹: the live label of `kind` at `location`, a resource lent or not. A host that sends
    /// the same resource twice binds two labels to one location; the first label, in order, is
    /// returned. The two handles are indistinguishable to the host, so either is right. A proxy
    /// handle names a resource of each type, so the kind tells them apart. A stream or future
    /// is found by the guest's handle of either end in the guest, `GuestHandle`.
    pub fn label_of(&self, kind: &Kind, location: Location) -> Option<&str> {
        self.find(|b| {
            b.kind == *kind
                && match (b.location, location) {
                    (Some(Location::Pair(pair)), Location::GuestHandle(slot)) => {
                        pair.at(slot).is_some()
                    }
                    (bound, _) => bound == Some(location),
                }
        })
    }

    // Stream and future ends.

    /// The ends of the stream or future `label`, which must be live at `kind`.
    fn ends_mut(&mut self, label: &str, kind: &Kind) -> Result<&mut EndPair, Error> {
        assert!(kind.has_ends(), "a {kind} has no ends");
        self.get(label, kind)?;
        match &mut self.bindings.get_mut(label).unwrap().location {
            Some(Location::Pair(pair)) => Ok(pair),
            _ => unreachable!("a stream or future is bound with its ends"),
        }
    }

    /// Puts `end` of the stream or future `label`, at `kind`, in the guest, at its handle
    /// `slot`: where the guest receives the end, or makes it (`stream.new`, with both ends). The
    /// end must be out of the guest, and the slot no other live binding's. On an error, Γ is
    /// unchanged.
    pub fn attach_end(
        &mut self,
        label: &str,
        kind: &Kind,
        end: EndKind,
        slot: Slot,
    ) -> Result<(), Error> {
        let place = self.ends_mut(label, kind)?.get(end);
        if place != Some(Place::Out) {
            return Err(Error::EndAt {
                label: label.to_string(),
                end,
                place,
            });
        }
        self.free(label, Location::GuestHandle(slot))?;
        self.ends_mut(label, kind)?
            .set(end, Some(Place::Guest(slot)));
        Ok(())
    }

    /// The stream or future end in the guest at its handle `slot`, of any payload type: what a
    /// wait's stream or future event names. Its label, and which end it is.
    pub fn end_at(&self, slot: Slot) -> Option<(&str, EndKind)> {
        self.bindings
            .iter()
            .find_map(|(label, b)| match b.location {
                Some(Location::Pair(pair)) => Some((label.as_str(), pair.at(slot)?)),
                _ => None,
            })
    }

    /// Takes the end at the guest's handle `slot` out of the guest: one the guest sends, or
    /// drops (then [`Gamma::drop_end`]). The slot is free once it returns, for the guest to
    /// reuse. Returns the end's label and which end it is.
    pub fn detach_end(&mut self, slot: Slot) -> Result<(String, EndKind), Error> {
        let (label, end) = self.end_at(slot).ok_or(Error::NoEnd { slot })?;
        let label = label.to_string();
        let kind = self.bindings[&label].kind.clone();
        self.ends_mut(&label, &kind)?.set(end, Some(Place::Out));
        Ok((label, end))
    }

    /// Drops `end` of the stream or future `label`, which must be out of the guest: the guest's
    /// drop, once [`Gamma::detach_end`] took it out, or the drop of the proxy's end. Dropping
    /// the last end consumes the label; returns whether it did.
    pub fn drop_end(&mut self, label: &str, end: EndKind) -> Result<bool, Error> {
        let kind = match self.bindings.get(label) {
            None => {
                return Err(Error::NotBound {
                    label: label.to_string(),
                });
            }
            Some(b) if !b.kind.has_ends() => {
                return Err(Error::NoEnds {
                    label: label.to_string(),
                    kind: b.kind.clone(),
                });
            }
            Some(b) => b.kind.clone(),
        };
        let ends = self.ends_mut(label, &kind)?;
        let place = ends.get(end);
        if place != Some(Place::Out) {
            return Err(Error::EndAt {
                label: label.to_string(),
                end,
                place,
            });
        }
        ends.set(end, None);
        let last = ends.readable.is_none() && ends.writable.is_none();
        if last {
            self.bindings.remove(label);
        }
        Ok(last)
    }

    /// Check (`expected`, the trace's handle value) or Synth (`None`) of an occurrence that
    /// `sender` sends in the task `scope`: the resource `id` of `ty`, own or `borrow`. Applies
    /// its rule, and returns the occurrence's handle value, e.g. `borrow-c`. A Lend lasts until
    /// `scope` returns.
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
        scope: Option<&str>,
    ) -> Result<String, Error> {
        let rule = Rule::of(ty, borrow, sender)?;
        let scope = self.lend_scope(rule, ty, scope)?;
        let label = match expected {
            Some(expected) => checked_label(expected, borrow, sender)?.to_string(),
            None => match rule {
                Rule::Bind | Rule::Lend => self.fresh(&Kind::Resource(ty.clone())),
                Rule::Move | Rule::Borrow => self
                    .label_of(&Kind::Resource(ty.clone()), Location::ProxyHandle(id))
                    .ok_or_else(|| Error::Unlabeled {
                        ty: ty.clone(),
                        sender,
                    })?
                    .to_string(),
            },
        };
        match rule {
            Rule::Bind | Rule::Lend => self.bind(&label, ty, id, scope)?,
            Rule::Move | Rule::Borrow => {
                let binding = self.get(&label, &Kind::Resource(ty.clone()))?;
                if rule == Rule::Move && binding.lent() {
                    return Err(Error::Lent { label });
                }
                if Self::made(&label, binding)? != id {
                    return Err(Error::Mismatch {
                        sent: self
                            .label_of(&Kind::Resource(ty.clone()), Location::ProxyHandle(id))
                            .map(str::to_string),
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

    /// Elab of an occurrence the host sends in the task `scope`, under the handle value
    /// `handle`, e.g. `c` or `borrow-c`, from the trace or chosen by the tool. Move and Borrow
    /// return the proxy handle bound to the label, and Move unbinds it. Bind and Lend bind the
    /// label, which must be free, with no location yet: the caller makes the resource and
    /// gives its location to [`Gamma::attach`]. On an error, Γ is unchanged.
    pub fn elab(
        &mut self,
        handle: &str,
        ty: &ResourceType,
        borrow: bool,
        scope: Option<&str>,
    ) -> Result<Elaborated, Error> {
        let rule = Rule::of(ty, borrow, Sender::Host)?;
        let scope = self.lend_scope(rule, ty, scope)?;
        let label = checked_label(handle, borrow, Sender::Host)?;
        match rule {
            Rule::Bind | Rule::Lend => {
                let binding = Binding::new(Kind::Resource(ty.clone()), scope);
                self.insert(label, binding)?;
                Ok(Elaborated::New(label.to_string()))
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
    pub fn choices(
        &mut self,
        ty: &ResourceType,
        borrow: bool,
        used: &[impl AsRef<str>],
    ) -> Vec<String> {
        let rule =
            Rule::of(ty, borrow, Sender::Host).expect("the host has a rule for each occurrence");
        match rule {
            Rule::Bind | Rule::Lend => {
                vec![handle(&self.fresh(&Kind::Resource(ty.clone())), borrow)]
            }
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

    /// The labels bound, made and not lent, at τ, in order.
    fn live(&self, ty: &ResourceType) -> Vec<&str> {
        self.bindings
            .iter()
            .filter(|(_, b)| {
                matches!(&b.kind, Kind::Resource(t) if t == ty) && !b.lent() && b.location.is_some()
            })
            .map(|(label, _)| label.as_str())
            .collect()
    }
}

/// The number of a label of the fresh form for `prefix`, e.g. 3 for `counter-3`.
fn fresh_number(label: &str, prefix: &str) -> Option<u32> {
    let n = label.strip_prefix(prefix)?.strip_prefix('-')?;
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

    /// The task the tests' lends are scoped to.
    const T: &str = "task-1";

    fn counter() -> ResourceType {
        ResourceType::new(Owner::Host, "test:host/types@0.1.0.counter")
    }
    fn session() -> ResourceType {
        ResourceType::new(Owner::Guest, "test:guest/api@0.1.0.session")
    }

    #[test]
    fn bind_then_move() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 7, None).unwrap();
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
        g.bind("c", &counter(), 1, None).unwrap();
        g.consume("c", &counter()).unwrap();
        // The same label now names another resource, even of another type.
        g.bind("c", &session(), 2, None).unwrap();
        assert_eq!(g.lookup("c", &session()), Ok(2));
    }

    #[test]
    fn no_shadowing() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, None).unwrap();
        assert_eq!(
            g.bind("c", &session(), 1, None),
            Err(Error::AlreadyBound { label: "c".into() })
        );
    }

    #[test]
    fn wrong_type() {
        let mut g = Gamma::new();
        g.bind("s", &session(), 1, None).unwrap();
        let err = g.consume("s", &counter()).unwrap_err();
        assert_eq!(err.to_string(), "#s is bound at session, used at counter");
        // A failed operation leaves Γ unchanged.
        assert_eq!(g.lookup("s", &session()), Ok(1));
    }

    #[test]
    fn wrong_type_with_the_same_short_name() {
        let mut g = Gamma::new();
        let tally = ResourceType::new(Owner::Guest, "test:guest/tally@0.1.0.counter");
        g.bind("c", &counter(), 1, None).unwrap();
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
        g.bind("r", &imported, 3, None).unwrap();
        assert!(matches!(
            g.lookup("r", &exported),
            Err(Error::WrongType { .. })
        ));
        // Equal locations in the two spaces don't meet.
        g.bind("s", &exported, 3, None).unwrap();
        assert_eq!(
            g.label_of(&imported.into(), Location::ProxyHandle(3)),
            Some("r")
        );
        assert_eq!(
            g.label_of(&exported.into(), Location::ProxyHandle(3)),
            Some("s")
        );
    }

    #[test]
    fn a_lend_ends_with_its_task() {
        let mut g = Gamma::new();
        g.bind("a", &counter(), 2, None).unwrap();
        g.bind("c", &counter(), 1, Some(T)).unwrap();
        g.bind("d", &counter(), 3, Some("task-2")).unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        assert_eq!(
            g.consume("c", &counter()),
            Err(Error::Lent { label: "c".into() })
        );
        assert!(matches!(g.take("c"), Err(Error::CantDrop { .. })));
        assert_eq!(g.live(&counter()), vec!["a"]);
        // The task's return removes only its lends: not another task's, nor the bindings.
        g.end_lends(T);
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::NotBound { label: "c".into() })
        );
        assert_eq!(g.lookup("a", &counter()), Ok(2));
        assert_eq!(g.lookup("d", &counter()), Ok(3));
    }

    #[test]
    fn take_returns_the_type() {
        let mut g = Gamma::new();
        g.bind("s", &session(), 4, None).unwrap();
        assert_eq!(g.take("s"), Ok((session(), 4)));
        assert_eq!(g.take("s"), Err(Error::NotBound { label: "s".into() }));
    }

    #[test]
    fn fresh_labels_count_per_prefix() {
        let mut g = Gamma::new();
        let a = g.fresh(&counter().into());
        g.bind(&a, &counter(), 1, None).unwrap();
        let b = g.fresh(&session().into());
        assert_eq!(a, "counter-1");
        assert_eq!(b, "session-1");
        // Skipped when nobody binds it, and never reused.
        let c = g.fresh(&counter().into());
        assert_eq!(c, "counter-2");
        g.consume("counter-1", &counter()).unwrap();
        assert_eq!(g.fresh(&counter().into()), "counter-3");
    }

    #[test]
    fn same_short_names_share_a_counter() {
        let v1 = ResourceType::new(Owner::Host, "wasi:io/streams@0.2.0.output-stream");
        let v2 = ResourceType::new(Owner::Host, "wasi:io/streams@0.2.6.output-stream");
        let mut g = Gamma::new();
        let a = g.fresh(&v1.clone().into());
        g.bind(&a, &v1, 1, None).unwrap();
        let b = g.fresh(&v2.into());
        assert_ne!(a, b);
    }

    #[test]
    fn live_and_label_of() {
        let mut g = Gamma::new();
        g.bind("b", &session(), 2, None).unwrap();
        g.bind("a", &session(), 1, None).unwrap();
        g.bind("c", &counter(), 1, None).unwrap();
        assert_eq!(g.live(&session()), vec!["a", "b"]);
        assert_eq!(
            g.label_of(&session().into(), Location::ProxyHandle(2)),
            Some("b")
        );
        assert_eq!(
            g.label_of(&counter().into(), Location::ProxyHandle(2)),
            None
        );
    }

    #[test]
    fn fresh_skips_bound_labels() {
        let mut g = Gamma::new();
        // As a trace would bind it.
        g.bind("counter-1", &counter(), 1, None).unwrap();
        assert_eq!(g.fresh(&counter().into()), "counter-2");
    }

    #[test]
    fn binding_a_fresh_form_label_advances_its_counter() {
        let mut g = Gamma::new();
        // A recording's labels, bound as a replay binds them, even once they are gone.
        g.bind("counter-3", &counter(), 1, None).unwrap();
        g.consume("counter-3", &counter()).unwrap();
        assert_eq!(g.fresh(&counter().into()), "counter-4");
        // Not other labels, nor numbers of another form or prefix, nor smaller ones.
        for label in [
            "c",
            "counter",
            "counter-x",
            "counter-07",
            "session-9",
            "counter-2",
        ] {
            g.bind(label, &counter(), 2, None).unwrap();
        }
        assert_eq!(g.fresh(&counter().into()), "counter-5");
        assert_eq!(g.fresh(&session().into()), "session-1");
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
        let c = g
            .relate(&counter(), 7, false, Sender::Host, None, Some(T))
            .unwrap();
        assert_eq!(c, "counter-1");
        assert_eq!(
            g.relate(&counter(), 7, true, Sender::Guest, None, Some(T)),
            Ok("borrow-counter-1".to_string())
        );
        assert_eq!(
            g.relate(&counter(), 7, false, Sender::Guest, None, Some(T)),
            Ok("counter-1".to_string())
        );
        assert_eq!(g.bindings().count(), 0);
        // A resource that has no label.
        let err = g
            .relate(&counter(), 7, false, Sender::Guest, None, Some(T))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest sent a test:host/types@0.1.0.counter that has no label"
        );
    }

    #[test]
    fn synth_lend_ends_with_its_task() {
        let mut g = Gamma::new();
        g.open(Kind::Task, Some(T), None).unwrap();
        let c = g
            .relate(&counter(), 1, true, Sender::Host, None, Some(T))
            .unwrap();
        assert_eq!(c, "borrow-counter-1");
        assert_eq!(g.binding("counter-1").unwrap().scope.as_deref(), Some(T));
        assert_eq!(
            g.relate(&counter(), 1, false, Sender::Guest, None, Some(T)),
            Err(Error::Lent {
                label: "counter-1".into()
            })
        );
        g.end_lends(T);
        assert_eq!(g.bindings().map(|(l, _)| l).collect::<Vec<_>>(), [T]);
    }

    #[test]
    fn guest_lending_takes_no_label() {
        let mut g = Gamma::new();
        let err = g
            .relate(&session(), 1, true, Sender::Guest, None, Some(T))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest lends its own session, which WIT can't express"
        );
        assert_eq!(g.fresh(&session().into()), "session-1");
    }

    #[test]
    fn check() {
        let mut g = Gamma::new();
        // The guest returns a session; the trace names it `s`.
        assert_eq!(
            g.relate(&session(), 3, false, Sender::Guest, Some("s"), Some(T)),
            Ok("s".to_string())
        );
        assert_eq!(g.lookup("s", &session()), Ok(3));
        // A borrow the guest sends must find the resource the trace names.
        g.bind("c", &counter(), 1, None).unwrap();
        g.bind("d", &counter(), 2, None).unwrap();
        assert_eq!(
            g.relate(
                &counter(),
                1,
                true,
                Sender::Guest,
                Some("borrow-c"),
                Some(T)
            ),
            Ok("borrow-c".to_string())
        );
        let err = g
            .relate(&counter(), 2, false, Sender::Guest, Some("c"), Some(T))
            .unwrap_err();
        assert_eq!(err.to_string(), "the trace has #c, the guest sent #d");
        // A failed Move leaves Γ unchanged.
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        let err = g
            .relate(
                &counter(),
                9,
                true,
                Sender::Guest,
                Some("borrow-c"),
                Some(T),
            )
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the trace has #c, the guest sent a resource without a label"
        );
    }

    #[test]
    fn check_handle_kind() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, None).unwrap();
        let err = g
            .relate(
                &counter(),
                1,
                false,
                Sender::Guest,
                Some("borrow-c"),
                Some(T),
            )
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
            g.relate(&counter(), 5, false, Sender::Host, Some("out"), Some(T)),
            Ok("out".to_string())
        );
        assert_eq!(g.lookup("out", &counter()), Ok(5));
    }

    #[test]
    fn elab() {
        let mut g = Gamma::new();
        g.open(Kind::Task, Some(T), None).unwrap();
        // Bind: a host resource under a free label, bound before the caller makes it.
        assert_eq!(
            g.elab("c", &counter(), false, Some(T)),
            Ok(Elaborated::New("c".into()))
        );
        assert_eq!(
            g.elab("c", &counter(), false, Some(T)),
            Err(Error::AlreadyBound { label: "c".into() })
        );
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::Unmade { label: "c".into() })
        );
        g.attach("c", &counter().into(), Location::ProxyHandle(1))
            .unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        assert!(matches!(
            g.attach("c", &counter().into(), Location::ProxyHandle(2)),
            Err(Error::Attached { .. })
        ));
        // Lend, for the task.
        assert_eq!(
            g.elab("borrow-d", &counter(), true, Some(T)),
            Ok(Elaborated::New("d".into()))
        );
        assert!(g.binding("d").unwrap().lent());
        // Borrow and Move: a guest resource the host holds.
        g.bind("s", &session(), 4, None).unwrap();
        assert_eq!(
            g.elab("borrow-s", &session(), true, Some(T)),
            Ok(Elaborated::Existing(4))
        );
        assert_eq!(
            g.elab("s", &session(), false, Some(T)),
            Ok(Elaborated::Existing(4))
        );
        assert_eq!(
            g.elab("s", &session(), false, Some(T)),
            Err(Error::NotBound { label: "s".into() })
        );
        assert!(matches!(
            g.elab("c", &session(), false, Some(T)),
            Err(Error::WrongType { .. })
        ));
        assert!(matches!(
            g.elab("s", &session(), true, Some(T)),
            Err(Error::HandleKind { .. })
        ));
    }

    #[test]
    fn take_is_the_hosts_drop() {
        let mut g = Gamma::new();
        g.bind("c", &counter(), 1, None).unwrap();
        g.bind("s", &session(), 2, None).unwrap();
        assert_eq!(
            g.take("c").unwrap_err().to_string(),
            "#c is a test:host/types@0.1.0.counter, which the host can't drop"
        );
        assert_eq!(
            g.take("borrow-s").unwrap_err().to_string(),
            "the trace has a borrow #s, where the host has an own handle"
        );
        // Not a resource.
        g.open(Kind::Task, Some("t"), None).unwrap();
        assert_eq!(
            g.take("t").unwrap_err().to_string(),
            "#t is a task, which the host can't drop"
        );
        // Failed drops leave Γ unchanged.
        assert_eq!(g.bindings().count(), 3);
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
        // Move and Borrow: the live labels at τ the value doesn't use already, and that are
        // made.
        g.bind("a", &session(), 1, None).unwrap();
        g.bind("b", &session(), 2, None).unwrap();
        g.bind("c", &counter(), 3, None).unwrap();
        g.elab("e", &counter(), false, Some(T)).unwrap();
        assert_eq!(g.choices(&session(), false, none), vec!["a", "b"]);
        assert_eq!(g.choices(&session(), true, &["a"]), vec!["borrow-b"]);
        assert_eq!(
            g.choices(&session(), false, &["borrow-a", "b"]),
            Vec::<String>::new()
        );
        // A label Elab bound, whose resource isn't made yet, isn't one.
        assert_eq!(g.live(&counter()), vec!["c"]);
    }

    #[test]
    fn bindings() {
        let mut g = Gamma::new();
        g.bind("b", &session(), 2, None).unwrap();
        g.bind("a", &counter(), 1, Some(T)).unwrap();
        let all: Vec<_> = g
            .bindings()
            .map(|(l, b)| (l, b.location, b.scope.as_deref()))
            .collect();
        assert_eq!(
            all,
            vec![
                ("a", Some(Location::ProxyHandle(1)), Some(T)),
                ("b", Some(Location::ProxyHandle(2)), None)
            ]
        );
    }

    // Objects.

    #[test]
    fn a_task_s_calls_and_threads_run_in_it() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        assert_eq!(task, "task-1");
        g.attach(&task, &Kind::Task, Location::Thread(Slot::new(0, 1)))
            .unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let thread = g.open(Kind::Thread, None, Some(&task)).unwrap();
        assert_eq!((sub.as_str(), thread.as_str()), ("subtask-1", "thread-1"));
        g.attach(&thread, &Kind::Thread, Location::Thread(Slot::new(0, 2)))
            .unwrap();
        // A subtask's handle and a thread index of the same number don't meet.
        g.attach(&sub, &Kind::Subtask, Location::GuestHandle(Slot::new(0, 2)))
            .unwrap();
        assert_eq!(g.running(Slot::new(0, 1)), Some(("task-1", None)));
        assert_eq!(
            g.running(Slot::new(0, 2)),
            Some(("task-1", Some("thread-1")))
        );
        assert_eq!(g.running(Slot::new(1, 1)), None);
        assert_eq!(
            g.label_of(&Kind::Subtask, Location::GuestHandle(Slot::new(0, 2))),
            Some("subtask-1")
        );
        // The slots are free once their objects are gone.
        let closed = g.close(&thread, &Kind::Thread).unwrap();
        assert_eq!(closed.scope.as_deref(), Some("task-1"));
        assert_eq!(g.running(Slot::new(0, 2)), None);
        let t2 = g.open(Kind::Thread, None, Some(&task)).unwrap();
        g.attach(&t2, &Kind::Thread, Location::Thread(Slot::new(0, 2)))
            .unwrap();
        assert_eq!(t2, "thread-2");
    }

    #[test]
    fn a_subtask_that_returns_at_once_has_no_guest_slot() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let closed = g.close(&sub, &Kind::Subtask).unwrap();
        assert_eq!(closed.location, None);
    }

    #[test]
    fn trace_labels_are_names() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, Some("a"), None).unwrap();
        g.open(Kind::Subtask, Some("b"), Some(&task)).unwrap();
        assert_eq!(
            g.open(Kind::Subtask, Some("b"), Some(&task)),
            Err(Error::AlreadyBound { label: "b".into() })
        );
        // A label of the fresh form advances its kind's counter only.
        g.open(Kind::Subtask, Some("subtask-4"), Some(&task))
            .unwrap();
        assert_eq!(
            g.open(Kind::Subtask, None, Some(&task)).unwrap(),
            "subtask-5"
        );
        assert_eq!(g.open(Kind::Task, None, None).unwrap(), "task-1");
    }

    #[test]
    fn objects_and_resources_share_the_namespace() {
        let mut g = Gamma::new();
        let task = ResourceType::new(Owner::Host, "foo:bar/x.task");
        g.bind("task-1", &task, 1, None).unwrap();
        // The same prefix shares a counter, so fresh labels never meet.
        assert_eq!(g.open(Kind::Task, None, None).unwrap(), "task-2");
        assert_eq!(
            g.bind("task-2", &task, 2, None),
            Err(Error::AlreadyBound {
                label: "task-2".into()
            })
        );
        let relate = g.relate(&task, 3, false, Sender::Host, None, Some("task-2"));
        assert_eq!(relate.unwrap(), "task-3");
        let err = g.elab("task-2", &task, false, Some("task-2")).unwrap_err();
        assert_eq!(
            err,
            Error::AlreadyBound {
                label: "task-2".into()
            }
        );
        // A resource label is not an object, nor the reverse.
        assert_eq!(
            g.close("task-1", &Kind::Task).unwrap_err().to_string(),
            "#task-1 is a foo:bar/x.task, used as a task"
        );
    }

    #[test]
    fn a_lend_is_to_a_task() {
        let mut g = Gamma::new();
        let err = g
            .relate(&counter(), 1, true, Sender::Host, None, None)
            .unwrap_err();
        assert_eq!(err, Error::Unscoped { ty: counter() });
        assert!(g.elab("borrow-c", &counter(), true, None).is_err());
        // The task must be live.
        let err = g
            .relate(&counter(), 1, true, Sender::Host, None, Some("task-1"))
            .unwrap_err();
        assert_eq!(err.to_string(), "#task-1 is not bound");
        let t1 = g.open(Kind::Task, None, None).unwrap();
        let t2 = g.open(Kind::Task, None, None).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&t1)).unwrap();
        let err = g
            .elab("borrow-c", &counter(), true, Some(&sub))
            .unwrap_err();
        assert_eq!(err.to_string(), "#subtask-1 is a subtask, used as a task");
        // Its end ends only that task's lends.
        let a = g
            .relate(&counter(), 1, true, Sender::Host, None, Some(&t1))
            .unwrap();
        let b = g
            .relate(&counter(), 2, true, Sender::Host, None, Some(&t2))
            .unwrap();
        g.end_lends(&t1);
        let label = |id| g.label_of(&counter().into(), Location::ProxyHandle(id));
        assert_eq!((label(1), label(2)), (None, b.strip_prefix("borrow-")));
        assert!(a.starts_with("borrow-"));
    }

    #[test]
    fn misuses_are_errors() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let err = g.open(Kind::Subtask, None, Some("task-9")).unwrap_err();
        assert_eq!(err.to_string(), "#task-9 is not bound");
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g.open(Kind::Thread, None, Some(&sub)).unwrap_err();
        assert_eq!(err.to_string(), "#subtask-1 is a subtask, used as a task");
        g.attach(&sub, &Kind::Subtask, Location::GuestHandle(Slot::new(1, 3)))
            .unwrap();
        let err = g
            .attach(&sub, &Kind::Subtask, Location::GuestHandle(Slot::new(1, 4)))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 already has its location, and is given the guest's handle 4 in instance 1"
        );
        let other = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g
            .attach(
                &other,
                &Kind::Subtask,
                Location::GuestHandle(Slot::new(1, 3)),
            )
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-2 is given the guest's handle 3 in instance 1, which is #subtask-1's"
        );
        // A failed operation leaves Γ unchanged.
        assert_eq!(
            g.binding(&sub).unwrap().location,
            Some(Location::GuestHandle(Slot::new(1, 3)))
        );
        assert_eq!(g.binding(&other).unwrap().location, None);
        assert!(matches!(
            g.close(&task, &Kind::Subtask),
            Err(Error::WrongType { .. })
        ));
        g.close(&task, &Kind::Task).unwrap();
        assert_eq!(g.bindings().count(), 2);
    }

    // Streams and futures.

    fn bytes() -> Kind {
        Kind::Stream
    }
    fn at(index: u32) -> Slot {
        Slot::new(0, index)
    }
    fn ends(g: &Gamma, label: &str) -> EndPair {
        match g.binding(label).unwrap().location {
            Some(Location::Pair(pair)) => pair,
            location => panic!("#{label} is at {location:?}"),
        }
    }

    #[test]
    fn a_stream_the_proxy_gives_the_guest() {
        let mut g = Gamma::new();
        let s = g.open(bytes(), None, None).unwrap();
        assert_eq!(s, "stream-1");
        assert_eq!(ends(&g, &s), EndPair::out());
        // The relay keeps the writable end, and the guest gets the readable one.
        g.attach_end(&s, &bytes(), EndKind::Readable, at(5))
            .unwrap();
        assert_eq!(
            g.label_of(&bytes(), Location::GuestHandle(at(5))),
            Some("stream-1")
        );
        assert_eq!(g.end_at(at(5)), Some(("stream-1", EndKind::Readable)));
        assert_eq!(g.end_at(at(6)), None);
        // Dropping one end leaves the label; dropping the last consumes it.
        assert_eq!(g.detach_end(at(5)), Ok((s.clone(), EndKind::Readable)));
        assert_eq!(g.end_at(at(5)), None);
        assert_eq!(g.drop_end(&s, EndKind::Readable), Ok(false));
        assert_eq!(ends(&g, &s).readable, None);
        assert_eq!(g.drop_end(&s, EndKind::Writable), Ok(true));
        assert_eq!(g.binding(&s), None);
        assert_eq!(g.open(bytes(), None, None).unwrap(), "stream-2");
    }

    #[test]
    fn a_stream_the_guest_makes() {
        let mut g = Gamma::new();
        let s = g.open(bytes(), None, None).unwrap();
        g.attach_end(&s, &bytes(), EndKind::Readable, at(1))
            .unwrap();
        g.attach_end(&s, &bytes(), EndKind::Writable, at(2))
            .unwrap();
        // Either end finds it.
        assert_eq!(
            g.label_of(&bytes(), Location::GuestHandle(at(2))),
            Some("stream-1")
        );
        assert_eq!(g.end_at(at(1)), Some(("stream-1", EndKind::Readable)));
        // The guest sends the readable end out, then drops the writable one.
        assert_eq!(g.detach_end(at(1)), Ok((s.clone(), EndKind::Readable)));
        assert_eq!(g.label_of(&bytes(), Location::GuestHandle(at(1))), None);
        assert_eq!(g.detach_end(at(2)), Ok((s.clone(), EndKind::Writable)));
        assert_eq!(g.drop_end(&s, EndKind::Writable), Ok(false));
        // The relay drops the readable end once it has passed everything on.
        assert_eq!(g.drop_end(&s, EndKind::Readable), Ok(true));
        assert_eq!(g.bindings().count(), 0);
    }

    #[test]
    fn an_end_moves_between_instances() {
        let mut g = Gamma::new();
        let f = Kind::Future;
        let label = g.open(f.clone(), None, None).unwrap();
        assert_eq!(label, "future-1");
        g.attach_end(&label, &f, EndKind::Readable, Slot::new(1, 3))
            .unwrap();
        // The caller's lowering takes it out of instance 1, and the callee's lift puts it in 2.
        g.detach_end(Slot::new(1, 3)).unwrap();
        g.attach_end(&label, &f, EndKind::Readable, Slot::new(2, 3))
            .unwrap();
        assert_eq!(g.end_at(Slot::new(1, 3)), None);
        assert_eq!(
            g.end_at(Slot::new(2, 3)),
            Some(("future-1", EndKind::Readable))
        );
    }

    #[test]
    fn a_dropped_end_s_handle_is_reused() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let s = g.open(bytes(), None, None).unwrap();
        g.attach_end(&s, &bytes(), EndKind::Readable, at(4))
            .unwrap();
        // A handle is a subtask's or an end's, not both.
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g
            .attach(&sub, &Kind::Subtask, Location::GuestHandle(at(4)))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 is given the guest's handle 4 in instance 0, which is #stream-1's"
        );
        let t = g.open(bytes(), None, None).unwrap();
        let err = g
            .attach_end(&t, &bytes(), EndKind::Readable, at(4))
            .unwrap_err();
        assert!(matches!(err, Error::Taken { .. }));
        // The guest drops the end, and its handle goes to the next one in the same turn.
        let (label, end) = g.detach_end(at(4)).unwrap();
        assert_eq!(g.drop_end(&label, end), Ok(false));
        g.attach_end(&t, &bytes(), EndKind::Readable, at(4))
            .unwrap();
        assert_eq!(g.end_at(at(4)), Some(("stream-2", EndKind::Readable)));
        // A thread index of the same number is in another table.
        g.attach(&task, &Kind::Task, Location::Thread(at(4)))
            .unwrap();
    }

    #[test]
    fn a_stream_outlives_its_call() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let s = g.open(bytes(), None, None).unwrap();
        assert_eq!(g.binding(&s).unwrap().scope, None);
        g.end_lends(&task);
        g.close(&task, &Kind::Task).unwrap();
        assert!(g.binding(&s).is_some());
    }

    #[test]
    fn end_misuses_are_errors() {
        let mut g = Gamma::new();
        let s = g.open(bytes(), None, None).unwrap();
        g.attach_end(&s, &bytes(), EndKind::Readable, at(1))
            .unwrap();
        // An end in the guest is neither put there again, nor dropped from outside it.
        let err = g
            .attach_end(&s, &bytes(), EndKind::Readable, at(2))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#stream-1's readable end is in the guest, at its handle 1 in instance 0"
        );
        let err = g.drop_end(&s, EndKind::Readable).unwrap_err();
        assert!(matches!(err, Error::EndAt { .. }));
        g.drop_end(&s, EndKind::Writable).unwrap();
        let err = g.drop_end(&s, EndKind::Writable).unwrap_err();
        assert_eq!(err.to_string(), "#stream-1's writable end is dropped");
        let err = g
            .attach_end(&s, &bytes(), EndKind::Writable, at(3))
            .unwrap_err();
        assert!(matches!(err, Error::EndAt { .. }));
        // Streams and futures don't meet.
        let err = g
            .attach_end(&s, &Kind::Future, EndKind::Readable, at(2))
            .unwrap_err();
        assert_eq!(err.to_string(), "#stream-1 is a stream, used as a future");
        assert_eq!(
            g.label_of(&Kind::Future, Location::GuestHandle(at(1))),
            None
        );
        // A handle that is no end, and a label that has none.
        let task = g.open(Kind::Task, None, None).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        g.attach(&sub, &Kind::Subtask, Location::GuestHandle(at(7)))
            .unwrap();
        let err = g.detach_end(at(7)).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest's handle 7 in instance 0 is no stream or future end"
        );
        assert_eq!(
            g.drop_end(&task, EndKind::Readable)
                .unwrap_err()
                .to_string(),
            "#task-1 is a task, which has no ends"
        );
        assert_eq!(
            g.drop_end("stream-9", EndKind::Readable),
            Err(Error::NotBound {
                label: "stream-9".into()
            })
        );
        // A failed operation leaves Γ unchanged.
        assert_eq!(
            ends(&g, &s),
            EndPair {
                readable: Some(Place::Guest(at(1))),
                writable: None
            }
        );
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
                    slot: $crate::Slot,
                ) -> Result<(), String> {
                    if !kind.has_ends() {
                        return Err(format!("a {} has no ends", kind.name()));
                    }
                    $crate::with(|g| g.attach_end(&label, &kind, end, slot))
                        .map_err(|e| e.to_string())
                }
                fn detach_end(slot: $crate::Slot) -> Result<(String, $crate::EndKind), String> {
                    $crate::with(|g| g.detach_end(slot)).map_err(|e| e.to_string())
                }
                fn drop_end(label: String, end: $crate::EndKind) -> Result<bool, String> {
                    $crate::with(|g| g.drop_end(&label, end)).map_err(|e| e.to_string())
                }
                fn end_at(slot: $crate::Slot) -> Option<(String, $crate::EndKind)> {
                    $crate::with(|g| g.end_at(slot).map(|(label, end)| (label.to_string(), end)))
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
