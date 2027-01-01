use crate::CopyResult::{Cancelled, Completed, Dropped};
use crate::CopyReturn::{Blocked, Copied};
use crate::Effect::{Bind, Move, Readable, Writable};
use crate::*;

// Check reachability because the graph omits transitive edges.
fn ordered(graph: &[Dependencies], a: usize, b: usize) -> bool {
    assert!(a < b);
    let mut reached = vec![false; b + 1];
    reached[a] = true;
    for i in a + 1..=b {
        reached[i] = graph[i].stable().any(|p| reached[p]);
    }
    reached[b]
}

enum Relation {
    Before(usize, usize),
    Unordered(usize, usize),
}
use Relation::*;

#[track_caller]
fn check(lines: &[Line], relations: &[Relation]) {
    let graph = analyze(lines);
    for relation in relations {
        let (a, b, expected) = match *relation {
            Before(a, b) => (a, b, true),
            Unordered(a, b) => (a, b, false),
        };
        assert_eq!(
            ordered(&graph, a, b),
            expected,
            "{a} → {b} in\n{}",
            print(lines)
        );
    }
}

// Replace one line at a time to check which evidence the relaxation needs.
#[track_caller]
fn require_order_with(
    lines: &[Line],
    (a, b): (usize, usize),
    changes: impl IntoIterator<Item = (usize, Line)>,
) {
    for (index, replacement) in changes {
        let mut changed = lines.to_vec();
        changed[index] = replacement;
        check(&changed, &[Before(a, b)]);
    }
}

fn guest(event: Event) -> Line {
    Line::guest("#t", event)
}

fn on_set(event: Event) -> Line {
    let mut line = guest(event);
    line.set = Some("#s".into());
    line
}

fn effect(mut line: Line, effect: Effect) -> Line {
    line.effects.push(effect);
    line
}

fn host_read(pair: &str, capacity: u32) -> Line {
    Line::host(pair, Event::HostRead(HostRead { capacity }))
}

fn host_write(pair: &str, items: &str) -> Line {
    let items = items.into();
    Line::host(pair, Event::HostWrite(HostWrite { items }))
}

fn host_done(pair: &str, count: u32, items: Option<&str>, result: CopyResult) -> Line {
    let items = items.map(String::from);
    let done = HostDone {
        count,
        items,
        result,
    };
    Line::host(pair, Event::HostDone(done))
}

fn copy(end: &str, len: Option<u32>, result: CopyReturn) -> GuestCopy {
    let end = end.into();
    GuestCopy { end, len, result }
}

fn start(end: &str, len: Option<u32>) -> GuestCopyStart {
    let end = end.into();
    GuestCopyStart { end, len }
}

fn copied(count: u32, result: CopyResult) -> CopyReturn {
    Copied(StreamCopy { count, result })
}

fn call(subtask: &str, method: &str, readers: &[&str]) -> Line {
    let args: Vec<String> = readers.iter().map(|s| s.to_string()).collect();
    Line {
        effects: args.iter().cloned().map(Readable).collect(),
        ..guest(Event::Call(Call {
            subtask: subtask.into(),
            method: Some(method.into()),
            args,
        }))
    }
}

fn ret(subtask: &str, value: Option<&str>) -> Line {
    guest(Event::Ret(Ret {
        subtask: subtask.into(),
        ret: value.map(String::from),
    }))
}

fn ready(source: &str, event: WaitableEvent) -> Ready {
    let source = source.into();
    Ready { source, event }
}

fn wait() -> Line {
    on_set(Event::CallbackCode(CallbackCode::Wait))
}

fn poll() -> Line {
    on_set(Event::WaitableSetPoll(None))
}

fn closed() -> Vec<Line> {
    vec![
        effect(
            guest(Event::Export(ExportCall {
                method: "f".into(),
                args: vec!["#p".into()],
            })),
            Writable("#p".into()),
        ),
        on_set(Event::WaitableSetNew),
        guest(Event::GuestReadableDrop("#p".into())),
        poll(),
        host_write("#p", "[1]"),
        host_done("#p", 0, None, Dropped),
        Line::host("#p", Event::HostWritableDrop),
    ]
}

#[test]
fn a_closed_peer_cannot_observe_a_local_copy() {
    let mut lines = closed();
    let graph = analyze(&lines);
    for i in 4..7 {
        assert!(ordered(&graph, 2, i));
        assert!(!ordered(&graph, 3, i));
    }
    assert!(ordered(&graph, 4, 6));
    require_order_with(
        &lines,
        (3, 4),
        [
            (4, host_write("#p", "[#handle]")),
            (5, host_done("#p", 0, None, Cancelled)),
            (5, host_done("#p", 1, None, Dropped)),
        ],
    );
    check(&lines[..5], &[Before(3, 4)]);

    // A later handoff invalidates the old close.
    lines.insert(3, effect(ret("#s", Some("#p")), Writable("#p".into())));
    check(&lines, &[Before(4, 5)]);
}

#[test]
fn candidates_cannot_identify_the_closed_reader() {
    for effects in [
        vec![],
        vec![Writable("#p".into())],
        vec![Writable("#p".into()), Writable("#other".into())],
    ] {
        let mut lines = closed();
        lines[2] = Line {
            effects,
            ..guest(Event::GuestReadableDrop("@0:1".into()))
        };
        let graph = analyze(&lines);
        assert!(!graph[4].causal.contains(&3));
        assert!(ordered(&graph, 3, 4));
    }
}

#[test]
fn driver_boundaries_constrain_even_local_copies() {
    for boundary in [
        vec![call("#s", "get", &[]), ret("#s", None)],
        vec![on_set(Event::WaitableSetWaitStart)],
        vec![Line::guest(
            "#u",
            Event::Export(ExportCall {
                method: "f".into(),
                args: vec![],
            }),
        )],
        vec![
            guest(Event::ReadStart(start("#q", Some(1)))),
            guest(Event::Read(copy("#q", Some(1), copied(1, Completed)))),
        ],
    ] {
        let mut lines = closed();
        lines.splice(4..4, boundary);
        let start = lines.len() - 3;
        let graph = analyze(&lines);
        for i in 3..start {
            assert!(ordered(&graph, i, start));
        }
    }

    for (enter, resume) in [
        (guest(Event::ThreadYieldStart), guest(Event::ThreadYield)),
        (
            guest(Event::SubtaskCancelStart("#s".into())),
            guest(Event::SubtaskCancel(SubtaskCancel {
                subtask: "#s".into(),
                result: CancelReturn::CancelledBeforeReturned,
            })),
        ),
    ] {
        let mut lines = closed();
        lines.insert(4, enter);
        lines.push(resume);
        // The copy stays inside the interval. The idle drop may follow it.
        check(&lines, &[Before(4, 5), Before(6, 8), Unordered(7, 8)]);
    }
}

#[test]
fn an_idle_drop_can_cross_a_wait_or_import() {
    let mut wait = closed();
    wait.insert(6, on_set(Event::WaitableSetWaitStart));
    wait.push(on_set(Event::WaitableSetWaitRet(ready(
        "#c",
        WaitableEvent::Subtask(Returned {
            ret: Some("7".into()),
        }),
    ))));
    let mut import = closed();
    import.insert(6, call("#c", "get", &[]));
    import.push(ret("#c", Some("7")));

    // HostDone precedes entry and the drop. The drop can cross either boundary.
    for lines in [&wait, &import] {
        check(
            lines,
            &[Before(5, 6), Before(5, 7), Unordered(6, 7), Unordered(7, 8)],
        );
    }

    // Even without exact identity, HostDone proves closure by the drop.
    let mut raw = wait.clone();
    raw[2] = effect(
        guest(Event::GuestReadableDrop("@0:1".into())),
        Writable("#p".into()),
    );
    check(
        &raw,
        &[Before(3, 4), Before(5, 7), Unordered(6, 7), Unordered(7, 8)],
    );

    wait.remove(5); // Still writing.
    import.remove(2); // Live peer.
    import[4] = host_done("#p", 1, None, Completed);
    for lines in [&wait, &import] {
        check(lines, &[Before(5, 6), Before(6, 7)]);
    }
}

#[test]
fn closing_during_a_copy_can_free_its_completion_but_not_its_start() {
    let mut lines = closed();
    lines.swap(2, 4);
    lines.insert(5, poll());
    check(&lines, &[Before(2, 3), Before(4, 6), Unordered(5, 6)]);
    lines[4] = effect(
        guest(Event::GuestReadableDrop("@0:1".into())),
        Writable("#p".into()),
    );
    check(&lines, &[Before(5, 6)]);
}

#[test]
fn a_stream_close_preserves_the_count_already_transferred() {
    let lines = [
        host_read("#p", 2),
        guest(Event::Write(copy("#p", Some(1), copied(1, Completed)))),
        guest(Event::GuestWritableDrop("#p".into())),
        guest(Event::CallbackCode(CallbackCode::Exit)),
        host_done("#p", 1, Some("[7]"), Dropped),
    ];
    check(&lines, &[Before(2, 4), Unordered(3, 4)]);
    require_order_with(
        &lines,
        (3, 4),
        [
            (2, guest(Event::GuestWritableDrop("@0:1".into()))),
            (4, host_done("#p", 1, Some("[#x]"), Dropped)),
            (4, host_done("#p", 1, Some("[]"), Dropped)),
            (4, effect(lines[4].clone(), Bind("#x".into()))),
            (4, host_done("#p", 1, Some("[7]"), Cancelled)),
            (4, host_done("#p", 1, Some("[7]"), Completed)),
        ],
    );
}

#[test]
fn an_empty_dropped_read_proves_closure_only_for_the_following_drop() {
    let lines = [
        host_read("#p", 8),
        host_done("#p", 0, Some("[]"), Dropped),
        guest(Event::Callback(None)),
        Line::host("#p", Event::HostReadableDrop),
    ];
    check(&lines, &[Before(1, 2), Before(1, 3), Unordered(2, 3)]);
    require_order_with(
        &lines,
        (2, 3),
        [
            (1, host_done("#p", 0, Some("[]"), Cancelled)),
            (1, host_done("#p", 0, Some("[]"), Completed)),
            (1, host_done("#p", 0, Some("[1]"), Dropped)),
            (1, host_done("#p", 1, Some("[1]"), Dropped)),
        ],
    );
    for event in [host_read("#p", 1), call("#s", "send", &["#p"])] {
        let mut changed = lines.to_vec();
        changed.insert(2, event);
        check(&changed, &[Before(3, 4)]);
    }
}

#[test]
fn a_known_closed_writer_allows_an_empty_read_to_move() {
    let lines = [
        guest(Event::GuestWritableDrop("#p".into())),
        guest(Event::Callback(None)),
        host_read("#p", 1),
        host_done("#p", 0, Some("[]"), Dropped),
        Line::host("#p", Event::HostReadableDrop),
    ];
    check(&lines, &[Before(0, 2), Unordered(1, 4)]);
}

fn initial_reads() -> Vec<Line> {
    vec![
        call("#s", "get", &["#a", "#b"]),
        host_read("#a", 1),
        host_read("#b", 1),
        ret("#s", None),
        guest(Event::Write(copy("#a", Some(1), copied(1, Completed)))),
        guest(Event::Write(copy("#b", Some(1), copied(1, Completed)))),
        host_done("#a", 1, Some("[1]"), Completed),
        host_done("#b", 1, Some("[1]"), Completed),
        Line::host("#a", Event::HostReadableDrop),
        Line::host("#b", Event::HostReadableDrop),
    ]
}

#[test]
fn parked_reads_and_final_closes_commute_but_completions_do_not() {
    check(
        &initial_reads(),
        &[Before(1, 3), Before(6, 7), Unordered(1, 2), Unordered(8, 9)],
    );
    for effects in [
        vec![],
        vec![Readable("#a".into())],
        vec![Readable("#other".into())],
    ] {
        let mut lines = initial_reads();
        let mut earlier = guest(Event::Write(copy("@0:1", Some(1), Blocked)));
        earlier.effects = effects;
        lines.insert(0, earlier);
        check(&lines, &[Before(2, 3), Before(9, 10)]);
    }
}

#[test]
fn only_an_empty_set_miss_can_pass_a_proven_park() {
    let mut lines = initial_reads();
    lines.insert(0, on_set(Event::WaitableSetNew));
    lines.insert(3, poll());
    check(&lines, &[Unordered(2, 3)]);
    lines.insert(1, on_set(Event::WaitableJoin("@0:1".into())));
    check(&lines, &[Before(3, 4)]);
}

#[test]
fn initial_reads_require_a_known_writer_after_the_read() {
    let mut late = initial_reads();
    late[1..=3].rotate_right(1); // Return before the reads.
    check(&late, &[Before(2, 3)]);

    let mut lines = initial_reads();
    for line in &mut lines[4..=5] {
        line.side = Side::Guest("#other".into());
    }
    check(&lines, &[Before(1, 2)]);

    // Explicit entry locates the writer even on another thread.
    let mut lines = initial_reads();
    lines.insert(4, guest(Event::WriteStart(start("#a", Some(1)))));
    check(&lines, &[Before(1, 4), Unordered(1, 2), Unordered(9, 10)]);
    for line in &mut lines[4..=5] {
        line.side = Side::Guest("#other".into());
    }
    check(&lines, &[Unordered(1, 2)]);
    lines[1..=4].rotate_right(1); // The writer was already waiting.
    check(&lines, &[Before(2, 3)]);
}

#[test]
fn final_closes_wait_for_outstanding_work() {
    let cancel = guest(Event::SubtaskCancelStart("#s2".into()));
    for pending in [
        guest(Event::ThreadYieldStart),
        cancel.clone(),
        guest(Event::TaskReturn),
        guest(Event::ReadStart(start("@0:9", None))),
        guest(Event::WriteStart(start("#c", Some(2)))),
        wait(),
        on_set(Event::WaitableSetWaitStart),
        host_write("#a", "[1]"),
    ] {
        let mut lines = initial_reads();
        lines.insert(8, pending);
        check(&lines, &[Before(9, 10)]);
    }

    let mut lines = initial_reads();
    lines.splice(
        8..8,
        [
            cancel,
            guest(Event::SubtaskCancel(SubtaskCancel {
                subtask: "#s2".into(),
                result: CancelReturn::Blocked,
            })),
            guest(Event::ThreadYieldStart),
            guest(Event::ThreadYield),
        ],
    );
    check(&lines, &[Before(12, 13)]);
    let event = ready("#s2", WaitableEvent::SubtaskCancelled);
    lines.insert(12, guest(Event::Callback(Some(event))));
    check(&lines, &[Unordered(13, 14)]);
}

fn future_write(pair: &str, len: Option<u32>, result: CopyResult) -> Vec<Line> {
    let delivery = ready(pair, WaitableEvent::FutureWrite(result));
    vec![
        guest(Event::Write(copy(pair, len, Blocked))),
        call("#c", "send", &[pair]),
        host_read(pair, 1),
        host_done(pair, 1, Some("[7]"), result),
        Line::host(pair, Event::HostReadableDrop),
        poll(),
        guest(Event::Callback(Some(delivery))),
    ]
}

#[test]
fn a_transferred_future_can_close_across_an_unrelated_poll() {
    let lines = future_write("#p", None, Completed);
    // Only the drop may cross the poll. Pair order protects delivery.
    check(
        &lines,
        &[Before(3, 4), Before(3, 5), Before(4, 6), Unordered(4, 5)],
    );

    // The other direction with synchronous entry.
    let lines = [
        guest(Event::ReadStart(start("#p", None))),
        host_write("#p", "[7]"),
        host_done("#p", 1, None, Completed),
        Line::guest("#u", Event::Callback(None)),
        Line::host("#p", Event::HostWritableDrop),
        guest(Event::Read(copy("#p", None, copied(0, Completed)))),
    ];
    check(&lines, &[Before(4, 5), Unordered(3, 4)]);
}

#[test]
fn a_single_item_alone_does_not_prove_future_completion() {
    let mut lines = future_write("#p", None, Completed);
    require_order_with(
        &lines,
        (4, 5),
        [
            (0, guest(Event::Write(copy("@0:1", None, Blocked)))),
            (0, guest(Event::Read(copy("#p", None, Blocked)))),
            (3, host_done("#p", 0, Some("[7]"), Completed)),
            (3, host_done("#p", 1, Some("[#item]"), Completed)),
        ],
    );
    for variant in [
        future_write("#future-1", Some(1), Completed), // A stream despite its name.
        future_write("#p", None, Cancelled),
        future_write("#p", None, Dropped),
    ] {
        check(&variant, &[Before(4, 5)]);
    }
    lines.insert(4, lines[1].clone()); // A new handoff cannot inherit completion.
    check(&lines, &[Before(5, 6)]);
}

fn buffered() -> Vec<Line> {
    vec![
        guest(Event::Write(copy("#a", Some(3), Blocked))),
        guest(Event::Write(copy("#b", None, Blocked))),
        host_read("#a", 2),
        host_done("#a", 2, Some("[1,2]"), Completed),
        host_read("#a", 2),
        host_done("#a", 1, Some("[3]"), Completed),
        host_read("#a", 2),
        host_read("#b", 1),
        host_done("#b", 1, Some("[4]"), Completed),
    ]
}

#[test]
fn a_blocked_write_can_supply_several_reads_then_the_next_read_parks() {
    let mut lines = buffered();
    let graph = analyze(&lines);
    for i in 2..7 {
        assert!(ordered(&graph, i - 1, i));
        assert!(!ordered(&graph, i, 7));
        assert!(!ordered(&graph, i, 8));
    }
    assert!(ordered(&graph, 7, 8));

    // Interleave the starts. Each completion consumes its own buffer.
    lines[3..8].rotate_right(1);
    check(&lines, &[Before(3, 8), Unordered(2, 3), Unordered(3, 4)]);
}

#[test]
fn independent_reads_require_exact_blocked_writes_and_matching_plain_results() {
    require_order_with(
        &buffered(),
        (6, 7),
        [
            (0, guest(Event::Write(copy("@0:1", Some(3), Blocked)))),
            (0, guest(Event::Write(copy("#a", Some(0), Blocked)))),
            (0, guest(Event::WriteStart(start("#a", Some(3))))),
            (3, host_done("#a", 1, Some("[1,2]"), Completed)),
            (3, host_done("#a", 2, Some("[#x,#y]"), Completed)),
            (8, host_done("#b", 1, Some("[#x]"), Completed)),
        ],
    );
    for (result, effects) in [
        (Completed, vec![Bind("#x".into())]),
        (Cancelled, vec![]),
        (Dropped, vec![]),
    ] {
        let mut lines = buffered();
        for line in &mut lines {
            if let Event::HostDone(done) = &mut line.event {
                done.result = result;
                line.effects.clone_from(&effects);
            }
        }
        check(&lines, &[Before(6, 7)]);
    }
}

fn cancel_write(result: CopyReturn) -> Line {
    guest(Event::CancelWrite(GuestCancel {
        end: "#a".into(),
        result,
    }))
}

fn stream_write(pair: &str, count: u32, result: CopyResult) -> Ready {
    ready(
        pair,
        WaitableEvent::StreamWrite(StreamCopy { count, result }),
    )
}

#[test]
fn a_wait_or_cancellation_invalidates_the_buffer_proof() {
    let other = |event| Line {
        side: Side::Guest("#u".into()),
        ..on_set(event)
    };
    let waiting = other(Event::CallbackCode(CallbackCode::Wait));
    for event in [
        waiting.clone(),
        other(Event::WaitableSetWaitStart),
        cancel_write(Blocked),
        cancel_write(copied(0, Cancelled)),
        guest(Event::Callback(Some(stream_write("#a", 3, Completed)))),
    ] {
        let mut lines = buffered();
        lines.insert(2, event);
        check(&lines, &[Before(7, 8)]);
    }
    let mut lines = buffered();
    let resume = ready("#c", WaitableEvent::SubtaskCancelled);
    lines.insert(2, waiting);
    lines.insert(3, other(Event::Callback(Some(resume))));
    check(&lines, &[Unordered(8, 9)]);
}

#[test]
fn even_an_empty_poll_separates_buffered_reads() {
    let mut lines = buffered();
    lines.insert(2, on_set(Event::WaitableSetNew));
    lines.insert(5, poll());
    check(&lines, &[Before(4, 5), Before(5, 9), Unordered(6, 9)]);
}

fn delivery(stream: &str, future: &str, count: u32, result: CopyResult) -> [Line; 4] {
    let first = ready(future, WaitableEvent::FutureWrite(result));
    let second = stream_write(stream, count, result);
    [
        wait(),
        on_set(Event::Callback(Some(first))),
        wait(),
        on_set(Event::Callback(Some(second))),
    ]
}

#[test]
fn only_the_parked_read_can_cross_callbacks_until_its_writer_is_notified() {
    let mut lines = buffered();
    lines.extend(delivery("#a", "#b", 3, Completed));
    check(
        &lines,
        &[
            Before(5, 6),
            Before(5, 9),
            Before(5, 10),
            Before(5, 11),
            Before(6, 12),
            Unordered(6, 9),
            Unordered(6, 10),
            Unordered(6, 11),
        ],
    );

    // A stackful wait still requires the driver to suspend.
    let mut lines = buffered();
    lines.push(on_set(Event::WaitableSetWaitStart));
    lines.push(on_set(Event::WaitableSetWaitRet(stream_write(
        "#a", 3, Completed,
    ))));
    check(&lines, &[Before(6, 9)]);
}

#[test]
fn a_parked_read_needs_exact_full_delivery_without_cancellation() {
    let valid = delivery("#a", "#b", 3, Completed);
    for suffix in [
        &valid[..3],
        &delivery("@0:1", "#b", 3, Completed),
        &delivery("#a", "@0:2", 3, Completed),
        &delivery("#a", "#b", 2, Completed),
        &delivery("#a", "#b", 3, Cancelled),
        &delivery("#a", "#b", 3, Dropped),
    ] {
        let mut lines = buffered();
        lines.extend_from_slice(suffix);
        check(&lines, &[Before(6, 9)]);
    }
    let mut lines = buffered();
    lines.extend([guest(Event::Callback(None)), cancel_write(Blocked)]);
    lines.extend(valid);
    check(&lines, &[Before(6, 9)]);
}

fn cancel_read(end: &str, result: CopyReturn) -> Line {
    guest(Event::CancelRead(GuestCancel {
        end: end.into(),
        result,
    }))
}

fn stream_progress(end: &str, count: u32) -> Vec<Line> {
    vec![
        guest(Event::Read(copy(end, Some(4), Blocked))),
        host_write("#p", "[1,2]"),
        host_done("#p", count, None, Completed),
        guest(Event::ThreadYieldStart),
        Line::host("#p", Event::HostWritableDrop),
        guest(Event::ThreadYield),
        cancel_read(end, copied(count, Dropped)),
    ]
}

#[test]
fn a_drop_preserves_ready_stream_progress_until_delivery() {
    check(
        &stream_progress("#p", 2),
        &[Before(2, 4), Before(4, 6), Unordered(3, 4), Unordered(4, 5)],
    );

    // The callback reports cumulative progress across both host reads.
    let mut lines = buffered();
    lines.truncate(6);
    lines.push(Line::host("#a", Event::HostReadableDrop));
    lines.push(wait());
    lines.push(on_set(Event::Callback(Some(stream_write(
        "#a", 3, Dropped,
    )))));
    check(&lines, &[Before(5, 6), Before(6, 8), Unordered(6, 7)]);
}

#[test]
fn a_stream_drop_needs_matching_progress_and_delivery() {
    let lines = stream_progress("#p", 2);
    require_order_with(
        &lines,
        (4, 5),
        [
            (0, guest(Event::Read(copy("#p", Some(1), Blocked)))),
            (1, host_write("#p", "[#x,#y]")),
            (2, host_done("#p", 2, None, Cancelled)),
            (6, cancel_read("#p", copied(1, Dropped))),
            (6, cancel_read("#p", copied(2, Completed))),
            (6, cancel_read("#p", copied(2, Cancelled))),
        ],
    );
    check(&lines[..6], &[Before(4, 5)]);
    check(&stream_progress("#p", 0), &[Before(4, 5)]);
    check(&stream_progress("@0:1", 2), &[Before(4, 5)]);

    for event in [
        cancel_read("#p", Blocked),
        Line::guest("#u", Event::GuestReadableDrop("@0:7".into())),
        effect(ret("#s", Some("#p")), Writable("#p".into())),
    ] {
        let mut lines = lines.clone();
        lines.insert(5, event);
        check(&lines, &[Before(4, 6)]);
    }
}

fn export() -> Line {
    guest(Event::Export(ExportCall {
        method: "run".into(),
        args: vec![],
    }))
}

fn collect(task: &str, binding: Effect) -> Line {
    let ret = Some("#r".into());
    effect(
        Line::host(task, Event::ExportRet(ExportRet { ret })),
        binding,
    )
}

#[test]
fn a_buffered_read_can_straddle_collection_of_a_published_result() {
    let mut lines = vec![
        export(),
        guest(Event::TaskReturn),
        guest(Event::Write(copy("#p", Some(2), Blocked))),
        guest(Event::CallbackCode(CallbackCode::Yield)),
        collect("#t", Move("#r".into())),
        host_read("#p", 2),
        host_done("#p", 2, Some("[1,2]"), Completed),
    ];
    check(
        &lines,
        &[Before(1, 4), Before(3, 5), Unordered(4, 5), Unordered(4, 6)],
    );
    require_order_with(
        &lines,
        (4, 5),
        [
            (1, guest(Event::Callback(None))),
            (4, collect("#u", Move("#r".into()))),
            (4, collect("#t", Readable("#r".into()))),
            (4, collect("#t", Writable("#r".into()))),
            (6, host_done("#p", 2, Some("[#x,#y]"), Completed)),
        ],
    );
    let mut interleaved = lines.clone();
    interleaved.swap(4, 5);
    check(
        &interleaved,
        &[Before(4, 6), Unordered(4, 5), Unordered(5, 6)],
    );
    lines.insert(2, export()); // A new export cannot inherit publication.
    check(&lines, &[Before(5, 6)]);
}

#[test]
fn collection_keeps_initial_reads_before_it_and_final_drops_after_it() {
    let mut lines = initial_reads();
    lines.splice(0..0, [export(), guest(Event::TaskReturn)]);
    lines.insert(5, collect("#t", Move("#r".into())));
    check(&lines, &[Before(4, 5)]);

    let result = lines.remove(5);
    lines.insert(10, guest(Event::CallbackCode(CallbackCode::Exit)));
    lines.insert(11, result);
    check(&lines, &[Before(11, 12), Unordered(12, 13)]);
}

#[test]
fn http_requires_identity_for_the_discarded_write_but_not_its_drop() {
    let mut lines = parse(include_str!("../../../samples/http.trace"));
    let close = lines
        .iter()
        .position(|l| matches!(l.event, Event::GuestReadableDrop(_)))
        .unwrap();
    let start = lines
        .iter()
        .position(|l| l.host_object() == Some("#future-2"))
        .unwrap();
    let next = start
        + lines[start..]
            .iter()
            .position(|l| matches!(l.event, Event::Export(_)))
            .unwrap();
    let done = start + 1;
    let drop = start + 2;
    check(
        &lines,
        &[
            Before(close + 1, start),
            Before(done, next),
            Unordered(drop, next),
        ],
    );

    // Resolve identity explicitly. A single candidate cannot establish it.
    lines[close].event = Event::GuestReadableDrop("#future-2".into());
    check(
        &lines,
        &[
            Before(close, start),
            Before(close, done),
            Before(close, drop),
            Before(start, drop),
            Before(done, next),
            Unordered(close + 1, start),
            Unordered(close + 1, done),
            Unordered(close + 1, drop),
            Unordered(drop, next),
            Unordered(drop, next + 2),
        ],
    );
}
