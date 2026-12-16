//! Spike S1 of docs/p3-thin-abi.md: can a sync hook resolve a parked call before it
//! returns? A proxy component parks an async `get` on an internal future. The guest
//! async-calls `get`, then calls the proxy's sync `deliver` hook, which writes the future and
//! tries to run the parked task, then polls for the subtask at once. The poll must see
//! `get` RETURNED with the delivered value.
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const PROXY: &str = r#"(component $proxy
    (core module $mem (memory (export "mem") 1))
    (core instance $mem (instantiate $mem))
    (alias core export $mem "mem" (core memory $memory))
    (type $fut (future u32))
    (canon future.new $fut (core func $fnew))
    (canon future.read $fut async (memory $memory) (core func $fread))
    (canon future.write $fut async (memory $memory) (core func $fwrite))
    (canon future.drop-readable $fut (core func $dropr))
    (canon waitable-set.new (core func $wsnew))
    (canon waitable.join (core func $join))
    (canon waitable-set.wait (memory $memory) (core func $wait))
    (canon task.return (result u32) (core func $ret))
    (canon thread.yield (core func $yield))
    THREAD_BUILTINS
    (core module $m
      (import "" "mem" (memory 1))
      (import "" "fnew" (func $fnew (result i64)))
      (import "" "fread" (func $fread (param i32 i32) (result i32)))
      (import "" "fwrite" (func $fwrite (param i32 i32) (result i32)))
      (import "" "dropr" (func $dropr (param i32)))
      (import "" "wsnew" (func $wsnew (result i32)))
      (import "" "join" (func $join (param i32 i32)))
      (import "" "wait" (func $wait (param i32 i32) (result i32)))
      (import "" "ret" (func $ret (param i32)))
      (import "" "yield" (func $yield (result i32)))
      (import "" "index" (func $index (result i32)))
      (import "" "promote" (func $promote (param i32) (result i32)))
      (global $r (mut i32) (i32.const 0))
      (global $w (mut i32) (i32.const 0))
      (global $thread (mut i32) (i32.const 0))
      (global $done (mut i32) (i32.const 0))
      ;; Park: start a read on a fresh future and remember the waiting thread.
      (func $park (result i32) (local $ends i64) (local $set i32)
        (local.set $ends (call $fnew))
        (global.set $r (i32.wrap_i64 (local.get $ends)))
        (global.set $w (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
        (if (i32.ne (call $fread (global.get $r) (i32.const 0)) (i32.const -1)) (then unreachable))
        (local.set $set (call $wsnew))
        (call $join (global.get $r) (local.get $set))
        (global.set $thread (call $index))
        (local.get $set))
      (func $finish
        (call $ret (i32.load (i32.const 0)))
        (call $dropr (global.get $r))
        (global.set $done (i32.const 1)))
      (func (export "get-cb") (result i32)
        (i32.or (i32.const 2) (i32.shl (call $park) (i32.const 4)))) ;; WAIT on the set
      (func (export "get-cb-callback") (param $event i32) (param i32 i32) (result i32)
        (if (i32.ne (local.get $event) (i32.const 4)) (then unreachable)) ;; FUTURE_READ
        (call $finish)
        (i32.const 0)) ;; EXIT
      (func (export "get-stackful")
        (if (i32.ne (call $wait (call $park) (i32.const 16)) (i32.const 4)) (then unreachable))
        (call $finish))
      ;; The hook. Returns 100 * done + the switches it tried.
      (func (export "deliver") (param $v i32) (param $how i32) (result i32) (local $n i32)
        (i32.store (i32.const 8) (local.get $v))
        (if (i32.ne (call $fwrite (global.get $w) (i32.const 8)) (i32.const 0)) (then unreachable))
        (if (i32.eq (local.get $how) (i32.const 1)) (then
          (drop (call $promote (global.get $thread)))
          (local.set $n (i32.const 1))))
        (if (i32.eq (local.get $how) (i32.const 2)) (then
          (block $out (loop $again
            (br_if $out (global.get $done))
            (br_if $out (i32.ge_u (local.get $n) (i32.const 10)))
            (drop (call $yield))
            (local.set $n (i32.add (local.get $n) (i32.const 1)))
            (br $again)))))
        (i32.add (i32.mul (global.get $done) (i32.const 100)) (local.get $n))))
    (core instance $i (instantiate $m (with "" (instance
      (export "mem" (memory $memory)) (export "fnew" (func $fnew)) (export "fread" (func $fread))
      (export "fwrite" (func $fwrite)) (export "dropr" (func $dropr)) (export "wsnew" (func $wsnew))
      (export "join" (func $join)) (export "wait" (func $wait)) (export "ret" (func $ret))
      (export "yield" (func $yield)) (export "index" (func $index))
      (export "promote" (func $promote))))))
    (func (export "get-cb") async (result u32)
      (canon lift (core func $i "get-cb") async (callback (core func $i "get-cb-callback"))))
    (func (export "get-stackful") async (result u32)
      (canon lift (core func $i "get-stackful") async))
    (func (export "deliver") (param "v" u32) (param "how" u32) (result u32)
      (canon lift (core func $i "deliver"))))"#;

const THREADS: &str = r#"(canon thread.index (core func $index))
    (canon thread.yield-then-promote (core func $promote))"#;

const GUEST_THREADS: &str = r#"(core type $start (func (param i32)))
    (canon thread.new-indirect $start (core table $tbl "t") (core func $tnew))
    (canon thread.resume-later (core func $later))"#;

const GUEST_NO_THREADS: &str = r#"(core module $stub
      (func (export "tnew") (param i32 i32) (result i32) unreachable)
      (func (export "later") (param i32) unreachable))
    (core instance $gstub (instantiate $stub))
    (alias core export $gstub "tnew" (core func $tnew))
    (alias core export $gstub "later" (core func $later))"#;

// Without the threads feature: no index, and promotion is never tried.
const NO_THREADS: &str = r#"(core module $stub
      (func (export "index") (result i32) i32.const 0)
      (func (export "promote") (param i32) (result i32) unreachable))
    (core instance $stub (instantiate $stub))
    (alias core export $stub "index" (core func $index))
    (alias core export $stub "promote" (core func $promote))"#;

const GUEST: &str = r#"(component $guest
    (import "get" (func $get async (result u32)))
    (import "deliver" (func $deliver (param "v" u32) (param "how" u32) (result u32)))
    (core module $mem (memory (export "mem") 1))
    (core instance $mem (instantiate $mem))
    (alias core export $mem "mem" (core memory $memory))
    (canon lower (func $get) async (memory $memory) (core func $get))
    (canon lower (func $deliver) (core func $deliver))
    (canon waitable-set.new (core func $wsnew))
    (canon waitable.join (core func $join))
    (canon waitable-set.poll (memory $memory) (core func $poll))
    (canon thread.yield (core func $yield))
    (core module $tbl (table (export "t") 1 funcref))
    (core instance $tbl (instantiate $tbl))
    GUEST_THREADS
    (type $report (tuple u32 u32 u32 u32 u32 u32))
    (canon task.return (result $report) (core func $ret))
    (core module $m
      (import "" "mem" (memory 1))
      (import "" "get" (func $get (param i32) (result i32)))
      (import "" "deliver" (func $deliver (param i32 i32) (result i32)))
      (import "" "wsnew" (func $wsnew (result i32)))
      (import "" "join" (func $join (param i32 i32)))
      (import "" "poll" (func $poll (param i32 i32) (result i32)))
      (import "" "ret" (func $ret (param i32 i32 i32 i32 i32 i32)))
      (import "" "t" (table 1 funcref))
      (import "" "tnew" (func $tnew (param i32 i32) (result i32)))
      (import "" "later" (func $later (param i32)))
      (import "" "yield" (func $yield (result i32)))
      (elem (i32.const 0) $sibling)
      (func $sibling (param i32) (i32.store (i32.const 100) (i32.const 1)))
      ;; With bit 16 of `how`, a guest sibling thread is ready while the hook runs.
      (func (export "run") (param $how i32) (local $state i32) (local $set i32) (local $d i32) (local $code i32) (local $ran i32) (local $value i32)
        (if (i32.and (local.get $how) (i32.const 16)) (then
          (call $later (call $tnew (i32.const 0) (i32.const 0)))))
        (local.set $how (i32.and (local.get $how) (i32.const 15)))
        (local.set $state (call $get (i32.const 64)))
        (local.set $set (call $wsnew))
        (call $join (i32.shr_u (local.get $state) (i32.const 4)) (local.get $set))
        (local.set $d (call $deliver (i32.const 42) (local.get $how)))
        (local.set $ran (i32.load (i32.const 100)))
        (local.set $code (call $poll (local.get $set) (i32.const 16)))
        (local.set $value (i32.load (i32.const 64)))
        ;; The guest's own yield lets the sibling run: 2 if it ran only then.
        (drop (call $yield))
        (local.set $ran (i32.add (local.get $ran) (i32.mul (i32.const 2) (i32.load (i32.const 100)))))
        (call $ret (i32.and (local.get $state) (i32.const 15)) (local.get $d) (local.get $code)
          (i32.load (i32.const 20)) (local.get $value) (local.get $ran))))
    (core instance $i (instantiate $m (with "" (instance
      (export "mem" (memory $memory)) (export "get" (func $get)) (export "deliver" (func $deliver))
      (export "wsnew" (func $wsnew)) (export "join" (func $join)) (export "poll" (func $poll))
      (export "ret" (func $ret)) (export "t" (table $tbl "t"))
      (export "tnew" (func $tnew)) (export "later" (func $later)) (export "yield" (func $yield))))))
    (func (export "run") async (param "how" u32) (result $report)
      (canon lift (core func $i "run") async)))"#;

fn component(get: &str, threads: bool) -> String {
    let proxy = PROXY.replace(
        "THREAD_BUILTINS",
        if threads { THREADS } else { NO_THREADS },
    );
    let guest = GUEST.replace(
        "GUEST_THREADS",
        if threads {
            GUEST_THREADS
        } else {
            GUEST_NO_THREADS
        },
    );
    format!(
        r#"(component
  {proxy}
  {guest}
  (instance $p (instantiate $proxy))
  (instance $g (instantiate $guest
    (with "get" (func $p "{get}")) (with "deliver" (func $p "deliver"))))
  (export "run" (func $g "run")))"#
    )
}

/// What the guest saw: the call's first state, the hook's report (100 * done + switches
/// tried), the poll's event code, the subtask status, the delivered value, and when a ready
/// guest sibling ran: 1 during the hook, 2 only at the guest's own later yield.
#[derive(Debug, PartialEq)]
struct Seen {
    started: u32,
    hook: u32,
    poll: u32,
    status: u32,
    value: u32,
    sibling_ran: u32,
}

fn run(get: &str, threads: bool, how: u32) -> Result<Seen> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(threads);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, wat::parse_str(component(get, threads))?)?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        type Report = ((u32, u32, u32, u32, u32, u32),);
        let run = instance.get_typed_func::<(u32,), Report>(&mut store, "run")?;
        let ((started, hook, poll, status, value, sibling_ran),) = store
            .run_concurrent(async |a| run.call_concurrent(a, (how,)).await)
            .await??;
        Ok(Seen {
            started,
            hook,
            poll,
            status,
            value,
            sibling_ran,
        })
    })
}

const NONE: u32 = 0;
const PROMOTE: u32 = 1;
const YIELD_LOOP: u32 = 2;
const SIBLING: u32 = 16;

#[test]
fn without_a_switch_the_poll_misses_the_delivery() -> Result<()> {
    for get in ["get-cb", "get-stackful"] {
        for threads in [true, false] {
            let seen = run(get, threads, NONE)?;
            assert_eq!(
                (seen.started, seen.hook, seen.poll),
                (1, 0, 0),
                "{get}: {seen:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn one_switch_in_the_hook_returns_the_parked_call() -> Result<()> {
    for get in ["get-cb", "get-stackful"] {
        for (threads, how) in [(true, PROMOTE), (true, YIELD_LOOP), (false, YIELD_LOOP)] {
            let seen = run(get, threads, how)?;
            println!("{get} threads={threads} how={how}: {seen:?}");
            // STARTED, done after one switch, SUBTASK event, RETURNED, the value.
            let expected = Seen {
                started: 1,
                hook: 101,
                poll: 1,
                status: 2,
                value: 42,
                sibling_ran: 0,
            };
            assert_eq!(seen, expected, "{get} threads={threads} how={how}");
        }
    }
    Ok(())
}

#[test]
fn the_hook_switch_never_runs_guest_code() -> Result<()> {
    for get in ["get-cb", "get-stackful"] {
        for how in [PROMOTE, YIELD_LOOP] {
            let seen = run(get, true, how | SIBLING)?;
            assert_eq!(seen.value, 42, "{get} how={how}: {seen:?}");
            // The ready sibling waits for the guest's own yield.
            assert_eq!(seen.sibling_ran, 2, "{get} how={how}: {seen:?}");
        }
    }
    Ok(())
}
