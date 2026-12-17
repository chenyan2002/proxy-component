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
pub use types::{Elaborated, Id, Kind, Owner, ResourceType, Sender, Slot};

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

impl Slot {
    pub fn new(instance: u32, index: u32) -> Self {
        Slot { instance, index }
    }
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
