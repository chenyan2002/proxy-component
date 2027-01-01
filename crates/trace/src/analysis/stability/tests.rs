use crate::{Dependencies, analyze, parse, predecessors};

// Query reachability, since the builder omits transitive conflicts.
fn ordered(graph: &[Dependencies], a: usize, b: usize) -> bool {
    let mut reached = vec![false; graph.len()];
    reached[a] = true;
    for i in a + 1..=b {
        reached[i] = graph[i].stable().any(|p| reached[p]);
    }
    reached[b]
}

#[test]
fn causal_edges_are_unchanged_and_never_duplicated() {
    for sample in [
        include_str!("../../../samples/http.trace"),
        include_str!("../../../samples/resources.trace"),
        include_str!("../../../samples/streams.trace"),
        include_str!("../../../samples/sync.trace"),
        include_str!("../../../samples/cancel.trace"),
        include_str!("../../../samples/shapes.trace"),
        include_str!("../../../samples/sets.trace"),
    ] {
        let lines = parse(sample);
        let graph = analyze(&lines);
        assert_eq!(graph.len(), lines.len());
        for (i, (row, expected)) in graph.iter().zip(predecessors(&lines)).enumerate() {
            assert_eq!(row.causal, expected);
            let mut seen = std::collections::HashSet::new();
            assert!(row.stable().all(|j| j < i && seen.insert(j)));
        }
    }
}

const CLOSED: &str = r##"{"side":{"Guest":"#t"},"effects":[{"Writable":"#p"}],"Export":{"method":"f","args":["#p"]}}
{"side":{"Guest":"#t"},"set":"#s","WaitableSetNew":null}
{"side":{"Guest":"#t"},"GuestReadableDrop":"#p"}
{"side":{"Guest":"#t"},"set":"#s","WaitableSetPoll":null}
{"side":{"Host":"#p"},"HostWrite":{"items":"[1]"}}
{"side":{"Host":"#p"},"HostDone":{"count":0,"items":null,"result":"Dropped"}}
{"side":{"Host":"#p"},"HostWritableDrop":null}
"##;

#[test]
fn a_closed_peer_cannot_observe_a_local_copy() {
    let graph = analyze(&parse(CLOSED));
    for i in 4..7 {
        assert!(ordered(&graph, 2, i));
        assert!(!ordered(&graph, 3, i));
    }
    assert!(ordered(&graph, 4, 6));
    for extra in [
        r##"{"side":{"Guest":"#t"},"Call":{"subtask":"#s","method":"get","args":[]}}
{"side":{"Guest":"#t"},"Ret":{"subtask":"#s","ret":null}}"##,
        r##"{"side":{"Guest":"#t"},"set":"#s","WaitableSetWaitStart":null}"##,
        r##"{"side":{"Guest":"#u"},"Export":{"method":"f","args":[]}}"##,
    ] {
        let mut lines = parse(CLOSED);
        lines.splice(4..4, parse(extra));
        let graph = analyze(&lines);
        assert!(ordered(&graph, 3, lines.len() - 3));
    }
}

#[test]
fn only_an_idle_drop_with_a_closed_peer_can_cross_a_wait() {
    let wait = r##"{"side":{"Guest":"#t"},"set":"#s","WaitableSetWaitStart":null}
{"side":{"Guest":"#t"},"set":"#s","WaitableSetWaitRet":{"source":"#c","event":{"Subtask":{"ret":"7"}}}}"##;
    let mut lines = parse(CLOSED);
    // Put the drop inside the wait, after collecting the discarded write.
    let mut pair = parse(wait).into_iter();
    lines.insert(6, pair.next().unwrap());
    lines.push(pair.next().unwrap());
    let graph = analyze(&lines);
    assert!(ordered(&graph, 5, 6)); // HostDone stays before wait entry.
    assert!(ordered(&graph, 5, 7)); // The drop still follows HostDone.
    assert!(!ordered(&graph, 6, 7));
    assert!(!ordered(&graph, 7, 8));

    // Even a single candidate does not identify the closed reader.
    let mut raw = lines.clone();
    raw[2].event = crate::Event::GuestReadableDrop("@0:1".into());
    raw[2].effects = vec![crate::Effect::Writable("#p".into())];
    let graph = analyze(&raw);
    assert!(ordered(&graph, 6, 7));
    assert!(ordered(&graph, 7, 8));

    lines.remove(5); // The host write is still pending.
    let graph = analyze(&lines);
    assert!(ordered(&graph, 5, 6));
    assert!(ordered(&graph, 6, 7));
}

#[test]
fn ambiguous_or_incomplete_evidence_keeps_the_poll_before_the_write() {
    for modified in [
        CLOSED.replace("[1]", "[#handle]"),
        CLOSED.replace("Dropped", "Cancelled"),
        CLOSED.replace("\"count\":0", "\"count\":1"),
        CLOSED.lines().take(5).collect::<Vec<_>>().join("\n"),
    ] {
        assert!(ordered(&analyze(&parse(&modified)), 3, 4));
    }
    for effects in [
        vec![],
        vec![crate::Effect::Writable("#p".into())],
        vec![
            crate::Effect::Writable("#p".into()),
            crate::Effect::Writable("#other".into()),
        ],
    ] {
        let mut lines = parse(CLOSED);
        lines[2].event = crate::Event::GuestReadableDrop("@0:1".into());
        lines[2].effects = effects;
        let graph = analyze(&lines);
        assert!(!graph[4].causal.contains(&3));
        assert!(ordered(&graph, 3, 4));
    }
}

#[test]
fn closing_during_a_copy_does_not_make_its_start_local() {
    let mut lines = parse(CLOSED);
    lines.swap(2, 4);
    assert!(ordered(&analyze(&lines), 2, 3));
}

const READS: &str = r##"{"side":{"Guest":"#t"},"effects":[{"Readable":"#a"},{"Readable":"#b"}],"Call":{"subtask":"#s","method":"get","args":["#a","#b"]}}
{"side":{"Host":"#a"},"HostRead":{"capacity":1}}
{"side":{"Host":"#b"},"HostRead":{"capacity":1}}
{"side":{"Guest":"#t"},"Ret":{"subtask":"#s","ret":null}}
{"side":{"Guest":"#t"},"Write":{"end":"#a","len":1,"result":{"Copied":{"count":1,"result":"Completed"}}}}
{"side":{"Guest":"#t"},"Write":{"end":"#b","len":1,"result":{"Copied":{"count":1,"result":"Completed"}}}}
{"side":{"Host":"#a"},"HostDone":{"items":"[1]","count":1,"result":"Completed"}}
{"side":{"Host":"#b"},"HostDone":{"items":"[1]","count":1,"result":"Completed"}}
{"side":{"Host":"#a"},"HostReadableDrop":null}
{"side":{"Host":"#b"},"HostReadableDrop":null}
"##;

#[test]
fn parked_reads_and_final_closes_commute_but_completions_do_not() {
    let graph = analyze(&parse(READS));
    assert!(!ordered(&graph, 1, 2));
    assert!(ordered(&graph, 1, 3));
    assert!(ordered(&graph, 6, 7));
    assert!(!ordered(&graph, 8, 9));
    for candidates in [
        "[]",
        r##"[{"Readable":"#a"}]"##,
        r##"[{"Readable":"#other"}]"##,
    ] {
        let earlier = format!(
            r##"{{"side":{{"Guest":"#t"}},"effects":{candidates},"Write":{{"end":"@0:1","len":1,"result":"Blocked"}}}}
{READS}"##
        );
        let graph = analyze(&parse(&earlier));
        assert!(ordered(&graph, 2, 3));
        assert!(ordered(&graph, 9, 10));
    }
}

#[test]
fn only_an_empty_set_miss_can_pass_a_proven_park() {
    let mut lines = parse(READS);
    lines.splice(
        0..0,
        parse(r##"{"side":{"Guest":"#t"},"set":"#s","WaitableSetNew":null}"##),
    );
    let poll = parse(r##"{"side":{"Guest":"#t"},"set":"#s","WaitableSetPoll":null}"##);
    lines.splice(3..3, poll);
    assert!(!ordered(&analyze(&lines), 2, 3));
    lines.splice(
        1..1,
        parse(r##"{"side":{"Guest":"#t"},"set":"#s","WaitableJoin":"@0:1"}"##),
    );
    assert!(ordered(&analyze(&lines), 3, 4));
}

#[test]
fn the_first_write_starts_at_entry_for_a_synchronous_copy() {
    let mut lines = parse(READS);
    let start = parse(r##"{"side":{"Guest":"#t"},"WriteStart":{"end":"#a","len":1}}"##);
    lines.splice(4..4, start);
    let graph = analyze(&lines);
    assert!(!ordered(&graph, 1, 2));
    assert!(ordered(&graph, 1, 4));
    assert!(!ordered(&graph, 9, 10));

    // An explicit start also locates a writer on another thread.
    for i in [4, 5] {
        lines[i].side = crate::Side::Guest("#other".into());
    }
    assert!(!ordered(&analyze(&lines), 1, 2));

    // If the writer was already waiting the same read could wake it.
    let start = lines.remove(4);
    lines.insert(1, start);
    assert!(ordered(&analyze(&lines), 2, 3));
}

#[test]
fn local_work_cannot_cross_synchronous_copy_return() {
    let mut lines = parse(CLOSED);
    lines.splice(4..4, parse(r##"{"side":{"Guest":"#t"},"ReadStart":{"end":"#q","len":1}}
{"side":{"Guest":"#t"},"Read":{"end":"#q","len":1,"result":{"Copied":{"count":1,"result":"Completed"}}}}"##));
    assert!(ordered(&analyze(&lines), 5, 6));
}

#[test]
fn only_leading_reads_with_a_known_writer_can_park() {
    let mut lines = parse(READS);
    // These reads no longer start in the import.
    let ret = lines.remove(3);
    lines.insert(1, ret);
    assert!(ordered(&analyze(&lines), 2, 3));
    let other_thread = READS.replace(
        r##""Guest":"#t"},"Write""##,
        r##""Guest":"#other"},"Write""##,
    );
    assert!(ordered(&analyze(&parse(&other_thread)), 1, 2));
}

#[test]
fn a_new_handoff_invalidates_the_old_close() {
    let mut lines = parse(CLOSED);
    lines.splice(3..3, parse(r##"{"side":{"Guest":"#t"},"effects":[{"Writable":"#p"}],"Ret":{"subtask":"#s","ret":"#p"}}"##));
    let graph = analyze(&lines);
    assert!(ordered(&graph, 4, 5));
}

#[test]
fn a_pending_wait_or_task_keeps_final_closes_ordered() {
    for line in [
        r##"{"side":{"Guest":"#t"},"ThreadYieldStart":null}"##,
        r##"{"side":{"Guest":"#t"},"SubtaskCancelStart":"#s2"}"##,
        r##"{"side":{"Guest":"#t"},"TaskReturn":null}"##,
        r##"{"side":{"Guest":"#t"},"ReadStart":{"end":"@0:9","len":null}}"##,
        r##"{"side":{"Guest":"#t"},"WriteStart":{"end":"#c","len":2}}"##,
        r##"{"side":{"Guest":"#t"},"set":"#s","CallbackCode":"Wait"}"##,
        r##"{"side":{"Guest":"#t"},"set":"#s","WaitableSetWaitStart":null}"##,
        r##"{"side":{"Host":"#a"},"HostWrite":{"items":"[1]"}}"##,
    ] {
        let mut lines = parse(READS);
        lines.splice(8..8, parse(line));
        assert!(ordered(&analyze(&lines), 9, 10));
    }
}

#[test]
fn local_work_stays_inside_a_yield_or_cancel() {
    for interval in [
        r##"{"side":{"Guest":"#t"},"ThreadYieldStart":null}
{"side":{"Guest":"#t"},"ThreadYield":null}"##,
        r##"{"side":{"Guest":"#t"},"SubtaskCancelStart":"#s"}
{"side":{"Guest":"#t"},"SubtaskCancel":{"subtask":"#s","result":"CancelledBeforeReturned"}}"##,
    ] {
        let mut lines = parse(CLOSED);
        let mut pair = parse(interval).into_iter();
        lines.insert(4, pair.next().unwrap());
        lines.push(pair.next().unwrap());
        let graph = analyze(&lines);
        assert!(ordered(&graph, 4, 5));
        assert!(ordered(&graph, 7, 8));
    }
}

#[test]
fn final_closes_wait_for_resumption_and_cancellation_delivery() {
    let mut lines = parse(READS);
    lines.splice(
        8..8,
        parse(
            r##"{"side":{"Guest":"#t"},"SubtaskCancelStart":"#s2"}
{"side":{"Guest":"#t"},"SubtaskCancel":{"subtask":"#s2","result":"Blocked"}}
{"side":{"Guest":"#t"},"ThreadYieldStart":null}
{"side":{"Guest":"#t"},"ThreadYield":null}"##,
        ),
    );
    assert!(ordered(&analyze(&lines), 12, 13));
    lines.splice(
        12..12,
        parse(
            r##"{"side":{"Guest":"#t"},"Callback":{"source":"#s2","event":"SubtaskCancelled"}}"##,
        ),
    );
    assert!(!ordered(&analyze(&lines), 13, 14));
}

#[test]
fn a_known_closed_writer_allows_an_empty_read_to_move() {
    let lines = parse(
        r##"{"side":{"Guest":"#t"},"GuestWritableDrop":"#p"}
{"side":{"Guest":"#t"},"Callback":null}
{"side":{"Host":"#p"},"HostRead":{"capacity":1}}
{"side":{"Host":"#p"},"HostDone":{"count":0,"items":"[]","result":"Dropped"}}
{"side":{"Host":"#p"},"HostReadableDrop":null}"##,
    );
    let graph = analyze(&lines);
    assert!(ordered(&graph, 0, 2));
    assert!(!ordered(&graph, 1, 4));
}

#[test]
fn http_requires_an_identified_drop_before_moving_the_discarded_future() {
    let mut lines = parse(include_str!("../../../samples/http.trace"));
    let close = lines
        .iter()
        .position(|l| matches!(l.event, crate::Event::GuestReadableDrop(_)))
        .unwrap();
    let start = lines
        .iter()
        .position(|l| l.host_object() == Some("#future-2"))
        .unwrap();
    let next = lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, l)| matches!(l.event, crate::Event::Export(_)))
        .unwrap()
        .0;
    let raw = analyze(&lines);
    assert!(ordered(&raw, close + 1, start));
    // Supply identity explicitly as a resolving recorder would. A single
    // candidate in the original recording cannot establish this.
    lines[close].event = crate::Event::GuestReadableDrop("#future-2".into());
    let resolved = analyze(&lines);
    for i in start..=start + 2 {
        assert!(ordered(&resolved, close, i));
        assert!(!ordered(&resolved, close + 1, i));
        assert!(ordered(&resolved, i, next));
    }
    assert!(ordered(&resolved, start, start + 2));
}
