//! Causal order and conservative stability constraints for host moves.
//!
//! ```text
//! analyze(lines):
//!     actions = classify(lines)
//!     C = conflicts(causal_accesses(lines))
//!     G = C ∪ conflicts(stability_accesses(lines, actions))
//!     return {causal: C, stability: G − C}
//!
//! conflicts(accesses):
//!     edges = ∅
//!     for each location x: writer[x] = ∅, readers[x] = ∅
//!     for each event i in recorded order:
//!         for (x, mode) in accesses[i]:
//!             preds = writer[x]
//!             if mode == Read:
//!                 readers[x] = readers[x] ∪ {i}
//!             else:
//!                 preds = preds ∪ readers[x]
//!                 writer[x] = {i}
//!                 readers[x] = ∅
//!             edges = edges ∪ {j → i for j in preds if j ≠ i}
//!     return edges
//! ```
mod stability;
use crate::{Effect, Event, Line, Side};
use std::collections::HashMap;
use std::hash::Hash;

#[derive(PartialEq, Eq, Hash)]
enum Location<'a> {
    Guest,
    Task(&'a str),
    Pair(&'a str),
    Resource(&'a str),
}

enum Access {
    Read,
    Write,
}

/// A read follows the last write. A write also follows all intervening
/// reads. Earlier conflicts are covered transitively.
#[derive(Default)]
struct History {
    writer: Option<usize>,
    readers: Vec<usize>,
}

impl History {
    fn access(&mut self, i: usize, mode: Access, preds: &mut Vec<usize>) {
        preds.extend(self.writer);
        match mode {
            Access::Read => self.readers.push(i),
            Access::Write => {
                preds.append(&mut self.readers);
                self.writer = Some(i);
            }
        }
    }
}

/// Direct causal predecessors of each line, indexed from zero, as used by
/// [`crate::Cursor`]. Only the original order and portable trace fields matter.
pub fn predecessors(lines: &[Line]) -> Vec<Vec<usize>> {
    let mut scopes = HashMap::new();
    conflicts(lines, |_, line, access| causal(line, &mut scopes, access))
}

/// Incoming edges for one observation. Each predecessor is a zero-based
/// index in the original recording. An edge occurs in at most one list.
#[derive(Debug, PartialEq, Eq)]
pub struct Dependencies {
    /// Replay requires this order.
    pub causal: Vec<usize>,
    /// Additional order needed to preserve observations conservatively.
    pub stability: Vec<usize>,
}

impl Dependencies {
    /// All direct predecessors required for a stable schedule.
    pub fn stable(&self) -> impl Iterator<Item = usize> + '_ {
        self.causal.iter().chain(&self.stability).copied()
    }
}

/// Analyze the original recording once. Keep guest lines and export
/// collections pinned. Reuse these edges across edits, including after
/// a move that violates a stability edge. Replay only needs [`predecessors`].
pub fn analyze(lines: &[Line]) -> Vec<Dependencies> {
    let causal = predecessors(lines);
    let extra = stability::constraints(lines);
    let mut seen = vec![usize::MAX; lines.len()];
    causal
        .into_iter()
        .zip(extra)
        .enumerate()
        .map(|(i, (causal, mut stability))| {
            for &j in &causal {
                seen[j] = i;
            }
            stability.retain(|&j| seen[j] != i);
            Dependencies { causal, stability }
        })
        .collect()
}

/// Both kinds of location use the same read/write conflict rule.
fn conflicts<'a, K: Eq + Hash>(
    lines: &'a [Line],
    mut describe: impl FnMut(usize, &'a Line, &mut dyn FnMut(K, Access)),
) -> Vec<Vec<usize>> {
    let mut history = HashMap::<K, History>::new();
    let mut graph = Vec::with_capacity(lines.len());
    let mut seen = vec![usize::MAX; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        let mut preds = Vec::new();
        describe(i, line, &mut |location, mode| {
            history
                .entry(location)
                .or_default()
                .access(i, mode, &mut preds);
        });
        // Multiple locations can give the same edge. A line can also
        // mention one binding more than once.
        preds.retain(|&j| j != i && std::mem::replace(&mut seen[j], i) != i);
        graph.push(preds);
    }
    graph
}

fn causal<'a>(
    line: &'a Line,
    scopes: &mut HashMap<&'a str, &'a [Effect]>,
    mut access: impl FnMut(Location<'a>, Access),
) {
    use Access::*;
    use Location::*;

    // The guest serializes all of its observations, including both ends
    // of every subtask. Export results are collected independently.
    let mut ending = &[][..];
    match &line.side {
        Side::Guest(task) => {
            access(Guest, Write);
            if matches!(line.event, Event::Export(_) | Event::TaskReturn) {
                access(Task(task), Write);
            }
            if matches!(line.event, Event::Export(_)) {
                scopes.insert(task, &line.effects);
            }
        }
        Side::Host(task) if matches!(line.event, Event::ExportRet(_)) => {
            access(Task(task), Write);
            ending = scopes.remove(task.as_str()).unwrap_or_default();
        }
        Side::Host(pair) => access(Pair(pair), Write),
    }
    for pair in line.pairs() {
        access(Pair(pair), Write);
    }

    if let Event::HostDrop(label) | Event::GuestDrop(label) = &line.event {
        access(Resource(label), Write);
    }
    // A lend expires at the return. A borrowed argument stays in use
    // through the return, independently of other shared borrows.
    let scoped = ending
        .iter()
        .filter(|e| matches!(e, Effect::Borrow(_) | Effect::Lend(_)));
    for effect in line.effects.iter().chain(scoped) {
        match effect {
            Effect::Bind(label) | Effect::Move(label) | Effect::Lend(label) => {
                access(Resource(label), Write)
            }
            Effect::Borrow(label) => access(Resource(label), Read),
            Effect::Readable(_) | Effect::Writable(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn a_lend_expires_before_the_label_can_be_reused() {
        let lines = parse(
            r##"{"side":{"Guest":"#a"},"effects":[{"Lend":"#x"}],"Export":{"method":"a","args":["#borrow-x"]}}
{"side":{"Guest":"#a"},"effects":[{"Borrow":"#x"},{"Borrow":"#x"}],"Call":{"subtask":"#s","method":"f","args":["#borrow-x","#borrow-x"]}}
{"side":{"Guest":"#a"},"Ret":{"subtask":"#s","ret":null}}
{"side":{"Host":"#a"},"ExportRet":{"ret":null}}
{"side":{"Guest":"#b"},"effects":[{"Bind":"#x"}],"Export":{"method":"b","args":["#x"]}}
"##,
        );
        assert_eq!(
            predecessors(&lines),
            [vec![], vec![0], vec![1], vec![0, 1], vec![2, 3]]
        );
    }

    #[test]
    fn a_callback_uses_its_event_to_interpret_effects() {
        let lines = parse(
            r##"{"side":{"Host":"#p"},"HostWrite":{"items":"[1]"}}
{"side":{"Guest":"#t"},"effects":[{"Writable":"#p"}],"Callback":{"source":"#s","event":{"Subtask":{"ret":"#p"}}}}
{"side":{"Guest":"#t"},"effects":[{"Writable":"#p"}],"Callback":{"source":"@0:4","event":{"StreamRead":{"count":1,"result":"Completed"}}}}
{"side":{"Guest":"#t"},"GuestReadableDrop":"#p"}
{"side":{"Host":"#p"},"HostWritableDrop":null}
"##,
        );
        // The relay can run before subtask delivery. The guest's copy
        // meets it via a candidate, and the named drop needs no candidate.
        let preds = predecessors(&lines);
        assert!(preds[1].is_empty());
        assert_eq!(preds[2], [1, 0]);
        assert_eq!(lines[2].pair_end(), None);
        assert_eq!(preds[4], [3]);
    }
}
