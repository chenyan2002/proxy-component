//! Γ, the context that binds trace labels (see `docs/replay-labels.md`).
//!
//! A label names one thing that crosses the boundary between the guest and the host, from when
//! it first crosses until it is consumed: a resource, one of the guest's Component Model
//! objects, a task, subtask or thread, or a stream or future the guest shares with the outside.
//! After that the label is free again.
//!
//! Every binding has the same shape, a [`Binding`]: its [`Kind`] τ, its location
//! [`Location`] ι, and the task it belongs to. The location is where the thing is in the run,
//! in the numbering of the side that sees it whole:
//!
//! | τ | Location | Scope |
//! | --- | --- | --- |
//! | resource | [`Location::ProxyHandle`], the proxy's number for it | lent: the task it is lent to |
//! | subtask | [`Location::GuestHandle`], in the guest's handle table | its task |
//! | task, thread | [`Location::Thread`], a thread index in the guest | a thread: its task |
//! | stream, future | [`Location::Pair`], where each of its two ends is | none |
//!
//! Only a stream's or future's location changes while it is bound. A subtask is a handle like a
//! stream or future end, in the same table; it only never occurs in a value. A stream or future
//! has two ends, each in the guest at a handle or out of it until it is dropped, and its label
//! lasts until both are dropped: it outlives the call it crossed in. The guest's handle for an
//! end changes whenever the end leaves or arrives, and the proxy renumbers its own whenever it
//! moves, so the label is its only stable name. Γ keeps the guest's handles only; the proxy's
//! end keeps the label.
//!
//! The guest's objects have no proxy number: the proxies have objects of their own
//! for the same calls, in their own tables, and nothing relates the two numberings. A binding
//! can be made before its location is known, which is then attached where it becomes visible:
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
use std::fmt;

/// Γ itself, its rules and its component glue: only what holds a run's bindings needs them. A
/// crate that only passes Γ's types around, like the proxy runtime, leaves them out.
#[cfg(feature = "logic")]
mod logic;
#[cfg(feature = "logic")]
pub use logic::*;

mod bindings {
    wit_bindgen::generate!({
        path: "wit/util.wit",
        world: "proxy:util/crate-gamma-types",
        additional_derives: [PartialEq, Eq, Hash],
        // No function of the world uses them.
        generate_unused_types: true,
    });
}

/// The types of `proxy:util/gamma-types`, for the `with` of the other bindings of it:
/// `"proxy:util/gamma-types": gamma::types`.
pub mod types {
    pub use crate::bindings::proxy::util::gamma_types::*;
}
pub use types::{
    Elaborated, EndKind, EndPair, Kind, Location, Owner, Place, ResourceType, Sender, Slot,
};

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

impl Kind {
    /// The prefix of its fresh labels, e.g. `counter` for `counter-3`, `task` for `task-1`.
    pub fn prefix(&self) -> &str {
        match self {
            Kind::Resource(ty) => ty.short_name(),
            Kind::Task => "task",
            Kind::Subtask => "subtask",
            Kind::Thread => "thread",
            Kind::Stream => "stream",
            Kind::Future => "future",
        }
    }
    /// Its full name, e.g. `test:host/types@0.1.0.counter`, or `task`.
    pub fn name(&self) -> &str {
        match self {
            Kind::Resource(ty) => &ty.name,
            _ => self.prefix(),
        }
    }
    /// Whether it is a stream or future, which has ends.
    pub fn has_ends(&self) -> bool {
        matches!(self, Kind::Stream | Kind::Future)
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
    /// Whether a binding of this kind can be at `location`.
    pub fn fits(&self, location: &Location) -> bool {
        matches!(
            (self, location),
            (Kind::Resource(_), Location::ProxyHandle(_))
                | (Kind::Subtask, Location::GuestHandle(_))
                | (Kind::Task | Kind::Thread, Location::Thread(_))
                | (Kind::Stream | Kind::Future, Location::Pair(_))
        )
    }
}

impl Slot {
    pub fn new(instance: u32, index: u32) -> Self {
        Slot { instance, index }
    }
}

impl EndPair {
    /// Both ends out of the guest: a stream or future when it is bound.
    pub fn out() -> Self {
        EndPair {
            readable: Some(Place::Out),
            writable: Some(Place::Out),
        }
    }
    /// Where `end` is, or `None` once dropped.
    pub fn get(&self, end: EndKind) -> Option<Place> {
        match end {
            EndKind::Readable => self.readable,
            EndKind::Writable => self.writable,
        }
    }
    pub fn set(&mut self, end: EndKind, place: Option<Place>) {
        match end {
            EndKind::Readable => self.readable = place,
            EndKind::Writable => self.writable = place,
        }
    }
    /// The end in the guest at `slot`, if one is.
    pub fn at(&self, slot: Slot) -> Option<EndKind> {
        [EndKind::Readable, EndKind::Writable]
            .into_iter()
            .find(|end| self.get(*end) == Some(Place::Guest(slot)))
    }
}

impl Location {
    /// The guest handles it holds: a subtask's handle, or a stream's or future's ends in the
    /// guest. A thread index is in another table.
    pub fn handles(self) -> impl Iterator<Item = Slot> {
        let guest = |place: Option<Place>| match place {
            Some(Place::Guest(slot)) => Some(slot),
            _ => None,
        };
        let (a, b) = match self {
            Location::GuestHandle(slot) => (Some(slot), None),
            Location::Pair(pair) => (guest(pair.readable), guest(pair.writable)),
            Location::ProxyHandle(_) | Location::Thread(_) => (None, None),
        };
        a.into_iter().chain(b)
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Location::ProxyHandle(id) => write!(f, "the proxy's handle {id}"),
            Location::GuestHandle(Slot { instance, index }) => {
                write!(f, "the guest's handle {index} in instance {instance}")
            }
            Location::Thread(Slot { instance, index }) => {
                write!(f, "the guest's thread {index} in instance {instance}")
            }
            Location::Pair(pair) => write!(
                f,
                "a readable end {} and a writable end {}",
                place_text(pair.readable),
                place_text(pair.writable)
            ),
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Guest(Slot { instance, index }) => write!(
                f,
                "in the guest, at its handle {index} in instance {instance}"
            ),
            Place::Out => f.write_str("out of the guest"),
        }
    }
}

/// How an end's place reads in a message: where it is, or dropped once it is gone.
pub fn place_text(place: Option<Place>) -> String {
    match place {
        Some(place) => place.to_string(),
        None => "dropped".to_string(),
    }
}

impl fmt::Display for EndKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EndKind::Readable => "readable",
            EndKind::Writable => "writable",
        })
    }
}

impl fmt::Display for Sender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Sender::Host => "the host",
            Sender::Guest => "the guest",
        })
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
