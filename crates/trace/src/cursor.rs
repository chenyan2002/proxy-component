use crate::*;
use std::collections::HashMap;

/// A replay's position in its trace, a DAG over its lines (`docs/p3-thin-abi.md`, "The trace as
/// a DAG"). Two lines are ordered if they name a common object, in file order:
/// - the guest's lines are one chain;
/// - each host object is a chain, including pair handoffs;
/// - resource transfers and drops wait for all outstanding uses. Shared
///   borrows need not finish in the same order in which they started.
///
/// A replay consumes lines out of file order once their predecessors are consumed.
pub struct Cursor {
    lines: Vec<Line>,
    /// Each line's predecessors.
    pub(crate) preds: Vec<Vec<usize>>,
    consumed: Vec<bool>,
}

/// A chain of the DAG.
#[derive(PartialEq, Eq, Hash)]
enum Chain<'a> {
    Guest,
    Object(&'a str),
    Resource(&'a str),
}

/// The last change to an object and the uses since then.
#[derive(Default)]
struct Access {
    change: Option<usize>,
    uses: Vec<usize>,
}

/// Replay takes pair candidates and typed effects from the record. It checks
/// the actual values against Γ as they cross.
fn untimed(line: &Line) -> Line {
    Line {
        effects: vec![],
        at: None,
        overhead: None,
        called_at: None,
        returned_at: None,
        ..line.clone()
    }
}

/// A host's line that the replay does on the end's mock: any but an `ExportRet`, which the
/// exports proxy reports when it sees the return.
fn is_end_line(line: &Line) -> bool {
    line.host_object().is_some() && line.event.host_end().is_some()
}

/// Direct predecessors of each observation, indexed from zero. This is the
/// same graph used by the replay cursor. Callers can inspect it without
/// cloning the observations or creating a replay.
pub fn predecessors(lines: &[Line]) -> Vec<Vec<usize>> {
    let mut last: HashMap<Chain, Access> = HashMap::new();
    let mut scopes = HashMap::new();
    let mut preds = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let mut p = Vec::new();
        let mut access = |chain, write| {
            let prior = last.entry(chain).or_default();
            let mut after = |j| {
                if j != i && !p.contains(&j) {
                    p.push(j);
                }
            };
            if let Some(j) = prior.change {
                after(j);
            }
            if write {
                prior.uses.drain(..).for_each(after);
                prior.change = Some(i);
            } else {
                prior.uses.push(i);
            }
        };
        access(
            match &line.side {
                Side::Host(object) => Chain::Object(object),
                Side::Guest(_) => Chain::Guest,
            },
            true,
        );
        for pair in line.pairs() {
            access(Chain::Object(pair), true);
        }
        let mut ending = &[][..];
        match (&line.side, &line.event) {
            (Side::Guest(task), Event::Export(_)) => {
                scopes.insert(task, line.effects.as_slice());
            }
            (Side::Host(task), Event::ExportRet(_)) => {
                // The proxy can still use a borrowed argument until it
                // reports the result. A lend also expires here.
                ending = scopes.remove(task).unwrap_or_default();
            }
            (_, Event::HostDrop(label) | Event::GuestDrop(label)) => {
                access(Chain::Resource(label), true)
            }
            _ => {}
        }
        let scoped = ending
            .iter()
            .filter(|e| matches!(e, Effect::Borrow(_) | Effect::Lend(_)));
        for effect in line.effects.iter().chain(scoped) {
            match effect {
                Effect::Bind(label) | Effect::Move(label) | Effect::Lend(label) => {
                    access(Chain::Resource(label), true)
                }
                Effect::Borrow(label) => access(Chain::Resource(label), false),
                Effect::Readable(_) | Effect::Writable(_) => {}
            }
        }
        preds.push(p);
    }
    preds
}

impl Cursor {
    pub fn new(lines: Vec<Line>) -> Self {
        let preds = predecessors(&lines);
        let consumed = vec![false; lines.len()];
        Cursor {
            lines,
            preds,
            consumed,
        }
    }

    /// The first line left that `f` takes.
    fn first(&self, f: impl Fn(&Line) -> bool) -> Option<usize> {
        (0..self.lines.len()).find(|&i| !self.consumed[i] && f(&self.lines[i]))
    }

    /// The index of the guest's next line.
    fn head(&self) -> Option<usize> {
        self.first(|l| matches!(l.side, Side::Guest(_)))
    }

    /// The guest's next line.
    pub fn next(&self) -> Option<&Line> {
        self.head().map(|i| &self.lines[i])
    }

    /// The next line on a guest thread or a host object. The object's chain
    /// includes guest observations and handoffs on the pair.
    pub fn next_of(&self, side: &Side) -> Option<&Line> {
        self.first(|line| {
            line.side == *side
                || matches!(side, Side::Host(end) if line.pairs().any(|pair| pair == end))
        })
        .map(|i| &self.lines[i])
    }

    /// The earliest outstanding host prerequisite of the next guest line.
    /// After the last guest line, take the first remaining end action, subject
    /// to the same prerequisites. For `ExportRet`, wait for the exports proxy
    /// to report the return that hands over a resource or an end.
    pub fn pending(&self) -> Option<&Line> {
        self.pending_index().map(|i| &self.lines[i])
    }

    fn pending_index(&self) -> Option<usize> {
        // A final read or drop can still depend on the return that creates its mock.
        let head = self.head().or_else(|| self.first(is_end_line))?;
        // A consumed line's ancestors are all consumed, so the search stops at one.
        let mut seen = vec![false; self.lines.len()];
        let mut stack = vec![head];
        let mut found = is_end_line(&self.lines[head]).then_some(head);
        while let Some(i) = stack.pop() {
            for &j in &self.preds[i] {
                if self.consumed[j] || seen[j] {
                    continue;
                }
                seen[j] = true;
                if matches!(self.lines[j].side, Side::Host(_)) {
                    found = Some(found.map_or(j, |f| f.min(j)));
                }
                stack.push(j);
            }
        }
        found
    }

    /// Checks a line the run would write against the trace, and consumes the trace's: the next
    /// line of the run line's chain, a guest's next line or the next line on a host's object,
    /// once its predecessors are consumed.
    pub fn push(&mut self, line: &Line) -> Result<(), String> {
        let i = match &line.side {
            Side::Guest(_) => self.head(),
            side @ Side::Host(_) => self.first(|l| l.side == *side),
        };
        let Some(i) = i else {
            return Err(format!(
                "the trace has ended, but the run has {}",
                json(line)
            ));
        };
        if untimed(&self.lines[i]) != untimed(line) {
            return Err(format!(
                "the trace has {}, but the run has {}",
                json(&self.lines[i]),
                json(line)
            ));
        }
        if let Some(&j) = self.preds[i].iter().find(|&&j| !self.consumed[j]) {
            return Err(format!(
                "the run has {}, but the trace has {} before it",
                json(line),
                json(&self.lines[j])
            ));
        }
        self.consumed[i] = true;
        Ok(())
    }

    /// Ends a replay: the run must have reached the end of the trace.
    pub fn finish(&self) -> Result<(), String> {
        match self.first(|_| true) {
            Some(i) => Err(format!(
                "the run ended before the trace's {}",
                json(&self.lines[i])
            )),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_distinguish_the_ends_on_one_chain() {
        let reader = Line::host("#stream-1", Event::HostReadableDrop);
        let writer = Line::host("#stream-1", Event::HostWritableDrop);
        let lines = vec![writer.clone(), reader.clone()];
        assert_eq!(predecessors(&lines), vec![vec![], vec![0]]);
        let mut cursor = Cursor::new(lines);
        assert!(cursor.push(&reader).is_err());
        cursor.push(&writer).unwrap();
        cursor.push(&reader).unwrap();
        cursor.finish().unwrap();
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

    /// A task that writes a stream and a future the host reads, and gets their events at two
    /// waits. The record ran the host's lines on `#future-1` before the first wait, so both
    /// events were pending there.
    const TRACE: &str = r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.run","args":[]}}
{"side":{"Guest":"#task-1"},"effects":[{"Readable":"#stream-1"}],"Write":{"end":"@0:5","len":33,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"effects":[{"Readable":"#future-1"}],"Write":{"end":"@0:7","len":null,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Yield"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"ok"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Host":"#stream-1"},"HostDone":{"count":33,"items":"b\"asked for 250ms, slept 253.215ms\\n\"","result":"Completed"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Host":"#future-1"},"HostRead":{"capacity":1}}
{"side":{"Host":"#future-1"},"HostDone":{"count":1,"items":"[ok(none)]","result":"Completed"}}
{"side":{"Host":"#future-1"},"HostReadableDrop":null}
{"side":{"Guest":"#task-1"},"Callback":null}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#task-1"},"effects":[{"Readable":"#stream-1"}],"Callback":{"source":"@0:5","event":{"StreamWrite":{"count":33,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Host":"#stream-1"},"HostDone":{"count":0,"items":"[]","result":"Dropped"}}
{"side":{"Host":"#stream-1"},"HostReadableDrop":null}
{"side":{"Guest":"#task-1"},"effects":[{"Readable":"#future-1"}],"Callback":{"source":"@0:7","event":{"FutureWrite":"Completed"}}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
"##;

    fn trace() -> Vec<Line> {
        let lines = parse(TRACE);
        assert_eq!(
            lines.len(),
            TRACE.lines().count(),
            "every line of TRACE parses"
        );
        lines
    }

    /// The index of the first line whose JSON contains `pat`.
    fn find(lines: &[Line], pat: &str) -> usize {
        lines
            .iter()
            .position(|l| json(l).contains(pat))
            .unwrap_or_else(|| panic!("no line has {pat}"))
    }

    /// The line of a host's end the replay does next, if any.
    fn end_line(cursor: &Cursor) -> Option<Line> {
        cursor.pending().filter(|l| is_end_line(l)).cloned()
    }

    /// Replays `lines` against `trace` as a run that writes them in their order would: the
    /// host's end lines when `pending` asks for them, the others as they come.
    fn replay(trace: Vec<Line>, run: &[Line]) -> Result<(), String> {
        let mut cursor = Cursor::new(trace);
        let mut run: std::collections::VecDeque<Line> = run.iter().cloned().collect();
        while let Some(line) = run.front().cloned() {
            if let Some(host) = end_line(&cursor) {
                cursor.push(&host)?;
                let k = run.iter().position(|l| *l == host).unwrap();
                run.remove(k);
                continue;
            }
            cursor.push(&line)?;
            run.pop_front();
        }
        cursor.finish()
    }

    #[test]
    fn the_trace_replays_as_recorded() {
        let lines = trace();
        replay(lines.clone(), &lines).unwrap();
    }

    #[test]
    fn independent_host_lines_may_move() {
        let lines = trace();
        // The host's lines on `#future-1`, below the guest's delivery of `#stream-1`.
        let mut moved = lines.clone();
        let future: Vec<Line> = moved
            .iter()
            .filter(|l| l.side == Side::Host("#future-1".into()))
            .cloned()
            .collect();
        moved.retain(|l| l.side != Side::Host("#future-1".into()));
        let at = find(&moved, "\"StreamWrite\"") + 1;
        for (k, l) in future.into_iter().enumerate() {
            moved.insert(at + k, l);
        }
        assert_ne!(moved, lines);
        // The trace as recorded, against a run in the moved order, and the other way.
        replay(lines.clone(), &moved).unwrap();
        replay(moved.clone(), &lines).unwrap();
    }

    #[test]
    fn the_replay_defers_a_host_line_until_the_guest_needs_it() {
        let lines = trace();
        let mut cursor = Cursor::new(lines.clone());
        let delivery = find(&lines, "\"StreamWrite\"");
        for line in &lines[..delivery] {
            if matches!(line.side, Side::Guest(_)) || matches!(line.event, Event::ExportRet(_)) {
                // The host lines the guest's next line needs come first.
                while let Some(host) = end_line(&cursor) {
                    cursor.push(&host).unwrap();
                }
                cursor.push(line).unwrap();
            }
        }
        // Before the guest's delivery of `#stream-1`, only `#stream-1`'s lines are done.
        while let Some(host) = end_line(&cursor) {
            assert_eq!(host.side, Side::Host("#stream-1".into()));
            cursor.push(&host).unwrap();
        }
        assert!(
            cursor
                .next_of(&Side::Host("#future-1".into()))
                .is_some_and(|l| matches!(l.event, Event::HostRead(_)))
        );
    }

    #[test]
    fn a_drop_waits_for_both_borrows_in_either_return_order() {
        let lines = parse(
            r##"{"side":{"Host":"#t"},"effects":[{"Bind":"#x"}],"ExportRet":{"ret":"#x"}}
{"side":{"Guest":"#u"},"effects":[{"Borrow":"#x"}],"Export":{"method":"a","args":["#borrow-x"]}}
{"side":{"Guest":"#v"},"effects":[{"Borrow":"#x"}],"Export":{"method":"b","args":["#borrow-x"]}}
{"side":{"Host":"#u"},"ExportRet":{"ret":null}}
{"side":{"Host":"#v"},"ExportRet":{"ret":null}}
{"side":{"Guest":"#w"},"HostDrop":"#x"}
"##,
        );
        let mut cursor = Cursor::new(lines.clone());
        for i in [0, 1, 2, 4] {
            cursor.push(&lines[i]).unwrap();
        }
        assert_eq!(cursor.pending(), Some(&lines[3]));
        cursor.push(&lines[3]).unwrap();
        cursor.push(&lines[5]).unwrap();
        cursor.finish().unwrap();
    }

    #[test]
    fn a_drop_only_waits_for_the_resource_it_uses() {
        let lines = parse(
            r##"{"side":{"Guest":"#t"},"Export":{"method":"a","args":[]}}
{"side":{"Guest":"#u"},"Export":{"method":"b","args":[]}}
{"side":{"Host":"#t"},"effects":[{"Bind":"#x"}],"ExportRet":{"ret":"#x"}}
{"side":{"Host":"#u"},"effects":[{"Bind":"#y"}],"ExportRet":{"ret":"#y"}}
{"side":{"Guest":"#v"},"HostDrop":"#x"}
"##,
        );
        assert_eq!(predecessors(&lines)[4], [1, 2]);
        let mut cursor = Cursor::new(lines.clone());
        for i in [0, 1, 2, 4, 3] {
            cursor.push(&lines[i]).unwrap();
        }
        cursor.finish().unwrap();
    }

    #[test]
    fn a_host_drop_waits_for_the_return_before_it() {
        let lines = parse(
            r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.make","args":[]}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"effects":[{"Bind":"#x-1"}],"ExportRet":{"ret":"#x-1"}}
{"side":{"Guest":"#task-2"},"HostDrop":"#x-1"}
"##,
        );
        let mut cursor = Cursor::new(lines.clone());
        cursor.push(&lines[0]).unwrap();
        cursor.push(&lines[1]).unwrap();
        // The drop is the guest's next line, but the host has its resource only once the
        // export returned: `pending` gives the return, for the exports proxy to report.
        assert_eq!(cursor.next(), Some(&lines[3]));
        assert_eq!(cursor.pending(), Some(&lines[2]));
        assert!(cursor.push(&lines[3]).unwrap_err().contains("before it"));
        cursor.push(&lines[2]).unwrap();
        assert_eq!(cursor.pending(), None);
        cursor.push(&lines[3]).unwrap();
        cursor.finish().unwrap();
    }

    #[test]
    fn an_end_the_return_hands_over_waits_for_it() {
        let lines = parse(
            r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.produce","args":[]}}
{"side":{"Guest":"#task-1"},"Write":{"end":"@0:2","len":6,"result":"Blocked"}}
{"side":{"Host":"#task-1"},"effects":[{"Readable":"#stream-1"}],"ExportRet":{"ret":"#stream-1"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Guest":"#task-1"},"effects":[{"Readable":"#stream-1"}],"WaitableSetWaitRet":{"source":"@0:2","event":{"StreamWrite":{"count":6,"result":"Completed"}}}}
"##,
        );
        let mut cursor = Cursor::new(lines.clone());
        cursor.push(&lines[0]).unwrap();
        cursor.push(&lines[1]).unwrap();
        // The wait follows from the host's read, which follows from the return that gave the
        // host its end: the replay waits for the exports proxy to report the return first.
        assert_eq!(cursor.pending(), Some(&lines[2]));
        assert!(cursor.push(&lines[3]).unwrap_err().contains("before it"));
        cursor.push(&lines[2]).unwrap();
        assert_eq!(cursor.pending(), Some(&lines[3]));
        cursor.push(&lines[3]).unwrap();
        cursor.push(&lines[4]).unwrap();
        cursor.finish().unwrap();
    }

    #[test]
    fn a_returned_end_waits_for_handoff_after_the_last_guest_line() {
        let lines = parse(
            r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.open","args":[]}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"effects":[{"Readable":"#stream-1"}],"ExportRet":{"ret":"#stream-1"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":0}}
{"side":{"Host":"#stream-1"},"HostDone":{"count":0,"items":"[]","result":"Dropped"}}
{"side":{"Host":"#stream-1"},"HostReadableDrop":null}
"##,
        );
        let mut cursor = Cursor::new(lines.clone());
        cursor.push(&lines[0]).unwrap();
        cursor.push(&lines[1]).unwrap();
        assert_eq!(cursor.next(), None);
        // The proxy creates the reader mock when it checks the export result.
        for line in &lines[2..] {
            assert_eq!(cursor.pending(), Some(line));
            cursor.push(line).unwrap();
        }
        cursor.finish().unwrap();
    }

    #[test]
    fn an_unrelated_return_does_not_delay_a_final_drop() {
        let lines = parse(
            r##"{"side":{"Guest":"#task-1"},"Export":{"method":"m.take","args":["#stream-1"]}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"1"}}
{"side":{"Host":"#stream-1"},"HostWritableDrop":null}
"##,
        );
        let mut cursor = Cursor::new(lines.clone());
        cursor.push(&lines[0]).unwrap();
        cursor.push(&lines[1]).unwrap();
        assert_eq!(cursor.pending(), Some(&lines[3]));
        cursor.push(&lines[3]).unwrap();
        assert_eq!(cursor.pending(), None);
        cursor.push(&lines[2]).unwrap();
        cursor.finish().unwrap();
    }

    #[test]
    fn a_delivery_before_what_it_follows_from_fails() {
        let lines = trace();
        let mut swapped = lines.clone();
        let delivery = find(&swapped, "\"StreamWrite\"");
        let done = find(&swapped, "\"HostDone\":{\"count\":33");
        let line = swapped.remove(delivery);
        swapped.insert(done, line);
        let mut cursor = Cursor::new(swapped);
        let mut err = None;
        for line in &lines {
            if let Err(e) = cursor.push(line) {
                err = Some(e);
                break;
            }
        }
        let err = err.expect("the swapped trace replays");
        assert!(
            err.contains("before it") || err.contains("but the run has"),
            "{err}"
        );
    }
}
