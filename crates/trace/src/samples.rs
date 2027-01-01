//! The traces in `samples/`, each with what this crate makes of it: which of its lines it keeps,
//! each one's predecessors in the DAG, and how it reads. The trace viewer has its own code for
//! all three, and `trace-viewer/check.js` checks it against the same files (`make test-viewer`).
//!
//! A `.txt` has a line for each line kept, e.g. `4 [2 3] #task-1: thread.yield`: its number, from
//! 1, its predecessors' and its text. `BLESS=1 cargo test -p trace` writes them. If one changes,
//! the viewer has to as well.

use crate::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The samples: each trace's path and text.
fn samples() -> Vec<(PathBuf, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "trace"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            (path, text)
        })
        .collect()
}

#[test]
fn the_samples_read_and_order_as_written() {
    for (path, text) in samples() {
        let lines = parse(&text);
        let mut got = String::new();
        for (i, (line, preds)) in lines.iter().zip(predecessors(&lines)).enumerate() {
            let preds: BTreeSet<usize> = preds.iter().map(|j| j + 1).collect();
            let preds: Vec<String> = preds.iter().map(usize::to_string).collect();
            got += &format!("{} [{}] {line}\n", i + 1, preds.join(" "));
        }
        let expected = path.with_extension("txt");
        if std::env::var_os("BLESS").is_some() {
            std::fs::write(&expected, &got).unwrap();
        }
        let want = std::fs::read_to_string(&expected).unwrap_or_default();
        for (got, want) in got.lines().zip(want.lines()) {
            assert_eq!(got, want, "{}", expected.display());
        }
        assert_eq!(
            got.lines().count(),
            want.lines().count(),
            "the lines of {}",
            expected.display()
        );
    }
}

#[test]
fn stability_preserves_causal_edges_without_duplicates() {
    for (path, text) in samples() {
        let lines = parse(&text);
        let graph = analyze(&lines);
        assert_eq!(graph.len(), lines.len(), "{}", path.display());
        for (i, (row, expected)) in graph.iter().zip(predecessors(&lines)).enumerate() {
            assert_eq!(row.causal, expected, "{} line {}", path.display(), i + 1);
            let mut seen = BTreeSet::new();
            assert!(
                row.stable().all(|j| j < i && seen.insert(j)),
                "{} line {}",
                path.display(),
                i + 1
            );
        }
    }
}

/// A function that names the pattern a value matches, and the list of the names. The match is
/// exhaustive, so a new variant needs an arm here, and the arm a sample.
macro_rules! shapes {
    ($name:ident, $all:ident, $ty:ty { $($pat:pat => $shape:literal,)* }) => {
        fn $name(value: &$ty) -> &'static str {
            match value { $($pat => $shape,)* }
        }
        const $all: &[&str] = &[$($shape,)*];
    };
}

shapes!(event, EVENTS, Event {
    Event::Export(_) => "Export",
    Event::ExportRet(ExportRet { ret: Some(_) }) => "ExportRet",
    Event::ExportRet(ExportRet { ret: None }) => "ExportRet, no value",
    Event::HostDrop(_) => "HostDrop",
    Event::HostReadableDrop => "HostReadableDrop",
    Event::HostWritableDrop => "HostWritableDrop",
    Event::Call(Call { method: Some(_), .. }) => "Call",
    Event::Call(Call { method: None, .. }) => "Call, internal",
    Event::Ret(_) => "Ret",
    Event::GuestDrop(_) => "GuestDrop",
    Event::GuestReadableDrop(_) => "GuestReadableDrop",
    Event::GuestWritableDrop(_) => "GuestWritableDrop",
    Event::WaitableSetNew => "WaitableSetNew",
    Event::WaitableSetDrop => "WaitableSetDrop",
    Event::WaitableJoin(_) => "WaitableJoin",
    Event::WaitableSetWaitStart => "WaitableSetWaitStart",
    Event::WaitableSetWaitRet(_) => "WaitableSetWaitRet",
    Event::WaitableSetPoll(Some(_)) => "WaitableSetPoll",
    Event::WaitableSetPoll(None) => "WaitableSetPoll, none",
    Event::TaskReturn => "TaskReturn",
    Event::ThreadYieldStart => "ThreadYieldStart",
    Event::ThreadYield => "ThreadYield",
    Event::ReadStart(_) => "ReadStart",
    Event::WriteStart(_) => "WriteStart",
    Event::Read(GuestCopy { len: Some(_), .. }) => "Read of a stream",
    Event::Read(GuestCopy { len: None, .. }) => "Read of a future",
    Event::Write(GuestCopy { len: Some(_), .. }) => "Write of a stream",
    Event::Write(GuestCopy { len: None, .. }) => "Write of a future",
    Event::CancelRead(_) => "CancelRead",
    Event::CancelWrite(_) => "CancelWrite",
    Event::SubtaskCancelStart(_) => "SubtaskCancelStart",
    Event::SubtaskCancel(_) => "SubtaskCancel",
    Event::CallbackCode(_) => "CallbackCode",
    Event::Callback(Some(_)) => "Callback",
    Event::Callback(None) => "Callback, none",
    Event::HostWrite(_) => "HostWrite",
    Event::HostRead(_) => "HostRead",
    Event::HostDone(HostDone { items: Some(_), .. }) => "HostDone",
    Event::HostDone(HostDone { items: None, .. }) => "HostDone, no items",
});
shapes!(delivered, DELIVERED, WaitableEvent {
    WaitableEvent::Subtask(_) => "Subtask",
    WaitableEvent::SubtaskCancelled => "SubtaskCancelled",
    WaitableEvent::StreamRead(_) => "StreamRead",
    WaitableEvent::StreamWrite(_) => "StreamWrite",
    WaitableEvent::FutureRead(_) => "FutureRead",
    WaitableEvent::FutureWrite(_) => "FutureWrite",
});
shapes!(copy_return, COPY_RETURNS, CopyReturn {
    CopyReturn::Blocked => "a copy blocked",
    CopyReturn::Copied(StreamCopy { result: CopyResult::Completed, .. }) => "a copy completed",
    CopyReturn::Copied(StreamCopy { result: CopyResult::Dropped, .. }) => "a copy dropped",
    CopyReturn::Copied(StreamCopy { result: CopyResult::Cancelled, .. }) => "a copy cancelled",
});
shapes!(cancel_return, CANCEL_RETURNS, CancelReturn {
    CancelReturn::Blocked => "a subtask's cancel blocked",
    CancelReturn::Returned(_) => "a subtask's cancel returned",
    CancelReturn::CancelledBeforeStarted => "a subtask cancelled before it started",
    CancelReturn::CancelledBeforeReturned => "a subtask cancelled before it returned",
});
shapes!(code, CODES, CallbackCode {
    CallbackCode::Exit => "Exit",
    CallbackCode::Yield => "Yield",
    CallbackCode::Wait => "Wait",
});

#[test]
fn the_samples_have_every_shape() {
    let mut seen = BTreeSet::new();
    let (mut recorded, mut returned) = (false, false);
    for line in samples().iter().flat_map(|(_, text)| parse(text)) {
        // No `..`: a new field needs a sample too.
        let Line {
            side: _,
            effects,
            set,
            event: e,
            at,
            overhead,
            called_at,
            returned_at,
        } = &line;
        if matches!(
            e,
            Event::WaitableSetNew | Event::WaitableSetDrop | Event::WaitableSetWaitStart
        ) {
            assert!(set.is_some());
        }
        recorded |= !effects.is_empty() && at.is_some() && overhead.is_some();
        returned |= called_at.is_some() && returned_at.is_some();
        seen.insert(event(e));
        seen.extend(e.ready().map(|r| delivered(&r.event)));
        match e {
            Event::Read(c) | Event::Write(c) => drop(seen.insert(copy_return(&c.result))),
            Event::CancelRead(c) | Event::CancelWrite(c) => {
                seen.insert(copy_return(&c.result));
            }
            Event::SubtaskCancel(c) => drop(seen.insert(cancel_return(&c.result))),
            Event::CallbackCode(c) => drop(seen.insert(code(c))),
            _ => {}
        }
    }
    assert!(recorded && returned, "no sample has some field of a line");
    for all in [EVENTS, DELIVERED, COPY_RETURNS, CANCEL_RETURNS, CODES] {
        for shape in all {
            assert!(seen.contains(shape), "no sample has: {shape}");
        }
    }
}
