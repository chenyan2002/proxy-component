//! In-process context for a host running the proxy runtime directly.
use crate::{Context, Error};
use gamma::{EndKind, Gamma, Kind, Location, Slot};

/// A local label environment shared by forwarding code and ABI hooks.
pub struct LocalGamma(pub Gamma);

fn gamma_err(e: gamma::Error) -> Error {
    Error(e.to_string())
}

impl Context for LocalGamma {
    fn take_effects(&mut self) -> Vec<trace::Effect> {
        self.0.take_effects()
    }
    fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error> {
        self.0.open(kind, label, task).map_err(gamma_err)
    }
    fn attach(&mut self, label: &str, kind: Kind, location: Location) -> Result<(), Error> {
        self.0.attach(label, &kind, location).map_err(gamma_err)
    }
    fn close(&mut self, label: &str, kind: Kind) -> Result<(), Error> {
        self.0.close(label, &kind).map(drop).map_err(gamma_err)
    }
    fn label_of(&self, kind: Kind, location: Location) -> Option<String> {
        self.0.label_of(&kind, location).map(str::to_string)
    }
    fn ends_in_guest(&self, kind: Kind, end: EndKind) -> Vec<String> {
        let labels = self.0.ends_in_guest(&kind, end);
        labels.into_iter().map(str::to_string).collect()
    }
    fn end_scope(&mut self, task: &str) {
        self.0.end_lends(task)
    }
    fn running(&self, slot: Slot) -> Option<(String, Option<String>)> {
        let (task, thread) = self.0.running(slot)?;
        Some((task.to_string(), thread.map(str::to_string)))
    }
    fn has_task(&self) -> bool {
        self.0.bindings().any(|(_, b)| b.kind == Kind::Task)
    }
}
