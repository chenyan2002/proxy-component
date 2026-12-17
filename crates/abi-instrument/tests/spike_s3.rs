//! Spike S3 of docs/p3-thin-abi.md: are an async import's results in the caller's memory by
//! the time the guest sees its `RETURNED` event? The callee is callback-lifted and yields `n`
//! times before `task.return`, so the guest's async lowering starts the call (STARTED) and
//! the result arrives later. The guest fills the result area with a sentinel first, then sees
//! the event three ways: a stackful `waitable-set.wait`, a `waitable-set.poll` loop with
//! `thread.yield` between polls, and a callback. Results are a `u32`, a `string` (which the
//! caller's `realloc` places), and a `future<u32>` (a handle in the caller's table).
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const SENTINEL: u32 = 0x7777;

const GUEST: &str = r#"(component
  (component $c
    (type $f (future u32))
    (core module $base (memory (export "mem") 1) (data (i32.const 0) "hello"))
    (core instance $b (instantiate $base))
    (alias core export $b "mem" (core memory $memory))
    (canon task.return (result u32) (core func $rn))
    (canon task.return (result string) (memory $memory) (core func $rt))
    (canon task.return (result $f) (core func $rf))
    (canon future.new $f (core func $fnew))
    (core module $m
      (import "" "rn" (func $rn (param i32)))
      (import "" "rt" (func $rt (param i32 i32)))
      (import "" "rf" (func $rf (param i32)))
      (import "" "fnew" (func $fnew (result i64)))
      (global $left (mut i32) (i32.const 0))
      (global $n (mut i32) (i32.const 0))
      (global $kind (mut i32) (i32.const 0))
      (func $finish
        (if (i32.eq (global.get $kind) (i32.const 0))
          (then (call $rn (i32.mul (global.get $n) (i32.const 10)))))
        (if (i32.eq (global.get $kind) (i32.const 1))
          (then (call $rt (i32.const 0) (i32.const 5))))
        (if (i32.eq (global.get $kind) (i32.const 2))
          (then (call $rf (i32.wrap_i64 (call $fnew))))))
      ;; Yields until `left` runs out, then returns.
      (func $step (result i32)
        (if (result i32) (i32.eqz (global.get $left))
          (then (call $finish) (i32.const 0)) ;; EXIT
          (else (global.set $left (i32.sub (global.get $left) (i32.const 1))) (i32.const 1)))) ;; YIELD
      (func $start (param $n i32) (param $kind i32) (result i32)
        (global.set $n (local.get $n))
        (global.set $left (local.get $n))
        (global.set $kind (local.get $kind))
        (call $step))
      (func (export "num") (param i32) (result i32) (call $start (local.get 0) (i32.const 0)))
      (func (export "text") (param i32) (result i32) (call $start (local.get 0) (i32.const 1)))
      (func (export "fut") (param i32) (result i32) (call $start (local.get 0) (i32.const 2)))
      (func (export "cb") (param i32 i32 i32) (result i32) (call $step)))
    (core instance $i (instantiate $m (with "" (instance
      (export "rn" (func $rn)) (export "rt" (func $rt)) (export "rf" (func $rf))
      (export "fnew" (func $fnew))))))
    (func (export "num") async (param "n" u32) (result u32)
      (canon lift (core func $i "num") async (callback (core func $i "cb"))))
    (func (export "text") async (param "n" u32) (result string)
      (canon lift (core func $i "text") async (memory $memory) (callback (core func $i "cb"))))
    (func (export "fut") async (param "n" u32) (result $f)
      (canon lift (core func $i "fut") async (callback (core func $i "cb")))))

  (component $g
    (type $f (future u32))
    (import "num" (func $num async (param "n" u32) (result u32)))
    (import "text" (func $text async (param "n" u32) (result string)))
    (import "fut" (func $fut async (param "n" u32) (result $f)))
    ;; mem[200]: the caller's realloc calls.
    (core module $base
      (memory (export "mem") 1)
      (global $next (mut i32) (i32.const 4096))
      (func (export "realloc") (param i32 i32 i32 i32) (result i32) (local $p i32)
        (i32.store (i32.const 200) (i32.add (i32.load (i32.const 200)) (i32.const 1)))
        (local.set $p (global.get $next))
        (global.set $next (i32.add (global.get $next) (local.get 3)))
        (local.get $p)))
    (core instance $b (instantiate $base))
    (alias core export $b "mem" (core memory $memory))
    (alias core export $b "realloc" (core func $realloc))
    (canon lower (func $num) async (memory $memory) (core func $num))
    (canon lower (func $text) async (memory $memory) (realloc $realloc) (core func $text))
    (canon lower (func $fut) async (memory $memory) (core func $fut))
    (canon waitable-set.new (core func $wsnew))
    (canon waitable.join (core func $join))
    (canon waitable-set.wait (memory $memory) (core func $wait))
    (canon waitable-set.poll (memory $memory) (core func $poll))
    (canon thread.yield (core func $yield))
    (canon subtask.drop (core func $sdrop))
    (canon future.drop-readable $f (core func $fdrop))
    (type $report (tuple u32 u32 u32 u32 u32))
    (canon task.return (result $report) (core func $ret))
    (core module $m
      (import "" "mem" (memory 1))
      (import "" "num" (func $num (param i32 i32) (result i32)))
      (import "" "text" (func $text (param i32 i32) (result i32)))
      (import "" "fut" (func $fut (param i32 i32) (result i32)))
      (import "" "wsnew" (func $wsnew (result i32)))
      (import "" "join" (func $join (param i32 i32)))
      (import "" "wait" (func $wait (param i32 i32) (result i32)))
      (import "" "poll" (func $poll (param i32 i32) (result i32)))
      (import "" "yield" (func $yield (result i32)))
      (import "" "sdrop" (func $sdrop (param i32)))
      (import "" "fdrop" (func $fdrop (param i32)))
      (import "" "ret" (func $ret (param i32 i32 i32 i32 i32)))
      ;; The result area is mem[0..8]; events land at mem[16..24]. Callback state: mem[40]
      ;; the subtask, mem[44] the call's state, mem[48] the result area before the wait.
      (func $call (param $which i32) (param $n i32) (result i32)
        (i32.store (i32.const 0) (i32.const 0x7777))
        (i32.store (i32.const 4) (i32.const 0x7777))
        (if (result i32) (i32.eqz (local.get $which))
          (then (call $num (local.get $n) (i32.const 0)))
          (else (if (result i32) (i32.eq (local.get $which) (i32.const 1))
            (then (call $text (local.get $n) (i32.const 0)))
            (else (call $fut (local.get $n) (i32.const 0)))))))
      ;; A summary of the result area: the u32, the string's length << 8 | its first byte,
      ;; or the future handle, after dropping it (a trap if it is not a live handle).
      (func $result (param $which i32) (result i32)
        (if (result i32) (i32.eqz (local.get $which))
          (then (i32.load (i32.const 0)))
          (else (if (result i32) (i32.eq (local.get $which) (i32.const 1))
            (then (if (result i32) (i32.eq (i32.load (i32.const 4)) (i32.const 0x7777))
              (then (i32.const 0x7777))
              (else (i32.or (i32.shl (i32.load (i32.const 4)) (i32.const 8))
                (i32.load8_u (i32.load (i32.const 0)))))))
            (else (if (result i32) (i32.eq (i32.load (i32.const 0)) (i32.const 0x7777))
              (then (i32.const 0x7777))
              (else (call $fdrop (i32.load (i32.const 0))) (i32.load (i32.const 0)))))))))
      ;; (state at the call, result area before the wait, event code, event payload, result
      ;; area after the event). For `text`, "before" is the realloc calls instead.
      (func (export "wait") (param $which i32) (param $n i32)
        (local $status i32) (local $set i32) (local $before i32) (local $code i32)
        (local.set $status (call $call (local.get $which) (local.get $n)))
        (if (i32.ne (i32.and (local.get $status) (i32.const 0xf)) (i32.const 1)) (then
          (call $ret (i32.and (local.get $status) (i32.const 0xf)) (i32.const 0) (i32.const 0)
            (i32.const 0) (call $result (local.get $which)))
          (return)))
        (local.set $set (call $wsnew))
        (call $join (i32.shr_u (local.get $status) (i32.const 4)) (local.get $set))
        (local.set $before (if (result i32) (i32.eq (local.get $which) (i32.const 1))
          (then (i32.load (i32.const 200))) (else (call $result (local.get $which)))))
        (local.set $code (call $wait (local.get $set) (i32.const 16)))
        (call $sdrop (i32.shr_u (local.get $status) (i32.const 4)))
        (call $ret (i32.const 1) (local.get $before) (local.get $code) (i32.load (i32.const 20))
          (call $result (local.get $which))))
      ;; (state at the call, polls before the result area changed, event code, polls before
      ;; the event, result area after the event). 0xffff: it never changed before the event.
      (func (export "poll") (param $n i32)
        (local $status i32) (local $set i32) (local $k i32) (local $changed i32) (local $code i32)
        (local.set $changed (i32.const 0xffff))
        (local.set $status (call $call (i32.const 0) (local.get $n)))
        (if (i32.ne (i32.and (local.get $status) (i32.const 0xf)) (i32.const 1)) (then unreachable))
        (local.set $set (call $wsnew))
        (call $join (i32.shr_u (local.get $status) (i32.const 4)) (local.get $set))
        (block $out (loop $l
          (if (i32.and (i32.eq (local.get $changed) (i32.const 0xffff))
                (i32.ne (i32.load (i32.const 0)) (i32.const 0x7777)))
            (then (local.set $changed (local.get $k))))
          (local.set $code (call $poll (local.get $set) (i32.const 16)))
          (br_if $out (local.get $code))
          (if (i32.gt_u (local.get $k) (i32.const 1000)) (then unreachable))
          (drop (call $yield))
          (local.set $k (i32.add (local.get $k) (i32.const 1)))
          (br $l)))
        (call $sdrop (i32.shr_u (local.get $status) (i32.const 4)))
        (call $ret (i32.const 1) (local.get $changed) (local.get $code) (local.get $k)
          (i32.load (i32.const 0))))
      ;; As "wait", seen in a callback.
      (func (export "cb") (param $which i32) (param $n i32) (result i32)
        (local $status i32) (local $set i32)
        (i32.store (i32.const 52) (local.get $which))
        (local.set $status (call $call (local.get $which) (local.get $n)))
        (if (i32.ne (i32.and (local.get $status) (i32.const 0xf)) (i32.const 1)) (then
          (call $ret (i32.and (local.get $status) (i32.const 0xf)) (i32.const 0) (i32.const 0)
            (i32.const 0) (call $result (local.get $which)))
          (return (i32.const 0)))) ;; EXIT
        (local.set $set (call $wsnew))
        (call $join (i32.shr_u (local.get $status) (i32.const 4)) (local.get $set))
        (i32.store (i32.const 40) (i32.shr_u (local.get $status) (i32.const 4)))
        (i32.store (i32.const 48) (if (result i32) (i32.eq (local.get $which) (i32.const 1))
          (then (i32.load (i32.const 200))) (else (call $result (local.get $which)))))
        (i32.or (i32.const 2) (i32.shl (local.get $set) (i32.const 4)))) ;; WAIT
      (func (export "cb-callback") (param $code i32) (param i32) (param $payload i32) (result i32)
        (call $sdrop (i32.load (i32.const 40)))
        (call $ret (i32.const 1) (i32.load (i32.const 48)) (local.get $code) (local.get $payload)
          (call $result (i32.load (i32.const 52))))
        (i32.const 0)) ;; EXIT
      ;; The caller's realloc calls so far.
      (func (export "reallocs") (result i32) (i32.load (i32.const 200))))
    (core instance $i (instantiate $m (with "" (instance
      (export "mem" (memory $memory))
      (export "num" (func $num)) (export "text" (func $text)) (export "fut" (func $fut))
      (export "wsnew" (func $wsnew)) (export "join" (func $join)) (export "wait" (func $wait))
      (export "poll" (func $poll)) (export "yield" (func $yield)) (export "sdrop" (func $sdrop))
      (export "fdrop" (func $fdrop)) (export "ret" (func $ret))))))
    (func (export "wait") async (param "which" u32) (param "n" u32) (result $report)
      (canon lift (core func $i "wait") async))
    (func (export "poll") async (param "n" u32) (result $report)
      (canon lift (core func $i "poll") async))
    (func (export "cb") async (param "which" u32) (param "n" u32) (result $report)
      (canon lift (core func $i "cb") async (callback (core func $i "cb-callback"))))
    (func (export "reallocs") (result u32) (canon lift (core func $i "reallocs"))))

  (instance $c (instantiate $c))
  (instance $g (instantiate $g
    (with "num" (func $c "num")) (with "text" (func $c "text")) (with "fut" (func $c "fut"))))
  (export "wait" (func $g "wait"))
  (export "poll" (func $g "poll"))
  (export "cb" (func $g "cb"))
  (export "reallocs" (func $g "reallocs")))"#;

type Report = (u32, u32, u32, u32, u32);

const NUM: u32 = 0;
const TEXT: u32 = 1;
const FUT: u32 = 2;
const STARTED: u32 = 1;
const RETURNED: u32 = 2;
const EVENT_SUBTASK: u32 = 1;
/// The `text` result's summary: length 5 << 8 | 'h'.
const HELLO: u32 = (5 << 8) | b'h' as u32;

/// Calls `export` with `args` and returns its report.
fn run(export: &str, args: &[u32]) -> Result<Report> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, wat::parse_str(GUEST)?)?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    let args = args.to_vec();
    let export = export.to_string();
    futures::executor::block_on(async move {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let report = match args[..] {
            [n] => {
                let f = instance.get_typed_func::<(u32,), (Report,)>(&mut store, &export)?;
                store
                    .run_concurrent(async move |a| f.call_concurrent(a, (n,)).await)
                    .await??
            }
            [which, n] => {
                let f = instance.get_typed_func::<(u32, u32), (Report,)>(&mut store, &export)?;
                store
                    .run_concurrent(async move |a| f.call_concurrent(a, (which, n)).await)
                    .await??
            }
            _ => unreachable!(),
        };
        Ok(report.0)
    })
}

/// A stackful wait and a callback both see the result in memory when RETURNED arrives,
/// and not before it was waited for.
#[test]
fn results_are_in_memory_at_returned() {
    for export in ["wait", "cb"] {
        for (which, expected) in [(NUM, 30), (TEXT, HELLO)] {
            let (state, before, code, payload, after) = run(export, &[which, 3]).unwrap();
            let case = format!("{export} which={which}");
            assert_eq!(state, STARTED, "{case}");
            assert_eq!((code, payload), (EVENT_SUBTASK, RETURNED), "{case}");
            assert_eq!(after, expected, "{case}");
            if which == TEXT {
                assert_eq!(
                    before, 0,
                    "the caller's realloc ran before the wait, {case}"
                );
            } else {
                assert_eq!(before, SENTINEL, "the result came before the wait, {case}");
            }
        }
    }
}

/// A handle result is a live handle in the caller's table at RETURNED: dropping it works.
#[test]
fn a_handle_result_is_live_at_returned() {
    for export in ["wait", "cb"] {
        let (state, before, code, payload, after) = run(export, &[FUT, 3]).unwrap();
        assert_eq!(state, STARTED, "{export}");
        assert_eq!(before, SENTINEL, "{export}");
        assert_eq!((code, payload), (EVENT_SUBTASK, RETURNED), "{export}");
        assert_ne!(after, SENTINEL, "{export}");
        assert_ne!(after, 0, "{export}");
    }
}

/// When the call returns at once, the result is there as the lowering returns.
#[test]
fn an_immediate_return_writes_the_result_at_once() {
    for (which, expected) in [(NUM, 0), (TEXT, HELLO)] {
        let (state, .., after) = run("wait", &[which, 0]).unwrap();
        assert_eq!((state, after), (RETURNED, expected), "which={which}");
    }
    let (state, .., after) = run("wait", &[FUT, 0]).unwrap();
    assert_eq!(state, RETURNED);
    assert_ne!(after, SENTINEL);
}

/// Polling between yields: the result area changes no later than the poll that returns
/// the event. Prints when each happened.
#[test]
fn the_result_is_written_no_later_than_the_event() {
    for n in [1, 3, 10] {
        let (state, changed, code, polls, after) = run("poll", &[n]).unwrap();
        eprintln!("n={n}: result area changed before poll {changed}, event at poll {polls}");
        assert_eq!(state, STARTED);
        assert_eq!(code, EVENT_SUBTASK);
        assert_eq!(after, n * 10);
        assert!(changed <= polls, "n={n}: changed {changed}, event {polls}");
    }
}
