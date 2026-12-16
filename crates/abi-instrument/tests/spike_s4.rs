//! Spike S4 of docs/p3-thin-abi.md: does a wait return at once when its event is already
//! pending, or may the runtime first run other ready guest work? The guest completes a
//! future read inside its own instance, so the event is pending in the set, then waits:
//! stackfully with `waitable-set.wait`, or by returning WAIT from a callback-lifted entry.
//! Competing work is a ready sibling thread, or another task that keeps yielding.
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const GUEST: &str = r#"(component
  (core module $base (memory (export "mem") 1) (table (export "t") 1 funcref))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $memory))
  (type $fut (future u32))
  (canon future.new $fut (core func $fnew))
  (canon future.read $fut async (memory $memory) (core func $fread))
  (canon future.write $fut async (memory $memory) (core func $fwrite))
  (canon waitable-set.new (core func $wsnew))
  (canon waitable.join (core func $join))
  (canon waitable-set.wait (memory $memory) (core func $wait))
  (core type $start (func (param i32)))
  (canon thread.new-indirect $start (core table $b "t") (core func $tnew))
  (canon thread.resume-later (core func $later))
  (type $report (tuple u32 u32 u32 u32 u32))
  (canon task.return (result $report) (core func $ret))
  (canon task.return (core func $done))
  (core module $m
    (import "" "mem" (memory 1))
    (import "" "t" (table 1 funcref))
    (import "" "fnew" (func $fnew (result i64)))
    (import "" "fread" (func $fread (param i32 i32) (result i32)))
    (import "" "fwrite" (func $fwrite (param i32 i32) (result i32)))
    (import "" "wsnew" (func $wsnew (result i32)))
    (import "" "join" (func $join (param i32 i32)))
    (import "" "wait" (func $wait (param i32 i32) (result i32)))
    (import "" "tnew" (func $tnew (param i32 i32) (result i32)))
    (import "" "later" (func $later (param i32)))
    (import "" "ret" (func $ret (param i32 i32 i32 i32 i32)))
    (import "" "done" (func $done))
    ;; mem[100]: the sibling ran. mem[104]: callbacks of the spinning task. mem[108]: the
    ;; spin count when the wait began.
    (elem (i32.const 0) $sibling)
    (func $sibling (param i32) (i32.store (i32.const 100) (i32.const 1)))
    ;; A future read that has already completed, joined to a fresh set.
    (func $pending (param $sibling i32) (result i32) (local $ends i64) (local $r i32) (local $set i32)
      (local.set $ends (call $fnew))
      (local.set $r (i32.wrap_i64 (local.get $ends)))
      (if (i32.ne (call $fread (local.get $r) (i32.const 0)) (i32.const -1)) (then unreachable))
      (i32.store (i32.const 8) (i32.const 42))
      (if (i32.ne (call $fwrite (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32)))
            (i32.const 8)) (i32.const 0)) (then unreachable))
      (local.set $set (call $wsnew))
      (call $join (local.get $r) (local.get $set))
      (if (local.get $sibling) (then (call $later (call $tnew (i32.const 0) (i32.const 0)))))
      (i32.store (i32.const 108) (i32.load (i32.const 104)))
      (local.get $set))
    ;; Event code, sibling-ran before, sibling-ran at return, spins during, value.
    (func $report (param $code i32) (param $before i32)
      (call $ret (local.get $code) (local.get $before) (i32.load (i32.const 100))
        (i32.sub (i32.load (i32.const 104)) (i32.load (i32.const 108))) (i32.load (i32.const 0))))
    (func (export "wait") (param $sibling i32) (local $set i32) (local $before i32)
      (local.set $set (call $pending (local.get $sibling)))
      (local.set $before (i32.load (i32.const 100)))
      (call $report (call $wait (local.get $set) (i32.const 16)) (local.get $before)))
    (func (export "wait-cb") (param $sibling i32) (result i32) (local $set i32)
      (local.set $set (call $pending (local.get $sibling)))
      (i32.store (i32.const 112) (i32.load (i32.const 100)))
      (i32.or (i32.const 2) (i32.shl (local.get $set) (i32.const 4)))) ;; WAIT
    (func (export "wait-cb-callback") (param $event i32) (param i32 i32) (result i32)
      (call $report (local.get $event) (i32.load (i32.const 112)))
      (i32.const 0)) ;; EXIT
    ;; Yields 50 times, counting its callbacks.
    (func (export "spin") (result i32) (i32.const 1))
    (func (export "spin-callback") (param i32 i32 i32) (result i32)
      (i32.store (i32.const 104) (i32.add (i32.load (i32.const 104)) (i32.const 1)))
      (if (result i32) (i32.lt_u (i32.load (i32.const 104)) (i32.const 50))
        (then (i32.const 1))
        (else (call $done) (i32.const 0))))
    ;; Sibling-ran | spins when the wait began << 8 | spins so far << 16.
    (func (export "probe") (result i32)
      (i32.or (i32.load (i32.const 100)) (i32.or
        (i32.shl (i32.load (i32.const 108)) (i32.const 8))
        (i32.shl (i32.load (i32.const 104)) (i32.const 16))))))
  (core instance $i (instantiate $m (with "" (instance
    (export "mem" (memory $memory)) (export "t" (table $b "t"))
    (export "fnew" (func $fnew)) (export "fread" (func $fread)) (export "fwrite" (func $fwrite))
    (export "wsnew" (func $wsnew)) (export "join" (func $join)) (export "wait" (func $wait))
    (export "tnew" (func $tnew)) (export "later" (func $later))
    (export "ret" (func $ret)) (export "done" (func $done))))))
  (func (export "wait") async (param "sibling" bool) (result $report)
    (canon lift (core func $i "wait") async))
  (func (export "wait-cb") async (param "sibling" bool) (result $report)
    (canon lift (core func $i "wait-cb") async (callback (core func $i "wait-cb-callback"))))
  (func (export "spin") async
    (canon lift (core func $i "spin") async (callback (core func $i "spin-callback"))))
  (func (export "probe") (result u32) (canon lift (core func $i "probe"))))"#;

/// What the waiting task saw on return, and what had run once everything settled.
#[derive(Debug, PartialEq)]
struct Seen {
    code: u32,
    sibling_before: u32,
    sibling_at_return: u32,
    spins_during: u32,
    value: u32,
    sibling_later: u32,
    spins_at_wait: u32,
    spins_later: u32,
}

type Report = ((u32, u32, u32, u32, u32),);

/// Wait in `export`, with a ready sibling thread and, if `spin`, a task already yielding.
fn run(export: &str, sibling: bool, spin: bool) -> Result<Seen> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, wat::parse_str(GUEST)?)?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let wait = instance.get_typed_func::<(bool,), Report>(&mut store, export)?;
        let spinner = instance.get_typed_func::<(), ()>(&mut store, "spin")?;
        let probe = instance.get_typed_func::<(), (u32,)>(&mut store, "probe")?;
        let (((code, sibling_before, sibling_at_return, spins_during, value),), (later,)) = store
            .run_concurrent(async |a| {
                let report = if spin {
                    let (s, w) = futures::join!(
                        spinner.call_concurrent(a, ()),
                        wait.call_concurrent(a, (sibling,))
                    );
                    s?;
                    w?
                } else {
                    wait.call_concurrent(a, (sibling,)).await?
                };
                wasmtime::error::Ok((report, probe.call_concurrent(a, ()).await?))
            })
            .await??;
        Ok(Seen {
            code,
            sibling_before,
            sibling_at_return,
            spins_during,
            value,
            sibling_later: later & 0xff,
            spins_at_wait: (later >> 8) & 0xff,
            spins_later: later >> 16,
        })
    })
}

const CASES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

#[test]
fn a_pending_event_returns_the_wait_at_once() {
    for export in ["wait", "wait-cb"] {
        for (sibling, spin) in CASES {
            let seen = run(export, sibling, spin).unwrap();
            let case = format!("{export} sibling={sibling} spin={spin}: {seen:?}");
            assert_eq!(
                (seen.code, seen.value),
                (4, 42),
                "FUTURE_READ with the value, {case}"
            );
            assert_eq!(seen.sibling_before, 0, "{case}");
            assert_eq!(
                seen.sibling_at_return, 0,
                "the sibling ran during the wait, {case}"
            );
            assert_eq!(
                seen.spins_during, 0,
                "the spinner ran during the wait, {case}"
            );
        }
    }
}

/// The competing work was live: the spinner was mid-flight when the wait began and
/// finished afterwards, and once the spinner's yields hand the scheduler a turn, the
/// ready sibling runs. So the zeros above come from the wait, not from absent work.
#[test]
fn the_competing_work_runs_after_the_wait() {
    for export in ["wait", "wait-cb"] {
        for (sibling, spin) in CASES.into_iter().filter(|&(_, spin)| spin) {
            let seen = run(export, sibling, spin).unwrap();
            let case = format!("{export} sibling={sibling}: {seen:?}");
            assert!(seen.spins_at_wait < 50, "the spinner had finished, {case}");
            assert_eq!(seen.spins_later, 50, "{case}");
            assert_eq!(seen.sibling_later, sibling as u32, "{case}");
        }
    }
}
