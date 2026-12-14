use super::*;
use Op::*;

fn unexpected_join(_: u32, _: u32) {
    panic!("unexpected private waitable.join")
}

fn submit(state: &mut State, op: Op) {
    assert!(state.observe(op, unexpected_join));
}

fn read(slot: u32) -> Op {
    FutureRead {
        id: slot,
        status: BLOCKED,
    }
}

fn ready(source: u32) -> Event {
    Event {
        kind: FUTURE_READ,
        source,
        status: 0,
    }
}

fn race() -> State {
    let mut state = State::EMPTY;
    for op in [
        Entry { function: 7 },
        SetNew { set: 5 },
        read(11),
        Join { source: 11, set: 5 },
        read(12),
        Join { source: 12, set: 5 },
    ] {
        submit(&mut state, op);
    }
    state
}

fn expect(state: &mut State, op: Op) {
    let i = state.buffer.cursor;
    state.buffer.rows[i as usize] = op.row();
    state.buffer.limit = i + 2;
    state.buffer.select = 1;
}

#[test]
fn empty_poll_hides_and_restores_all_live_reads() {
    let mut state = race();
    expect(
        &mut state,
        Poll {
            set: 1,
            event: None,
        },
    );
    let mut moves = Vec::new();
    assert!(state.select(5, Delivery::Poll, |w, s| moves.push((w, s))));
    assert_eq!(moves, [(12, 0), (11, 0)]);
    assert!(state.observe(
        Poll {
            set: 5,
            event: None
        },
        |w, s| moves.push((w, s))
    ));
    assert_eq!(moves[2..], [(12, 5), (11, 5)]);
    assert_eq!(state.buffer.cursor, 7);
}

#[test]
fn callback_selection_tracks_the_read_until_delivery() {
    let mut state = race();
    expect(
        &mut state,
        Callback {
            function: 8,
            event: ready(4),
        },
    );
    let mut moves = Vec::new();
    assert!(state.select(5, Delivery::Callback(8), |w, s| moves.push((w, s))));
    assert_eq!(moves, [(11, 0)]);
    assert_eq!(state.buffer.cursor, 6);
    assert!(state.observe(
        Callback {
            function: 8,
            event: ready(12)
        },
        |w, s| moves.push((w, s))
    ));
    assert_eq!(moves, [(11, 0), (11, 5)]);
    assert_eq!(state.read(12), None);
    assert_eq!(state.read(11), Some(2));
}

#[test]
fn reused_slots_cannot_resurrect_retired_labels() {
    let mut state = race();
    submit(
        &mut state,
        Poll {
            set: 5,
            event: Some(ready(11)),
        },
    );
    submit(&mut state, read(11));
    submit(&mut state, Join { source: 11, set: 5 });
    assert_eq!(state.read(11), Some(7));
    expect(
        &mut state,
        Poll {
            set: 1,
            event: Some(ready(2)),
        },
    );
    assert!(!state.select(5, Delivery::Poll, unexpected_join));
    assert_eq!(state.buffer.error, INVALID_SELECTION);
}

#[test]
fn selection_rejects_a_nonmember_before_changing_the_set() {
    let mut state = race();
    submit(&mut state, Join { source: 11, set: 0 });
    expect(
        &mut state,
        Deliver {
            request: 7,
            event: ready(2),
        },
    );
    assert!(!state.select(5, Delivery::Wait(7), unexpected_join));
    assert_eq!(state.buffer.error, INVALID_SELECTION);
}

#[test]
fn verification_reports_the_actual_source_without_committing() {
    let mut state = race();
    expect(
        &mut state,
        Poll {
            set: 1,
            event: Some(ready(2)),
        },
    );
    state.buffer.select = 0;
    assert!(state.select(5, Delivery::Poll, unexpected_join));
    assert!(!state.observe(
        Poll {
            set: 5,
            event: Some(ready(12))
        },
        unexpected_join
    ));
    assert_eq!(state.buffer.cursor, 6);
    assert_eq!(state.buffer.error, MISMATCH);
    assert_eq!(
        state.buffer.rows[6],
        Poll {
            set: 1,
            event: Some(ready(4))
        }
        .row()
    );
}
