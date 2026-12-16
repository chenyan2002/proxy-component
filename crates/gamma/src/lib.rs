//! Γ, the context that binds trace labels (see `docs/replay-labels.md`).
//!
//! A label names one thing that crosses the boundary between the guest and the host, from when
//! it first crosses until it is consumed: a resource, or one of the guest's Component Model
//! objects, a task, subtask or thread. After that the label is free again.
//!
//! Every binding has the same shape, a [`Binding`]: its [`Kind`] τ, its identity [`Id`], and
//! the task it belongs to. The identity is the one number that names the thing in the run, in
//! the numbering of the side that sees it whole:
//!
//! | τ | Identity | Scope |
//! | --- | --- | --- |
//! | resource | [`Id::ProxyHandle`], the proxy's number for it | lent: the task it is lent to |
//! | subtask | [`Id::GuestHandle`], in the guest's handle table | its task |
//! | task, thread | [`Id::Thread`], a thread index in the guest | a thread: its task |
//!
//! A subtask is a handle like a stream or future end, in the same table; it only never occurs
//! in a value. The guest's objects have no proxy number: the proxies have objects of their own
//! for the same calls, in their own tables, and nothing relates the two numberings. A binding
//! can be made before its identity is known, which is then attached where it becomes visible:
//! a resource once made, an object when a hook first sees it.
//!
//! A guest slot is unique among live bindings, as the guest reuses one only after its object is
//! gone. A proxy number is not: a host that sends one resource twice binds two labels to it.
//!
//! On top of the bindings, resources follow rules. [`Rule::of`] picks the rule for an
//! occurrence, and [`Gamma::relate`] and [`Gamma::elab`] apply it in the three modes (Check,
//! Synth, Elab), so that every tool that plays the host applies the same rules. What stays with
//! each tool is the walk over a value, which visits its occurrences in WAVE print order. Objects
//! never occur in values; the proxy runtime binds them directly.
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

/// A resource type of the guest's world. Both fields matter: a guest that imports and exports
/// the same interface has two types with each name.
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

/// τ: what a label is bound to, a resource or one of the guest's Component Model objects.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Resource(ResourceType),
    /// The callee's side of one export call, created by `canon lift`.
    Task,
    /// The caller's side of one import call, created by `canon lower`.
    Subtask,
    /// A thread a task spawned with `thread.new-indirect`. The task's implicit thread is the
    /// task itself.
    Thread,
}

impl Kind {
    /// The prefix of its fresh labels, e.g. `counter` for `counter-3`, `task` for `task-1`.
    pub fn prefix(&self) -> &str {
        match self {
            Kind::Resource(ty) => ty.short_name(),
            _ => self.name(),
        }
    }
    /// Its full name, e.g. `test:host/types@0.1.0.counter`, or `task`.
    pub fn name(&self) -> &str {
        match self {
            Kind::Resource(ty) => &ty.name,
            Kind::Task => "task",
            Kind::Subtask => "subtask",
            Kind::Thread => "thread",
        }
    }
}

impl From<ResourceType> for Kind {
    fn from(ty: ResourceType) -> Self {
        Kind::Resource(ty)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.prefix())
    }
}

impl Kind {
    /// Whether `id` can name a binding of this kind.
    pub fn fits(&self, id: &Id) -> bool {
        matches!(
            (self, id),
            (Kind::Resource(_), Id::ProxyHandle(_))
                | (Kind::Subtask, Id::GuestHandle(_))
                | (Kind::Task | Kind::Thread, Id::Thread(_))
        )
    }
}

/// An index in one of a guest instance's tables. `instance` is the instance number the
/// rewriter gives the hook site.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Slot {
    pub instance: u32,
    pub index: u32,
}

impl Slot {
    pub fn new(instance: u32, index: u32) -> Self {
        Slot { instance, index }
    }
}

/// What names a bound thing in the run.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    /// A resource, by the proxy's handle for it: its number, the same for both sides.
    ProxyHandle(u32),
    /// A subtask, by its index in the guest's handle table, as a stream or future end will be.
    GuestHandle(Slot),
    /// A task (by its implicit thread) or a thread, by its thread index, as `thread.index`
    /// returns it.
    Thread(Slot),
}

impl Id {
    /// The guest slot, if the guest numbers it.
    pub fn slot(&self) -> Option<Slot> {
        match self {
            Id::ProxyHandle(_) => None,
            Id::GuestHandle(slot) | Id::Thread(slot) => Some(*slot),
        }
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Id::ProxyHandle(id) => write!(f, "the proxy's handle {id}"),
            Id::GuestHandle(Slot { instance, index }) => {
                write!(f, "the guest's handle {index} in instance {instance}")
            }
            Id::Thread(Slot { instance, index }) => {
                write!(f, "the guest's thread {index} in instance {instance}")
            }
        }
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
    /// Bind or Lend: `label` is now bound, with no identity yet. The caller makes the resource,
    /// and then gives its identity to [`Gamma::attach`].
    New { label: String, scoped: bool },
    /// Move or Borrow: the identity of the resource bound to the label, which Move unbound.
    Existing(u32),
}

/// `L : τ = ι`, or `L : τ` while ι is not known yet.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Binding {
    pub kind: Kind,
    /// Its identity, once known.
    pub id: Option<Id>,
    /// The task it belongs to: the one a resource is lent to, or the one a subtask or thread
    /// runs in.
    pub scope: Option<String>,
}

impl Binding {
    fn new(kind: Kind, scope: Option<&str>) -> Self {
        Binding {
            kind,
            id: None,
            scope: scope.map(str::to_string),
        }
    }
    /// A resource lent for its scope, `L : &τ`.
    pub fn lent(&self) -> bool {
        matches!(self.kind, Kind::Resource(_)) && self.scope.is_some()
    }
}

/// The scope of the lends made through the `proxy:util/gamma` interface, which names no task:
/// a run that makes one export call at a time lends for that call.
pub const CALL: &str = "";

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
    /// The label is bound, but its identity is not known yet.
    Unmade { label: String },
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
    /// The sender drops what it can't: a resource of its own, which the other side holds, or
    /// something that is not a resource.
    CantDrop {
        label: String,
        kind: Kind,
        sender: Sender,
    },
    /// The binding is given a second identity.
    Attached { label: String, id: Id },
    /// The binding is given a guest slot that another live binding has.
    Taken { label: String, id: Id, by: String },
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
            Error::Attached { label, id } => {
                write!(f, "#{label} already has its identity, and is given {id}")
            }
            Error::Taken { label, id, by } => {
                write!(f, "#{label} is given {id}, which is #{by}'s")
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

    /// Binds a new `label` of `kind`, with no identity yet: Synth (`label` is `None`) takes a
    /// fresh one, e.g. `subtask-3`; Check and Elab take the trace's, which must be free. A
    /// subtask or thread runs in `task`, which must be a live task; a task runs in none.
    /// Returns the label. Resources are bound by their rules instead.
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
        assert_eq!(
            kind == Kind::Task,
            task.is_none(),
            "only a task runs in no task"
        );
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

    /// Gives `label`, of `kind`, its identity `id`, once: a resource's proxy number once it is
    /// made, an object's slot once a hook sees it. A slot must be no other live binding's: the
    /// guest reuses a thread index or a handle only after its object is gone.
    pub fn attach(&mut self, label: &str, kind: &Kind, id: Id) -> Result<(), Error> {
        assert!(kind.fits(&id), "{id} is no identity of a {kind}");
        if self.get(label, kind)?.id.is_some() {
            return Err(Error::Attached {
                label: label.to_string(),
                id,
            });
        }
        if id.slot().is_some()
            && let Some(by) = self.by_id(id)
        {
            return Err(Error::Taken {
                label: label.to_string(),
                id,
                by: by.to_string(),
            });
        }
        self.bindings.get_mut(label).unwrap().id = Some(id);
        Ok(())
    }

    /// The live binding the guest numbers `id`. A proxy handle may name two (see `label_of`).
    pub fn by_id(&self, id: Id) -> Option<&str> {
        self.find(|b| b.id == Some(id))
    }

    /// The task, and the spawned thread if it is one, that the guest's thread `slot` runs: what
    /// a hook's `thread` names. `None` if no live task or thread has the slot.
    pub fn running(&self, slot: Slot) -> Option<(&str, Option<&str>)> {
        let label = self.by_id(Id::Thread(slot))?;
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
        binding.id = Some(Id::ProxyHandle(id));
        self.insert(label, binding)
    }

    /// The identity of a resource binding.
    fn made(label: &str, binding: &Binding) -> Result<u32, Error> {
        match binding.id {
            Some(Id::ProxyHandle(id)) => Ok(id),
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

    /// Γ⁻¹: the label bound to `(τ, id)`, lent or not. A host that sends the same resource
    /// twice binds two labels to one identity; the first label, in order, is returned. The two
    /// handles are indistinguishable to the host, so either is right.
    pub fn label_of(&self, ty: &ResourceType, id: u32) -> Option<&str> {
        self.find(|b| {
            b.id == Some(Id::ProxyHandle(id)) && matches!(&b.kind, Kind::Resource(t) if t == ty)
        })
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
        scope: &str,
    ) -> Result<String, Error> {
        let rule = Rule::of(ty, borrow, sender)?;
        let label = match expected {
            Some(expected) => checked_label(expected, borrow, sender)?.to_string(),
            None => match rule {
                Rule::Bind | Rule::Lend => self.fresh(&Kind::Resource(ty.clone())),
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
            Rule::Bind | Rule::Lend => {
                self.bind(&label, ty, id, (rule == Rule::Lend).then_some(scope))?
            }
            Rule::Move | Rule::Borrow => {
                let binding = self.get(&label, &Kind::Resource(ty.clone()))?;
                if rule == Rule::Move && binding.lent() {
                    return Err(Error::Lent { label });
                }
                if Self::made(&label, binding)? != id {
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

    /// Elab of an occurrence the host sends in the task `scope`, under the handle value
    /// `handle`, e.g. `c` or `borrow-c`, from the trace or chosen by the tool. Move and Borrow
    /// return the identity bound to the label, and Move unbinds it. Bind and Lend bind the
    /// label, which must be free, with no identity yet: the caller makes the resource and
    /// gives its identity to [`Gamma::attach`]. On an error, Γ is unchanged.
    pub fn elab(
        &mut self,
        handle: &str,
        ty: &ResourceType,
        borrow: bool,
        scope: &str,
    ) -> Result<Elaborated, Error> {
        let rule = Rule::of(ty, borrow, Sender::Host)?;
        let label = checked_label(handle, borrow, Sender::Host)?;
        match rule {
            Rule::Bind | Rule::Lend => {
                let lend = rule == Rule::Lend;
                let binding = Binding::new(Kind::Resource(ty.clone()), lend.then_some(scope));
                self.insert(label, binding)?;
                Ok(Elaborated::New {
                    label: label.to_string(),
                    scoped: lend,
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
                matches!(&b.kind, Kind::Resource(t) if t == ty) && !b.lent() && b.id.is_some()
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
        // Equal identities in the two spaces don't meet.
        g.bind("s", &exported, 3, None).unwrap();
        assert_eq!(g.label_of(&imported, 3), Some("r"));
        assert_eq!(g.label_of(&exported, 3), Some("s"));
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
        assert_eq!(g.label_of(&session(), 2), Some("b"));
        assert_eq!(g.label_of(&counter(), 2), None);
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
            .relate(&counter(), 7, false, Sender::Host, None, T)
            .unwrap();
        assert_eq!(c, "counter-1");
        assert_eq!(
            g.relate(&counter(), 7, true, Sender::Guest, None, T),
            Ok("borrow-counter-1".to_string())
        );
        assert_eq!(
            g.relate(&counter(), 7, false, Sender::Guest, None, T),
            Ok("counter-1".to_string())
        );
        assert_eq!(g.bindings().count(), 0);
        // A resource that has no label.
        let err = g
            .relate(&counter(), 7, false, Sender::Guest, None, T)
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "the guest sent a test:host/types@0.1.0.counter that has no label"
        );
    }

    #[test]
    fn synth_lend_ends_with_its_task() {
        let mut g = Gamma::new();
        let c = g
            .relate(&counter(), 1, true, Sender::Host, None, T)
            .unwrap();
        assert_eq!(c, "borrow-counter-1");
        assert_eq!(g.binding("counter-1").unwrap().scope.as_deref(), Some(T));
        assert_eq!(
            g.relate(&counter(), 1, false, Sender::Guest, None, T),
            Err(Error::Lent {
                label: "counter-1".into()
            })
        );
        g.end_lends(T);
        assert_eq!(g.bindings().count(), 0);
    }

    #[test]
    fn guest_lending_takes_no_label() {
        let mut g = Gamma::new();
        let err = g
            .relate(&session(), 1, true, Sender::Guest, None, T)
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
            g.relate(&session(), 3, false, Sender::Guest, Some("s"), T),
            Ok("s".to_string())
        );
        assert_eq!(g.lookup("s", &session()), Ok(3));
        // A borrow the guest sends must find the resource the trace names.
        g.bind("c", &counter(), 1, None).unwrap();
        g.bind("d", &counter(), 2, None).unwrap();
        assert_eq!(
            g.relate(&counter(), 1, true, Sender::Guest, Some("borrow-c"), T),
            Ok("borrow-c".to_string())
        );
        let err = g
            .relate(&counter(), 2, false, Sender::Guest, Some("c"), T)
            .unwrap_err();
        assert_eq!(err.to_string(), "the trace has #c, the guest sent #d");
        // A failed Move leaves Γ unchanged.
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        let err = g
            .relate(&counter(), 9, true, Sender::Guest, Some("borrow-c"), T)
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
            .relate(&counter(), 1, false, Sender::Guest, Some("borrow-c"), T)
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
            g.relate(&counter(), 5, false, Sender::Host, Some("out"), T),
            Ok("out".to_string())
        );
        assert_eq!(g.lookup("out", &counter()), Ok(5));
    }

    #[test]
    fn elab() {
        let mut g = Gamma::new();
        // Bind: a host resource under a free label, bound before the caller makes it.
        assert_eq!(
            g.elab("c", &counter(), false, T),
            Ok(Elaborated::New {
                label: "c".into(),
                scoped: false
            })
        );
        assert_eq!(
            g.elab("c", &counter(), false, T),
            Err(Error::AlreadyBound { label: "c".into() })
        );
        assert_eq!(
            g.lookup("c", &counter()),
            Err(Error::Unmade { label: "c".into() })
        );
        g.attach("c", &counter().into(), Id::ProxyHandle(1))
            .unwrap();
        assert_eq!(g.lookup("c", &counter()), Ok(1));
        assert!(matches!(
            g.attach("c", &counter().into(), Id::ProxyHandle(2)),
            Err(Error::Attached { .. })
        ));
        // Lend, for the task.
        assert_eq!(
            g.elab("borrow-d", &counter(), true, T),
            Ok(Elaborated::New {
                label: "d".into(),
                scoped: true
            })
        );
        assert!(g.binding("d").unwrap().lent());
        // Borrow and Move: a guest resource the host holds.
        g.bind("s", &session(), 4, None).unwrap();
        assert_eq!(
            g.elab("borrow-s", &session(), true, T),
            Ok(Elaborated::Existing(4))
        );
        assert_eq!(
            g.elab("s", &session(), false, T),
            Ok(Elaborated::Existing(4))
        );
        assert_eq!(
            g.elab("s", &session(), false, T),
            Err(Error::NotBound { label: "s".into() })
        );
        assert!(matches!(
            g.elab("c", &session(), false, T),
            Err(Error::WrongType { .. })
        ));
        assert!(matches!(
            g.elab("s", &session(), true, T),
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
        g.elab("e", &counter(), false, T).unwrap();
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
            .map(|(l, b)| (l, b.id, b.scope.as_deref()))
            .collect();
        assert_eq!(
            all,
            vec![
                ("a", Some(Id::ProxyHandle(1)), Some(T)),
                ("b", Some(Id::ProxyHandle(2)), None)
            ]
        );
    }

    // Objects.

    #[test]
    fn a_task_s_calls_and_threads_run_in_it() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        assert_eq!(task, "task-1");
        g.attach(&task, &Kind::Task, Id::Thread(Slot::new(0, 1)))
            .unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let thread = g.open(Kind::Thread, None, Some(&task)).unwrap();
        assert_eq!((sub.as_str(), thread.as_str()), ("subtask-1", "thread-1"));
        g.attach(&thread, &Kind::Thread, Id::Thread(Slot::new(0, 2)))
            .unwrap();
        // A subtask's handle and a thread index of the same number don't meet.
        g.attach(&sub, &Kind::Subtask, Id::GuestHandle(Slot::new(0, 2)))
            .unwrap();
        assert_eq!(g.running(Slot::new(0, 1)), Some(("task-1", None)));
        assert_eq!(
            g.running(Slot::new(0, 2)),
            Some(("task-1", Some("thread-1")))
        );
        assert_eq!(g.running(Slot::new(1, 1)), None);
        assert_eq!(g.by_id(Id::GuestHandle(Slot::new(0, 2))), Some("subtask-1"));
        // The slots are free once their objects are gone.
        let closed = g.close(&thread, &Kind::Thread).unwrap();
        assert_eq!(closed.scope.as_deref(), Some("task-1"));
        assert_eq!(g.running(Slot::new(0, 2)), None);
        let t2 = g.open(Kind::Thread, None, Some(&task)).unwrap();
        g.attach(&t2, &Kind::Thread, Id::Thread(Slot::new(0, 2)))
            .unwrap();
        assert_eq!(t2, "thread-2");
    }

    #[test]
    fn a_subtask_that_returns_at_once_has_no_guest_slot() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let closed = g.close(&sub, &Kind::Subtask).unwrap();
        assert_eq!(closed.id, None);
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
        let relate = g.relate(&task, 3, false, Sender::Host, None, "task-2");
        assert_eq!(relate.unwrap(), "task-3");
        let err = g.elab("task-2", &task, false, "task-2").unwrap_err();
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
    fn misuses_are_errors() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let err = g.open(Kind::Subtask, None, Some("task-9")).unwrap_err();
        assert_eq!(err.to_string(), "#task-9 is not bound");
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g.open(Kind::Thread, None, Some(&sub)).unwrap_err();
        assert_eq!(err.to_string(), "#subtask-1 is a subtask, used as a task");
        g.attach(&sub, &Kind::Subtask, Id::GuestHandle(Slot::new(1, 3)))
            .unwrap();
        let err = g
            .attach(&sub, &Kind::Subtask, Id::GuestHandle(Slot::new(1, 4)))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 already has its identity, and is given the guest's handle 4 in instance 1"
        );
        let other = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g
            .attach(&other, &Kind::Subtask, Id::GuestHandle(Slot::new(1, 3)))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-2 is given the guest's handle 3 in instance 1, which is #subtask-1's"
        );
        // A failed operation leaves Γ unchanged.
        assert_eq!(
            g.binding(&sub).unwrap().id,
            Some(Id::GuestHandle(Slot::new(1, 3)))
        );
        assert_eq!(g.binding(&other).unwrap().id, None);
        assert!(matches!(
            g.close(&task, &Kind::Subtask),
            Err(Error::WrongType { .. })
        ));
        g.close(&task, &Kind::Task).unwrap();
        assert_eq!(g.bindings().count(), 2);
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
/// `bindings::exports::proxy::util::gamma`. The interface names no task: it lends for
/// [`CALL`], the one export call a synchronous run makes at a time.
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
                    $crate::expect($crate::with(|g| {
                        // The second half of Elab's `new`, which bound the label.
                        match g.binding(&label) {
                            Some(b) if b.id.is_none() => {
                                g.attach(&label, &ty.clone().into(), $crate::Id::ProxyHandle(id))
                            }
                            _ => g.bind(&label, &ty, id, scoped.then_some($crate::CALL)),
                        }
                    }))
                }
                fn take(handle: String) -> (iface::ResourceType, u32) {
                    let (ty, id) = $crate::expect($crate::with(|g| g.take(&handle)));
                    (to_wit(ty), id)
                }
                fn end_scope() {
                    $crate::with(|g| g.end_lends($crate::CALL))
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
                        g.relate(&ty, id, borrow, sender, expected.as_deref(), $crate::CALL)
                    }))
                }
                fn elab(handle: String, ty: iface::ResourceType, borrow: bool) -> iface::Elaborated {
                    let ty = from_wit(ty);
                    let elaborated = $crate::with(|g| g.elab(&handle, &ty, borrow, $crate::CALL));
                    match $crate::expect(elaborated) {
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
