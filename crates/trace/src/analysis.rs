//! Causal order of observations in a recording.
use crate::{Effect, Event, Line, Side};
use std::collections::HashMap;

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
    let mut history = HashMap::<_, History>::new();
    let mut scopes = HashMap::new();
    let mut graph = Vec::with_capacity(lines.len());
    let mut seen = vec![usize::MAX; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        let mut preds = Vec::new();
        causal(line, &mut scopes, |location, mode| {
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
