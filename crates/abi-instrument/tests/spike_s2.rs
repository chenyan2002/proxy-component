//! Spike S2 of docs/p3-thin-abi.md: a view of a signature replaces each `stream` and
//! `future` with a one-field record `slot { slot: u32 }`. Does the view flatten exactly as the
//! original, so that an adapter can pass a lowering's own core parameters to the view hook
//! unchanged? And does calling the view move no handle, so the guest still owns every end?
//!
//! The guest imports each original function and its view from the proxy, and one core module
//! imports both lowerings at the same core type, so a flattening mismatch fails
//! instantiation. The guest calls each view with the core values it would pass the original,
//! then still uses every end: it moves them with the originals or drops them, which traps if
//! a view had moved one. Spilled forms are passed as `(ptr, 1)` to a `list` of the view: an
//! async lowering's parameters past four flat values, and an async lowering's result area.
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const GUEST: &str = r#"(component
  (component $p
    (type $s (stream u8))
    (type $slot (record (field "slot" u32)))
    (export $slot' "slot" (type $slot))
    (core module $base
      (memory (export "mem") 1)
      (global $next (mut i32) (i32.const 8192))
      (func (export "realloc") (param i32 i32 i32 i32) (result i32) (local $p i32)
        (local.set $p (i32.and (i32.add (global.get $next) (i32.sub (local.get 2) (i32.const 1)))
          (i32.sub (i32.const 0) (local.get 2))))
        (global.set $next (i32.add (local.get $p) (local.get 3)))
        (local.get $p)))
    (core instance $b (instantiate $base))
    (alias core export $b "mem" (core memory $memory))
    (alias core export $b "realloc" (core func $realloc))
    (canon stream.new $s (core func $snew))
    (canon stream.drop-readable $s (core func $sdropr))
    (canon stream.drop-writable $s (core func $sdropw))
    (canon task.return (core func $done))
    (canon task.return (result $s) (core func $rets))
    (core module $m
      (import "" "mem" (memory 1))
      (import "" "snew" (func $snew (result i64)))
      (import "" "sdropr" (func $sdropr (param i32)))
      (import "" "sdropw" (func $sdropw (param i32)))
      (import "" "done" (func $done))
      (import "" "rets" (func $rets (param i32)))
      ;; The log: u32s from 1024, mem[1020] the count.
      (func $log (param i32)
        (i32.store (i32.add (i32.const 1024) (i32.shl (i32.load (i32.const 1020)) (i32.const 2)))
          (local.get 0))
        (i32.store (i32.const 1020) (i32.add (i32.load (i32.const 1020)) (i32.const 1))))
      (func $log-list (param $ptr i32) (param $n i32) (local $k i32)
        (block $out (loop $l
          (br_if $out (i32.ge_u (local.get $k) (local.get $n)))
          (call $log (i32.load (i32.add (local.get $ptr) (i32.shl (local.get $k) (i32.const 2)))))
          (local.set $k (i32.add (local.get $k) (i32.const 1)))
          (br $l))))
      ;; Each entry starts with a tag.
      (func (export "view") (param i32 i32)
        (call $log (i32.const 1)) (call $log (local.get 0)) (call $log (local.get 1)))
      (func (export "view-opt") (param i32 i32)
        (call $log (i32.const 2)) (call $log (local.get 0)) (call $log (local.get 1)))
      (func (export "view-res") (param i32 i32 i32)
        (call $log (i32.const 3)) (call $log (local.get 0))
        (if (i32.eqz (local.get 0))
          (then (call $log (local.get 1)))
          (else (call $log (local.get 2)) (call $log (i32.load8_u (local.get 1))))))
      (func (export "view-list") (param i32 i32)
        (call $log (i32.const 4)) (call $log (local.get 1))
        (call $log-list (local.get 0) (local.get 1)))
      ;; One five-field tuple: 20 bytes.
      (func (export "view-params") (param i32 i32)
        (call $log (i32.const 5)) (call $log (local.get 1))
        (call $log-list (local.get 0) (i32.mul (local.get 1) (i32.const 5))))
      (func (export "view-ret") (param i32 i32)
        (call $log (i32.const 6)) (call $log (local.get 1))
        (call $log-list (local.get 0) (local.get 1)))
      ;; The originals that take an end: log the proxy's own handle for it, and drop it.
      (func (export "send") (param i32 i32)
        (call $log (i32.const 7)) (call $log (local.get 0)) (call $log (local.get 1))
        (call $sdropr (local.get 0)))
      (func (export "send5") (param i32 i32 i32 i32 i32) (result i32)
        (call $log (i32.const 8))
        (call $log (local.get 0)) (call $log (local.get 1)) (call $log (local.get 2))
        (call $log (local.get 3)) (call $log (local.get 4))
        (call $sdropr (local.get 4))
        (call $done)
        (i32.const 0)) ;; EXIT
      (func (export "get") (result i32) (local $ends i64)
        (local.set $ends (call $snew))
        (call $rets (i32.wrap_i64 (local.get $ends)))
        (call $sdropw (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
        (i32.const 0)) ;; EXIT
      (func (export "unused") (param i32 i32 i32) (result i32) unreachable)
      (func (export "never2") (param i32 i32) unreachable)
      (func (export "never3") (param i32 i32 i32) unreachable)
      (func (export "log") (result i32)
        (i32.store (i32.const 900) (i32.const 1024))
        (i32.store (i32.const 904) (i32.load (i32.const 1020)))
        (i32.const 900)))
    (core instance $i (instantiate $m (with "" (instance
      (export "mem" (memory $memory)) (export "snew" (func $snew))
      (export "sdropr" (func $sdropr)) (export "sdropw" (func $sdropw))
      (export "done" (func $done)) (export "rets" (func $rets))))))
    (func (export "view") (param "s" $slot') (param "x" u32)
      (canon lift (core func $i "view")))
    (func (export "view-opt") (param "s" (option $slot'))
      (canon lift (core func $i "view-opt")))
    (func (export "view-res") (param "s" (result $slot' (error string)))
      (canon lift (core func $i "view-res") (memory $memory) (realloc $realloc)))
    (func (export "view-list") (param "s" (list $slot'))
      (canon lift (core func $i "view-list") (memory $memory) (realloc $realloc)))
    (func (export "view-params") (param "s" (list (tuple u32 u32 u32 u32 $slot')))
      (canon lift (core func $i "view-params") (memory $memory) (realloc $realloc)))
    (func (export "view-ret") (param "s" (list $slot'))
      (canon lift (core func $i "view-ret") (memory $memory) (realloc $realloc)))
    (func (export "send") (param "s" $s) (param "x" u32)
      (canon lift (core func $i "send")))
    (func (export "send-opt") (param "s" (option $s))
      (canon lift (core func $i "never2")))
    (func (export "send-res") (param "s" (result $s (error string)))
      (canon lift (core func $i "never3") (memory $memory) (realloc $realloc)))
    (func (export "send-list") (param "s" (list $s))
      (canon lift (core func $i "never2") (memory $memory) (realloc $realloc)))
    (func (export "send5") async
      (param "a" u32) (param "b" u32) (param "c" u32) (param "d" u32) (param "s" $s)
      (canon lift (core func $i "send5") async (callback (core func $i "unused"))))
    (func (export "get") async (result $s)
      (canon lift (core func $i "get") async (callback (core func $i "unused"))))
    (func (export "log") (result (list u32))
      (canon lift (core func $i "log") (memory $memory))))

  (component $g
    (type $s (stream u8))
    (type $slot0 (record (field "slot" u32)))
    (import "slot" (type $slot (eq $slot0)))
    (import "view" (func $view (param "s" $slot) (param "x" u32)))
    (import "view-opt" (func $view-opt (param "s" (option $slot))))
    (import "view-res" (func $view-res (param "s" (result $slot (error string)))))
    (import "view-list" (func $view-list (param "s" (list $slot))))
    (import "view-params" (func $view-params (param "s" (list (tuple u32 u32 u32 u32 $slot)))))
    (import "view-ret" (func $view-ret (param "s" (list $slot))))
    (import "send" (func $send (param "s" $s) (param "x" u32)))
    (import "send-opt" (func $send-opt (param "s" (option $s))))
    (import "send-res" (func $send-res (param "s" (result $s (error string)))))
    (import "send-list" (func $send-list (param "s" (list $s))))
    (import "send5" (func $send5 async
      (param "a" u32) (param "b" u32) (param "c" u32) (param "d" u32) (param "s" $s)))
    (import "get" (func $get async (result $s)))
    (core module $base
      (memory (export "mem") 1)
      (data (i32.const 700) "err"))
    (core instance $b (instantiate $base))
    (alias core export $b "mem" (core memory $memory))
    (canon lower (func $view) (core func $view))
    (canon lower (func $view-opt) (core func $view-opt))
    (canon lower (func $view-res) (memory $memory) (core func $view-res))
    (canon lower (func $view-list) (memory $memory) (core func $view-list))
    (canon lower (func $view-params) (memory $memory) (core func $view-params))
    (canon lower (func $view-ret) (memory $memory) (core func $view-ret))
    (canon lower (func $send) (core func $send))
    (canon lower (func $send-opt) (core func $send-opt))
    (canon lower (func $send-res) (memory $memory) (core func $send-res))
    (canon lower (func $send-list) (memory $memory) (core func $send-list))
    (canon lower (func $send5) async (memory $memory) (core func $send5))
    (canon lower (func $get) async (memory $memory) (core func $get))
    (canon stream.new $s (core func $snew))
    (canon stream.drop-readable $s (core func $sdropr))
    (canon stream.drop-writable $s (core func $sdropw))
    (canon task.return (result u32) (core func $ret))
    (core module $m
      (import "" "mem" (memory 1))
      ;; Each original and its view at one core type.
      (import "" "view" (func $view (param i32 i32)))
      (import "" "send" (func $send (param i32 i32)))
      (import "" "view-opt" (func $view-opt (param i32 i32)))
      (import "" "send-opt" (func $send-opt (param i32 i32)))
      (import "" "view-res" (func $view-res (param i32 i32 i32)))
      (import "" "send-res" (func $send-res (param i32 i32 i32)))
      (import "" "view-list" (func $view-list (param i32 i32)))
      (import "" "send-list" (func $send-list (param i32 i32)))
      ;; The spilled forms: an async lowering with more than four flat parameters takes a
      ;; pointer to them, and an async lowering's result goes to a pointer.
      (import "" "send5" (func $send5 (param i32) (result i32)))
      (import "" "view-params" (func $view-params (param i32 i32)))
      (import "" "get" (func $get (param i32) (result i32)))
      (import "" "view-ret" (func $view-ret (param i32 i32)))
      (import "" "snew" (func $snew (result i64)))
      (import "" "sdropr" (func $sdropr (param i32)))
      (import "" "sdropw" (func $sdropw (param i32)))
      (import "" "ret" (func $ret (param i32)))
      (func (export "run")
        (local $e1 i64) (local $e2 i64) (local $e3 i64) (local $r1 i32) (local $r2 i32)
        (local $r3 i32) (local $h i32)
        (local.set $e1 (call $snew)) (local.set $r1 (i32.wrap_i64 (local.get $e1)))
        (local.set $e2 (call $snew)) (local.set $r2 (i32.wrap_i64 (local.get $e2)))
        (local.set $e3 (call $snew)) (local.set $r3 (i32.wrap_i64 (local.get $e3)))
        ;; The views, called with the originals' core values.
        (call $view (local.get $r1) (i32.const 7))
        (call $view-opt (i32.const 1) (local.get $r1))
        (call $view-opt (i32.const 0) (i32.const 0))
        (call $view-res (i32.const 0) (local.get $r1) (i32.const 0))
        (call $view-res (i32.const 1) (i32.const 700) (i32.const 3))
        (i32.store (i32.const 300) (local.get $r1))
        (i32.store (i32.const 304) (local.get $r3))
        (call $view-list (i32.const 300) (i32.const 2))
        ;; send5's spilled parameters, viewed as one tuple, then the real call moves r2.
        (i32.store (i32.const 400) (i32.const 1))
        (i32.store (i32.const 404) (i32.const 2))
        (i32.store (i32.const 408) (i32.const 3))
        (i32.store (i32.const 412) (i32.const 4))
        (i32.store (i32.const 416) (local.get $r2))
        (call $view-params (i32.const 400) (i32.const 1))
        (if (i32.ne (call $send5 (i32.const 400)) (i32.const 2)) (then unreachable)) ;; RETURNED
        ;; get's result area, viewed as a one-element list.
        (if (i32.ne (call $get (i32.const 500)) (i32.const 2)) (then unreachable))
        (local.set $h (i32.load (i32.const 500)))
        (call $view-ret (i32.const 500) (i32.const 1))
        ;; Every end is still the guest's: these trap otherwise.
        (call $sdropr (local.get $h))
        (call $send (local.get $r1) (i32.const 7))
        (call $sdropr (local.get $r3))
        (call $sdropw (i32.wrap_i64 (i64.shr_u (local.get $e1) (i64.const 32))))
        (call $sdropw (i32.wrap_i64 (i64.shr_u (local.get $e2) (i64.const 32))))
        (call $sdropw (i32.wrap_i64 (i64.shr_u (local.get $e3) (i64.const 32))))
        (call $ret (i32.or (i32.or (local.get $r1) (i32.shl (local.get $r2) (i32.const 8)))
          (i32.or (i32.shl (local.get $r3) (i32.const 16)) (i32.shl (local.get $h) (i32.const 24)))))))
    (core instance $i (instantiate $m (with "" (instance
      (export "mem" (memory $memory))
      (export "view" (func $view)) (export "send" (func $send))
      (export "view-opt" (func $view-opt)) (export "send-opt" (func $send-opt))
      (export "view-res" (func $view-res)) (export "send-res" (func $send-res))
      (export "view-list" (func $view-list)) (export "send-list" (func $send-list))
      (export "send5" (func $send5)) (export "view-params" (func $view-params))
      (export "get" (func $get)) (export "view-ret" (func $view-ret))
      (export "snew" (func $snew)) (export "sdropr" (func $sdropr))
      (export "sdropw" (func $sdropw)) (export "ret" (func $ret))))))
    (func (export "run") async (result u32) (canon lift (core func $i "run") async)))

  (instance $p (instantiate $p))
  (instance $g (instantiate $g
    (with "slot" (type $p "slot"))
    (with "view" (func $p "view")) (with "view-opt" (func $p "view-opt"))
    (with "view-res" (func $p "view-res")) (with "view-list" (func $p "view-list"))
    (with "view-params" (func $p "view-params")) (with "view-ret" (func $p "view-ret"))
    (with "send" (func $p "send")) (with "send-opt" (func $p "send-opt"))
    (with "send-res" (func $p "send-res")) (with "send-list" (func $p "send-list"))
    (with "send5" (func $p "send5")) (with "get" (func $p "get"))))
  (export "run" (func $g "run"))
  (export "log" (func $p "log")))"#;

/// Runs the guest; returns its ends (r1, r2, r3, the result end h) and the proxy's log.
fn run() -> Result<([u32; 4], Vec<u32>)> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, wat::parse_str(GUEST)?)?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    futures::executor::block_on(async move {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let run = instance.get_typed_func::<(), (u32,)>(&mut store, "run")?;
        let log = instance.get_typed_func::<(), (Vec<u32>,)>(&mut store, "log")?;
        let (ends,) = store
            .run_concurrent(async move |a| run.call_concurrent(a, ()).await)
            .await??;
        let (log,) = log.call_async(&mut store, ()).await?;
        let ends = [
            ends & 0xff,
            (ends >> 8) & 0xff,
            (ends >> 16) & 0xff,
            ends >> 24,
        ];
        Ok((ends, log))
    })
}

#[test]
fn a_view_flattens_as_the_original_and_moves_nothing() {
    let ([r1, r2, r3, h], log) = run().unwrap();
    eprintln!("guest ends r1={r1} r2={r2} r3={r3} h={h}; proxy log {log:?}");
    // The views saw the guest's own handle numbers, in the originals' positions.
    let (views, sends) = log.split_at(log.iter().position(|&x| x == 8).unwrap());
    assert_eq!(
        views,
        [
            1,
            r1,
            7, // view(r1, 7)
            2,
            1,
            r1, // view-opt(some(r1))
            2,
            0,
            0, // view-opt(none)
            3,
            0,
            r1, // view-res(ok(r1))
            3,
            1,
            3,
            b'e' as u32, // view-res(err("err"))
            4,
            2,
            r1,
            r3, // view-list([r1, r3])
            5,
            1,
            1,
            2,
            3,
            4,
            r2, // view-params([(1, 2, 3, 4, r2)])
        ]
    );
    // The originals moved r2 and r1 into the proxy's own table, and `get`'s result end h is
    // viewed after it arrived.
    let [8, a, b, c, d, p2, 6, 1, viewed_h, 7, p1, 7] = sends[..] else {
        panic!("{sends:?}")
    };
    assert_eq!((a, b, c, d), (1, 2, 3, 4));
    assert_eq!(viewed_h, h);
    assert!(p1 != 0 && p2 != 0);
    eprintln!("the proxy's handles for r2 and r1: {p2}, {p1}");
}
