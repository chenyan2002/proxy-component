//! The Component Model objects a trace names: tasks, subtasks and threads (see
//! `docs/p3-thin-abi.md`, "Trace format"). They are [`Binding`]s like resources, of the object
//! kinds: [`Kind::Task`], [`Kind::Subtask`] and [`Kind::Thread`].
//!
//! The objects are the guest's own: its instance numbers them, and only its hooks see the
//! numbers. A proxy across the boundary has objects of its own for the same call (the exports
//! proxy a subtask for a task of the guest, the imports proxy a task for a subtask), numbered
//! in its own tables, and nothing relates the two numberings. So a binding has a guest side
//! alone, attached by the hook that first sees it:
//!
//! | Kind | Guest slot | Attached at |
//! | --- | --- | --- |
//! | task | the index of the task's implicit thread | its entry |
//! | subtask | the subtask handle, none if the call returned at once | its lowering's `after` |
//! | thread | the thread's index | its start |
//!
//! The proxy side needs no number. The forwarding code opens a call's label, and keeps it for
//! the call's result. A subtask and a spawned thread are scoped to the task they run in, so a
//! hook's thread index names the line's task and thread (see [`Gamma::running`]).
use std::fmt;

use crate::{Binding, Error, Gamma, Kind, Side};

impl Kind {
    /// The guest index space of its slots: `None` for a resource, which has no guest side.
    pub fn space(&self) -> Option<Space> {
        match self {
            Kind::Task | Kind::Thread => Some(Space::Thread),
            Kind::Subtask => Some(Space::Handle),
            Kind::Resource(_) => None,
        }
    }
    fn object_space(&self) -> Space {
        self.space().expect("a resource is no object")
    }
}

/// An index space of a component instance.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Space {
    /// Thread indices, as `thread.index` returns them.
    Thread,
    /// The handle table, of waitables among others.
    Handle,
}

/// A guest-side identity: an index in one of an instance's spaces. `instance` is the instance
/// number the rewriter gives the hook site.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Slot {
    pub instance: u32,
    pub index: u32,
}

/// A slot in its space, for errors: e.g. `the guest's handle 3 in instance 1`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place(pub Space, pub Slot);

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Place(space, Slot { instance, index }) = self;
        let space = match space {
            Space::Thread => "thread",
            Space::Handle => "handle",
        };
        write!(f, "the guest's {space} {index} in instance {instance}")
    }
}

impl Binding {
    /// The guest's place of the binding: its slot in its space, if it has one.
    fn place(&self) -> Option<Place> {
        Some(Place(self.kind.space()?, self.guest?))
    }
}

impl Gamma {
    /// Binds a new object of `kind`: Synth (`label` is `None`) takes a fresh label, e.g.
    /// `subtask-3`; Check and Elab take the trace's, which must be free. A subtask or thread
    /// runs in `task`, which must be a live task; a task runs in none. Its slot is not known
    /// yet. Returns the label. Resources are bound by their rules instead.
    pub fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error> {
        kind.object_space();
        assert_eq!(
            kind == Kind::Task,
            task.is_none(),
            "only a task runs in no task"
        );
        if let Some(task) = task {
            self.object(task, Kind::Task)?;
        }
        let label = match label {
            Some(label) => label.to_string(),
            None => self.fresh(&kind),
        };
        self.insert(&label, Binding::new(kind, task))?;
        Ok(label)
    }

    /// The live object `label`, which must be of `kind`.
    pub fn object(&self, label: &str, kind: Kind) -> Result<&Binding, Error> {
        self.get(label, &kind)
    }

    /// Records the guest's slot of `label`, once. The slot must be no other live binding's in
    /// its space: the guest reuses a thread index or a handle only after its object is gone.
    pub fn attach(&mut self, label: &str, kind: Kind, slot: Slot) -> Result<(), Error> {
        let space = kind.object_space();
        let side = Side::Guest(Place(space, slot));
        if self.object(label, kind)?.guest.is_some() {
            return Err(Error::Attached {
                label: label.to_string(),
                side,
            });
        }
        if let Some(by) = self.by_slot(space, slot) {
            return Err(Error::Taken {
                label: label.to_string(),
                side,
                by: by.to_string(),
            });
        }
        self.bindings.get_mut(label).unwrap().guest = Some(slot);
        Ok(())
    }

    /// The live binding in the guest's `slot` of `space`.
    pub fn by_slot(&self, space: Space, slot: Slot) -> Option<&str> {
        let place = Place(space, slot);
        self.find(|b| b.place() == Some(place))
    }

    /// The task, and the spawned thread if it is one, that the guest's thread `slot` runs: what
    /// a hook's `thread` names. `None` if no live task or thread has the slot.
    pub fn running(&self, slot: Slot) -> Option<(&str, Option<&str>)> {
        let label = self.by_slot(Space::Thread, slot)?;
        let binding = &self.bindings[label];
        match binding.kind {
            Kind::Task => Some((label, None)),
            Kind::Thread => Some((binding.scope.as_deref().unwrap(), Some(label))),
            _ => unreachable!("only tasks and threads have thread slots"),
        }
    }

    /// Consumes `label`, which must be a live object of `kind`, and returns its binding. Its
    /// slot is free after.
    pub fn close(&mut self, label: &str, kind: Kind) -> Result<Binding, Error> {
        self.object(label, kind)?;
        Ok(self.bindings.remove(label).unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Owner, ResourceType, Sender};

    fn slot(instance: u32, index: u32) -> Slot {
        Slot { instance, index }
    }

    #[test]
    fn a_task_s_calls_and_threads_run_in_it() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        assert_eq!(task, "task-1");
        g.attach(&task, Kind::Task, slot(0, 1)).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let thread = g.open(Kind::Thread, None, Some(&task)).unwrap();
        assert_eq!((sub.as_str(), thread.as_str()), ("subtask-1", "thread-1"));
        g.attach(&thread, Kind::Thread, slot(0, 2)).unwrap();
        // A subtask's handle and a thread index of the same number don't meet.
        g.attach(&sub, Kind::Subtask, slot(0, 2)).unwrap();
        assert_eq!(g.running(slot(0, 1)), Some(("task-1", None)));
        assert_eq!(g.running(slot(0, 2)), Some(("task-1", Some("thread-1"))));
        assert_eq!(g.running(slot(1, 1)), None);
        assert_eq!(g.by_slot(Space::Handle, slot(0, 2)), Some("subtask-1"));
        // The slots are free once their objects are gone.
        let closed = g.close(&thread, Kind::Thread).unwrap();
        assert_eq!(closed.scope.as_deref(), Some("task-1"));
        assert_eq!(g.running(slot(0, 2)), None);
        let t2 = g.open(Kind::Thread, None, Some(&task)).unwrap();
        g.attach(&t2, Kind::Thread, slot(0, 2)).unwrap();
        assert_eq!(t2, "thread-2");
    }

    #[test]
    fn a_subtask_that_returns_at_once_has_no_guest_slot() {
        let mut g = Gamma::new();
        let task = g.open(Kind::Task, None, None).unwrap();
        let sub = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let closed = g.close(&sub, Kind::Subtask).unwrap();
        assert_eq!((closed.proxy, closed.guest), (None, None));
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
            g.close("task-1", Kind::Task).unwrap_err().to_string(),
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
        g.attach(&sub, Kind::Subtask, slot(1, 3)).unwrap();
        let err = g.attach(&sub, Kind::Subtask, slot(1, 4)).unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 already has its side, and is given the guest's handle 4 in instance 1"
        );
        let other = g.open(Kind::Subtask, None, Some(&task)).unwrap();
        let err = g.attach(&other, Kind::Subtask, slot(1, 3)).unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-2 is given the guest's handle 3 in instance 1, which is #subtask-1's"
        );
        // A failed operation leaves Γ unchanged.
        assert_eq!(
            g.object(&sub, Kind::Subtask).unwrap().guest,
            Some(slot(1, 3))
        );
        assert_eq!(g.object(&other, Kind::Subtask).unwrap().guest, None);
        assert!(matches!(
            g.close(&task, Kind::Subtask),
            Err(Error::WrongType { .. })
        ));
        g.close(&task, Kind::Task).unwrap();
        assert_eq!(g.bindings().count(), 2);
    }
}
