//! The labels of Γ's objects, one type per kind, so that the runtime can't pass a label of one
//! kind as another's, nor make one up. Only Γ's answers make them: `open`, `running` and
//! `label_of`. The labels a proxy or the trace gives as strings are looked up among those the
//! runtime holds (each type borrows as its `str`, without `#`). Γ's resource labels stay
//! strings: they are in WAVE values.
use crate::{Context, Error};
use gamma::{Kind, Location, Slot};
use std::borrow::Borrow;
use std::fmt;

pub trait Label: Sized {
    const KIND: Kind;
    /// Only this module has a [`Made`], to make a label of what Γ gave.
    fn new(label: String, made: Made) -> Self;
    fn as_str(&self) -> &str;
}

/// That Γ gave a label.
pub struct Made(());

macro_rules! labels {
    ($($(#[$doc:meta])* $name:ident = $kind:expr,)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $name(String);
        impl Label for $name {
            const KIND: Kind = $kind;
            fn new(label: String, _: Made) -> Self {
                $name(label)
            }
            fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                &self.0
            }
        }
        /// The trace's form, e.g. `#task-1`.
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "#{}", self.0)
            }
        }
    )*};
}
labels! {
    /// An export call, or a call by another instance of the guest.
    Task = Kind::Task,
    /// A call the guest makes.
    Subtask = Kind::Subtask,
    /// A thread of a task.
    Thread = Kind::Thread,
}

/// Opens an object of `L` running in `task`, under the trace's label in a replay.
pub fn open<L: Label>(
    ctx: &mut impl Context,
    label: Option<&str>,
    task: Option<&Task>,
) -> Result<L, Error> {
    let label = ctx.open(L::KIND, label, task.map(|t| t.as_str()))?;
    Ok(make(label))
}

pub fn attach<L: Label>(
    ctx: &mut impl Context,
    label: &L,
    location: Location,
) -> Result<(), Error> {
    ctx.attach(label.as_str(), L::KIND, location)
}

pub fn close<L: Label>(ctx: &mut impl Context, label: &L) -> Result<(), Error> {
    ctx.close(label.as_str(), L::KIND)
}

pub fn label_of<L: Label>(ctx: &impl Context, location: Location) -> Option<L> {
    ctx.label_of(L::KIND, location).map(make)
}

/// The task and thread the guest's thread `slot` runs.
pub fn running(ctx: &impl Context, slot: Slot) -> Option<(Task, Option<Thread>)> {
    let (task, thread) = ctx.running(slot)?;
    Some((Task(task), thread.map(Thread)))
}

/// A label Γ gave for `L`.
fn make<L: Label>(label: String) -> L {
    L::new(label, Made(()))
}
