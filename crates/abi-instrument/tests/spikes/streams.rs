//! The stream spikes of docs/p3-thin-abi.md, on one wit-bindgen proxy
//! (`tests/fixtures/spike_streams`, wit-bindgen 0.64) that uses the payloads' raw vtable
//! operations and never wit-bindgen's async runtime.
//!
//! - **S5, endpoint operations:** sync exports start a raw stream or future operation, which
//!   blocks, and a later sync call collects its completion from a private waitable set. A WAT
//!   driver (`endpoint.wat`) completes each operation from its own end between the two calls.
//! - **S9 and S10, relays:** the proxy returns each stream at once and relays it in a
//!   cooperative thread it creates with `thread.new-indirect` and leaves running. A stackful
//!   WAT guest (`relay.wat`) reads and writes those streams. Both log every step through one
//!   host function, so the log is the order the two sides ran in.
use std::process::Command;
use std::sync::OnceLock;
use wasm_encoder::{
    Alias, ComponentAliasSection, ComponentExportKind, ComponentExportSection,
    ComponentImportSection, ComponentInstanceSection, ComponentSectionId, ComponentTypeRef,
    ComponentTypeSection, ComponentValType, PrimitiveValType, RawSection,
};
use wasmtime::component::{Component, ComponentNamedList, Lift, Linker, Lower};
use wasmtime::{Result, Store};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spike_streams");

/// The proxy's core module, built once with cargo.
fn proxy_module() -> &'static [u8] {
    static MODULE: OnceLock<Vec<u8>> = OnceLock::new();
    MODULE.get_or_init(|| {
        let target = concat!(env!("CARGO_TARGET_TMPDIR"), "/spike_streams");
        let status = Command::new(env!("CARGO"))
            .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
            .args(["--manifest-path", &format!("{DIR}/Cargo.toml")])
            .args(["--target-dir", target])
            .status()
            .unwrap();
        assert!(status.success(), "building the proxy failed");
        std::fs::read(format!(
            "{target}/wasm32-unknown-unknown/release/spike_streams.wasm"
        ))
        .unwrap()
    })
}

/// The proxy as a component.
fn proxy() -> Vec<u8> {
    wit_component::ComponentEncoder::default()
        .validate(true)
        .module(proxy_module())
        .unwrap()
        .encode()
        .unwrap()
}

/// `log` imported once and given to both; the driver `wat` instantiated with `log` and the
/// proxy's exports `names`, and its `run` exported.
fn compose(wat: &str, names: &[&str]) -> Vec<u8> {
    let proxy = proxy();
    let driver = wat::parse_file(format!("{DIR}/{wat}")).unwrap();
    let mut c = wasm_encoder::Component::new();
    let mut types = ComponentTypeSection::new();
    types
        .function()
        .params([("x", ComponentValType::Primitive(PrimitiveValType::U32))])
        .result(None);
    c.section(&types);
    let mut imports = ComponentImportSection::new();
    imports.import("log", ComponentTypeRef::Func(0));
    c.section(&imports);
    for bytes in [&proxy[..], &driver[..]] {
        c.section(&RawSection {
            id: ComponentSectionId::Component.into(),
            data: bytes,
        });
    }
    let mut instances = ComponentInstanceSection::new();
    instances.instantiate(0, [("log", ComponentExportKind::Func, 0)]);
    c.section(&instances);
    let mut aliases = ComponentAliasSection::new();
    for name in names {
        aliases.alias(Alias::InstanceExport {
            instance: 0,
            kind: ComponentExportKind::Func,
            name,
        });
    }
    c.section(&aliases);
    let mut instances = ComponentInstanceSection::new();
    let args: Vec<_> = std::iter::once(("log", ComponentExportKind::Func, 0))
        .chain(
            names
                .iter()
                .enumerate()
                .map(|(i, name)| (*name, ComponentExportKind::Func, i as u32 + 1)),
        )
        .collect();
    instances.instantiate(1, args);
    c.section(&instances);
    let mut aliases = ComponentAliasSection::new();
    aliases.alias(Alias::InstanceExport {
        instance: 1,
        kind: ComponentExportKind::Func,
        name: "run",
    });
    c.section(&aliases);
    let mut exports = ComponentExportSection::new();
    exports.export(
        "run",
        ComponentExportKind::Func,
        names.len() as u32 + 1,
        None,
    );
    c.section(&exports);
    c.finish()
}

/// Calls the composition's `run`, logging every `log` call as an [`Entry`].
fn run<R>(wat: &str, names: &[&str]) -> (Result<R>, Vec<Entry>)
where
    R: ComponentNamedList + Lift + Send + Sync + 'static,
    (): ComponentNamedList + Lower,
{
    let engine = super::engine().unwrap();
    let component = Component::new(&engine, compose(wat, names)).unwrap();
    let mut linker = Linker::<Vec<Entry>>::new(&engine);
    linker
        .root()
        .func_wrap("log", |mut s, (x,): (u32,)| {
            s.data_mut().push(Entry {
                tag: x >> 16,
                a: (x >> 8) & 0xff,
                b: x & 0xff,
            });
            Ok(())
        })
        .unwrap();
    let mut store = Store::new(&engine, Vec::new());
    let result = futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let run = instance.get_typed_func::<(), R>(&mut store, "run")?;
        store
            .run_concurrent(async move |a| run.call_concurrent(a, ()).await)
            .await?
    });
    let log = std::mem::take(store.data_mut());
    for e in &log {
        println!("{e:?}");
    }
    (result, log)
}

// S5: endpoint operations.

type Report = (u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);

const RAW_BLOCKED: u32 = u32::MAX;
const STREAM_WRITE: u32 = 3;
const FUTURE_READ: u32 = 4;

/// S5: sync exports start raw stream and future operations, and a later sync call collects
/// each completion, for the parked end, from the proxy's private waitable set.
#[test]
fn sync_exports_start_raw_operations_and_a_later_call_collects_them() {
    let names = [
        "begin-read",
        "collect-read",
        "open-write",
        "collect-write",
        "begin-future",
        "collect-future",
    ];
    let (result, _) = run::<(Report,)>("endpoint.wat", &names);
    let ((
        begin_read,
        wrote,
        read,
        bytes,
        driver_read,
        driver_bytes,
        write,
        begin_future,
        fwrote,
        fread,
    ),) = result.unwrap();
    // A stream read: it blocks in `begin-read`, the driver's write completes it at once, and
    // `collect-read` finds STREAM_READ of 4 for the parked end, with the bytes in its buffer.
    assert_eq!(begin_read, RAW_BLOCKED);
    assert_eq!(wrote, (4 << 4) | COMPLETED);
    assert_eq!(read, STREAM_READ | (1 << 8) | (4 << 16), "{read:#x}");
    assert_eq!(bytes.to_le_bytes(), *b"abcd");
    // A stream write: it blocks in `open-write`, the driver reads the 3 bytes at once, and
    // `collect-write` finds STREAM_WRITE of 3.
    assert_eq!(driver_read, (3 << 4) | COMPLETED);
    assert_eq!(driver_bytes, 0x030201);
    assert_eq!(write, (STREAM_WRITE << 16) | 3, "{write:#x}");
    // A future read: likewise, with the value.
    assert_eq!(begin_future, RAW_BLOCKED);
    assert_eq!(fwrote, COMPLETED);
    assert_eq!(fread, (FUTURE_READ << 16) | 42, "{fread:#x}");
}

// S9 and S10: relay threads.

/// One log entry: `tag << 16 | a << 8 | b`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Entry {
    tag: u32,
    a: u32,
    b: u32,
}

// The proxy's tags.
const P_RETURN: u32 = 2;
const R_WRITE: u32 = 3;
const R_WROTE: u32 = 4;
const R_DONE: u32 = 5;
const F_ENTER: u32 = 6;
const F_READ: u32 = 7;
const F_WROTE: u32 = 8;
const F_DONE: u32 = 9;
const S_ENTER: u32 = 10;
const PING: u32 = 11;
const T_START: u32 = 14;
// The guest's.
const G_CALL: u32 = 0x40;
const G_CALLED: u32 = 0x41;
const G_WAIT: u32 = 0x42;
const G_EVENT: u32 = 0x43;
const G_PAYLOAD: u32 = 0x44;
const G_READ: u32 = 0x45;
const G_READ_STATUS: u32 = 0x46;
const G_ITEMS: u32 = 0x47;
const G_PING: u32 = 0x48;
const G_WRITE: u32 = 0x49;
const G_WRITE_STATUS: u32 = 0x4a;
const G_YIELD: u32 = 0x4b;
const G_PART: u32 = 0x4f;

impl Entry {
    fn relay(&self) -> bool {
        matches!(
            self.tag,
            R_WRITE | R_WROTE | R_DONE | F_READ | F_WROTE | F_DONE | T_START
        )
    }
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self.tag {
            P_RETURN => "proxy  return (relay a)",
            R_WRITE => "relay  write (relay a, item b)",
            R_WROTE => "relay  wrote (relay a, count b)",
            R_DONE => "relay  done (relay a)",
            F_ENTER => "proxy  enter forward (relay a)",
            F_READ => "relay  read (relay a, count b)",
            F_WROTE => "relay  wrote (relay a, count b)",
            F_DONE => "relay  done (relay a)",
            S_ENTER => "proxy  enter produce (relay a, n b)",
            PING => "proxy  ping",
            T_START => "thread starts (relay a)",
            G_CALL => "guest  call (a: 1 produce, 2 forward, 3 produce-async)",
            G_CALLED => "guest  called (handle or state a)",
            G_WAIT => "guest  wait",
            G_EVENT => "guest  event (code a, handle b)",
            G_PAYLOAD => "guest  payload (result a, count b)",
            G_READ => "guest  read (handle a, capacity b)",
            G_READ_STATUS => "guest  read status (result a, 15 if blocked; count b)",
            G_ITEMS => "guest  items (first a, second b)",
            G_PING => "guest  ping (a: 0 before, 1 after)",
            G_WRITE => "guest  write (handle a, n b)",
            G_WRITE_STATUS => "guest  write status (result a, count b)",
            G_YIELD => "guest  yield",
            G_PART => "------ part",
            _ => "?",
        };
        write!(f, "{name:58} a={} b={}", self.a, self.b)
    }
}

/// Runs the relay guest, which goes through parts 1 to 6, and returns the log.
fn relays() -> Vec<Entry> {
    let (result, log) = run::<()>(
        "relay.wat",
        &["produce", "forward", "produce-async", "ping"],
    );
    result.unwrap();
    log
}

/// Where the guest is when each relay step runs: inside one of its calls into the proxy,
/// suspended (a wait or a yield), or in the middle of a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    Call,
    Ping,
    Suspended,
    Turn,
}

fn places(log: &[Entry]) -> Vec<(usize, Where)> {
    let mut at = Where::Turn;
    let mut out = vec![];
    for (i, e) in log.iter().enumerate() {
        match e.tag {
            G_CALL => at = Where::Call,
            G_PING if e.a == 0 => at = Where::Ping,
            G_WAIT | G_YIELD => at = Where::Suspended,
            t if t >= 0x40 => at = Where::Turn,
            _ if e.relay() => out.push((i, at)),
            _ => {}
        }
    }
    out
}

fn part(log: &[Entry], n: u32) -> &[Entry] {
    let start = log
        .iter()
        .position(|e| e.tag == G_PART && e.a == n)
        .unwrap();
    let end = log[start + 1..]
        .iter()
        .position(|e| e.tag == G_PART)
        .map_or(log.len(), |p| start + 1 + p);
    &log[start..end]
}

/// The steps of `log` with one of `tags`, as (tag, a, b).
fn steps(log: &[Entry], tags: &[u32]) -> Vec<(u32, u32, u32)> {
    log.iter()
        .filter(|e| tags.contains(&e.tag))
        .map(|e| (e.tag, e.a, e.b))
        .collect()
}

/// The items the guest read in part `n`.
fn items(log: &[Entry], n: u32) -> Vec<u32> {
    steps(part(log, n), &[G_ITEMS])
        .iter()
        .map(|e| e.1)
        .collect()
}

const BLOCKED: u32 = 0xf;
const COMPLETED: u32 = 0;
const DROPPED: u32 = 1;
const STREAM_READ: u32 = 2;
/// A relay's count when the other end dropped.
const GONE: u32 = 0xff;

/// S10: a cooperative thread that a sync function creates with `thread.new-indirect` and
/// `thread.resume-later` keeps running after the function returns. It blocks in
/// `waitable-set.wait` and relays every item, in both directions (parts 1 and 2). The same
/// holds for a thread an async function creates (part 3).
#[test]
fn a_relay_thread_outlives_its_call() {
    let log = relays();
    assert_eq!(items(&log, 1), [1, 2, 3]);
    assert_eq!(items(&log, 2), [7, 9]);
    assert_eq!(items(&log, 3), [1, 2]);
    for n in [1, 2, 3] {
        let p = part(&log, n);
        let called = p.iter().position(|e| e.tag == G_CALLED).unwrap();
        let start = p.iter().position(|e| e.tag == T_START).unwrap();
        assert!(called < start, "part {n}: the thread ran inside the call");
    }
}

/// S9, S10: a relay thread runs only while the guest is suspended at a wait or a yield: not
/// in the middle of a guest turn, not during a sync call into the proxy, and not even inside
/// the call that created it.
#[test]
fn relay_threads_run_only_while_the_guest_is_suspended() {
    let log = relays();
    let elsewhere: Vec<_> = places(&log)
        .into_iter()
        .filter(|p| p.1 != Where::Suspended)
        .collect();
    assert!(
        elsewhere.is_empty(),
        "relay steps outside a suspension: {elsewhere:?}"
    );
}

/// S9, S10: each transfer's two sides mirror each other. Exactly one side blocks, and both see
/// the same count, also when the reader takes fewer items than were written. An operation
/// left pending serves several of the other side's before its owner runs again, and its count
/// is their sum.
#[test]
fn a_relays_transfers_mirror_the_guests() {
    let log = relays();
    let tags = [R_WRITE, R_WROTE, R_DONE, T_START, G_READ_STATUS, G_PAYLOAD];
    assert_eq!(
        steps(part(&log, 1), &tags),
        [
            // 1: the guest's read is pending when the thread first runs, so the thread's
            // write completes at once.
            (G_READ_STATUS, BLOCKED, 0xff),
            (T_START, 1, 0),
            (R_WRITE, 1, 1),
            (R_WROTE, 1, 1),
            // 2: the thread's write is pending: the guest's event, then its next read
            // completes at once.
            (R_WRITE, 1, 2),
            (G_PAYLOAD, COMPLETED, 1),
            (G_READ_STATUS, COMPLETED, 1),
            // 3: the guest's read blocks, and the thread's write of 3 completes at once.
            (G_READ_STATUS, BLOCKED, 0xff),
            (R_WROTE, 1, 1),
            (R_WRITE, 1, 3),
            (R_WROTE, 1, 1),
            (R_DONE, 1, 0),
            (G_PAYLOAD, DROPPED, 1),
        ]
    );
    let tags = [
        T_START,
        F_READ,
        F_WROTE,
        F_DONE,
        G_WRITE_STATUS,
        G_READ_STATUS,
        G_PAYLOAD,
    ];
    assert_eq!(
        steps(part(&log, 2), &tags),
        [
            // The guest's write of 3 is pending when the thread first runs: its read of 4
            // takes all 3 at once.
            (G_WRITE_STATUS, BLOCKED, 0xff),
            (T_START, 2, 0),
            (F_READ, 2, 3),
            (G_PAYLOAD, COMPLETED, 3),
            // The thread's write of 3 is pending: the guest's reads of 2 take 2, then 1, at
            // once, and the thread sees one write of 3.
            (G_READ_STATUS, COMPLETED, 2),
            (G_READ_STATUS, COMPLETED, 1),
            (G_READ_STATUS, BLOCKED, 0xff),
            (F_WROTE, 2, 3),
            (F_READ, 2, GONE),
            (F_DONE, 2, 0),
            (G_PAYLOAD, DROPPED, 0),
        ]
    );
}

/// S10: two relay threads made ready by two sync calls run one per suspension, in the order
/// they were created, so the guest's wait returns the first's event before the second runs.
#[test]
fn relay_threads_run_one_per_suspension() {
    let log = relays();
    assert_eq!(
        steps(part(&log, 4), &[T_START, R_DONE, G_WAIT, G_EVENT]),
        [
            (G_WAIT, 0, 0),
            (T_START, 4, 0),
            (R_DONE, 4, 0),
            (G_EVENT, STREAM_READ, 2),
            (G_WAIT, 0, 0),
            (T_START, 5, 0),
            (R_DONE, 5, 0),
            (G_EVENT, STREAM_READ, 3),
        ]
    );
}

/// S9, S10: with two stream events pending in one set, which does Wasmtime's wait return
/// first? Parts 5 and 6 have the same guest-visible state: `a` has the higher guest handle
/// and its event becomes pending first. Only part 6 made and dropped a stream before, which
/// changes Wasmtime's own tables. Part 5's wait returns `a` first, part 6's returns `b`. So
/// the order is neither the guest's handle order nor the order the events became pending; it
/// depends on state the guest doesn't see. A relay that wrote its last item and dropped its end
/// before the wait gives the guest one event, DROPPED with the count.
#[test]
fn a_waits_order_is_not_the_guests_to_see() {
    let log = relays();
    let mut orders = vec![];
    for n in [5, 6] {
        let p = part(&log, n);
        let reads = steps(p, &[G_READ]);
        let (a, b) = (reads[0].1, reads[1].1);
        assert!(a > b, "part {n}: a={a} b={b}");
        // Both threads run before the guest waits, `a`'s first, so `a`'s event is pending
        // first.
        let first = p.iter().position(|e| e.tag == G_WAIT).unwrap();
        let done: Vec<_> = steps(&p[..first], &[R_DONE]).iter().map(|e| e.1).collect();
        assert_eq!(done.len(), 2, "part {n}: {done:?}");
        assert!(done[0] < done[1], "part {n}: {done:?}");
        let events: Vec<_> = steps(p, &[G_EVENT]).iter().map(|e| (e.1, e.2)).collect();
        assert!(
            events.iter().all(|e| e.0 == STREAM_READ),
            "part {n}: {events:?}"
        );
        orders.push(if events[0].1 == a { "a b" } else { "b a" });
        assert!(
            steps(p, &[G_PAYLOAD])
                .iter()
                .all(|e| *e == (G_PAYLOAD, DROPPED, 1)),
            "part {n}"
        );
    }
    assert_eq!(orders, ["a b", "b a"]);
}

/// S10 (shadow stack): the threads of an instance share its one `__stack_pointer`, so a
/// thread must block with nothing of its own on the shadow stack, or the next thread to run
/// overwrites it. The relay's start function, which is where it blocks, never touches the
/// stack pointer: its state is on the heap and its work is in `step`, which returns first.
#[test]
fn a_relay_thread_blocks_with_an_empty_shadow_stack() {
    use wasmparser::{BinaryReader, Name, NameSectionReader, Operator, Parser, Payload};
    let module = proxy_module();
    let mut imported = 0;
    let mut names = std::collections::HashMap::new();
    let mut bodies = vec![];
    let mut stack_pointer = None;
    for payload in Parser::new(0).parse_all(module) {
        match payload.unwrap() {
            Payload::ImportSection(s) => {
                for i in s.into_imports() {
                    if matches!(i.unwrap().ty, wasmparser::TypeRef::Func(_)) {
                        imported += 1;
                    }
                }
            }
            Payload::CodeSectionEntry(body) => bodies.push(body),
            Payload::CustomSection(c) if c.name() == "name" => {
                let reader = BinaryReader::new(c.data(), c.data_offset());
                for name in NameSectionReader::new(reader) {
                    match name.unwrap() {
                        Name::Function(map) => {
                            for n in map {
                                let n = n.unwrap();
                                names.insert(n.index, n.name.to_string());
                            }
                        }
                        Name::Global(map) => {
                            for n in map {
                                let n = n.unwrap();
                                if n.name == "__stack_pointer" {
                                    stack_pointer = Some(n.index);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let stack_pointer = stack_pointer.expect("no __stack_pointer");
    let (index, _) = names
        .iter()
        .find(|(_, n)| n.contains("relay_start"))
        .expect("no relay_start");
    let body = &bodies[(*index - imported) as usize];
    let mut ops = body.get_operators_reader().unwrap();
    while !ops.eof() {
        match ops.read().unwrap() {
            Operator::GlobalGet { global_index } | Operator::GlobalSet { global_index } => {
                assert_ne!(
                    global_index, stack_pointer,
                    "relay_start uses the shadow stack"
                )
            }
            _ => {}
        }
    }
}
