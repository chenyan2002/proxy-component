//! Spike S8 of docs/p3-thin-abi.md: what one Γ in the imports proxy, called by the exports
//! proxy, can rely on when the guest has resources.
//!
//! - **Entry.** A sync hook in the imports proxy yields (S1) while the exports proxy has a
//!   task ready that makes sync Γ calls into the imports proxy. Does that task run during the
//!   hook's yield, and does its call enter the imports proxy, wait, or trap?
//! - **Borrows.** An async export is lent a borrow. Must the guest drop it before
//!   `task.return`, or only before the task exits? And does the caller's resource stay lent
//!   until then? That tells which event ends a lend scope.
use std::sync::mpsc;
use std::time::Duration;
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

fn engine() -> Result<Engine> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    Engine::new(&config)
}

/// Runs `f` on its own thread, so that a deadlock fails the test instead of hanging it.
fn within<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(Duration::from_secs(20))
        .expect("deadlock: the run did not finish")
}

// Entry.

/// `p` is the imports proxy: a sync `hook` that yields `n` times, and a sync `gamma`. `clock`
/// counts the exports proxy's turns, so the hook can tell whether that task ran during its
/// yield even if its `gamma` call could not enter. `e` is the exports proxy: a callback-lifted
/// task that, every turn, ticks the clock, calls `gamma`, and yields. `g` is the guest: it
/// calls the hook.
const ENTRY: &str = r#"(component
  (component $clock
    (core module $m
      (global $t (mut i32) (i32.const 0))
      (func (export "tick") (global.set $t (i32.add (global.get $t) (i32.const 1))))
      (func (export "peek") (result i32) (global.get $t)))
    (core instance $i (instantiate $m))
    (func (export "tick") (canon lift (core func $i "tick")))
    (func (export "peek") (result u32) (canon lift (core func $i "peek"))))

  (component $p
    (import "peek" (func $peek (result u32)))
    (canon lower (func $peek) (core func $peek))
    (canon thread.yield (core func $yield))
    (core module $m
      (import "" "peek" (func $peek (result i32)))
      (import "" "yield" (func $yield (result i32)))
      (global $in (mut i32) (i32.const 0))
      (global $during (mut i32) (i32.const 0))
      ;; 1000000 * the gamma calls that entered during the hook + 1000 * the exports proxy's
      ;; turns before it + its turns during it.
      (func (export "hook") (param $n i32) (result i32) (local $k i32) (local $t0 i32)
        (local.set $t0 (call $peek))
        (global.set $in (i32.const 1))
        (block $out (loop $l
          (br_if $out (i32.ge_u (local.get $k) (local.get $n)))
          (drop (call $yield))
          (local.set $k (i32.add (local.get $k) (i32.const 1)))
          (br $l)))
        (global.set $in (i32.const 0))
        (i32.add (i32.mul (global.get $during) (i32.const 1000000))
          (i32.add (i32.mul (local.get $t0) (i32.const 1000))
            (i32.sub (call $peek) (local.get $t0)))))
      ;; Whether a hook was in progress.
      (func (export "gamma") (result i32)
        (if (global.get $in) (then
          (global.set $during (i32.add (global.get $during) (i32.const 1)))))
        (global.get $in)))
    (core instance $i (instantiate $m (with "" (instance
      (export "peek" (func $peek)) (export "yield" (func $yield))))))
    (func (export "hook") (param "n" u32) (result u32) (canon lift (core func $i "hook")))
    (func (export "gamma") (result u32) (canon lift (core func $i "gamma"))))

  (component $e
    (import "tick" (func $tick))
    (import "gamma" (func $gamma (result u32)))
    (canon lower (func $tick) (core func $tick))
    (canon lower (func $gamma) (core func $gamma))
    (type $report (tuple u32 u32))
    (canon task.return (result $report) (core func $ret))
    (core module $m
      (import "" "tick" (func $tick))
      (import "" "gamma" (func $gamma (result i32)))
      (import "" "ret" (func $ret (param i32 i32)))
      (global $turns (mut i32) (i32.const 0))
      (global $left (mut i32) (i32.const 0))
      (global $seen (mut i32) (i32.const 0))
      (func $turn (result i32)
        (call $tick)
        (global.set $seen (i32.add (global.get $seen) (call $gamma)))
        (global.set $turns (i32.add (global.get $turns) (i32.const 1)))
        (if (result i32) (i32.lt_u (global.get $turns) (global.get $left))
          (then (i32.const 1)) ;; YIELD
          (else (call $ret (global.get $seen) (global.get $turns)) (i32.const 0)))) ;; EXIT
      (func (export "spin") (param $n i32) (result i32)
        (global.set $left (local.get $n))
        (call $turn))
      (func (export "spin-cb") (param i32 i32 i32) (result i32) (call $turn)))
    (core instance $i (instantiate $m (with "" (instance
      (export "tick" (func $tick)) (export "gamma" (func $gamma)) (export "ret" (func $ret))))))
    ;; (gamma calls that saw a hook in progress, turns)
    (func (export "spin") async (param "n" u32) (result $report)
      (canon lift (core func $i "spin") async (callback (core func $i "spin-cb")))))

  (component $g
    (import "hook" (func $hook (param "n" u32) (result u32)))
    (canon lower (func $hook) (core func $hook))
    (canon task.return (result u32) (core func $ret))
    (core module $m
      (import "" "hook" (func $hook (param i32) (result i32)))
      (import "" "ret" (func $ret (param i32)))
      (func (export "run") (param $n i32) (call $ret (call $hook (local.get $n)))))
    (core instance $i (instantiate $m (with "" (instance
      (export "hook" (func $hook)) (export "ret" (func $ret))))))
    (func (export "run") async (param "n" u32) (result u32)
      (canon lift (core func $i "run") async)))

  (instance $clock (instantiate $clock))
  (instance $p (instantiate $p (with "peek" (func $clock "peek"))))
  (instance $e (instantiate $e (with "tick" (func $clock "tick")) (with "gamma" (func $p "gamma"))))
  (instance $g (instantiate $g (with "hook" (func $p "hook"))))
  (export "spin" (func $e "spin"))
  (export "run" (func $g "run")))"#;

/// What the overlapping run saw.
#[derive(Debug, PartialEq)]
struct Entry {
    /// `gamma` calls that entered the imports proxy while the hook was yielding.
    entered_during_hook: u32,
    /// The exports proxy's turns before the hook began: between 1 and `turns - 1` if its task
    /// was ready, mid-spin, while the hook yielded.
    turns_before_hook: u32,
    /// The exports proxy's turns that started while the hook was yielding.
    turns_during_hook: u32,
    /// `gamma` calls that saw a hook in progress, as the exports proxy counted them.
    seen_by_exports_proxy: u32,
    /// The exports proxy's turns in all.
    turns: u32,
}

/// Starts the exports proxy's `spin` (`turns` turns), then the guest's `run`, whose hook
/// yields `yields` times; with `run_first`, the other way round.
fn entry(turns: u32, yields: u32, run_first: bool) -> Result<Entry> {
    let engine = engine()?;
    let component = Component::new(&engine, wat::parse_str(ENTRY)?)?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let spin = instance.get_typed_func::<(u32,), ((u32, u32),)>(&mut store, "spin")?;
        let run = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
        let (((seen, total),), (hook,)) = store
            .run_concurrent(async |a| {
                let spin = spin.call_concurrent(a, (turns,));
                let run = run.call_concurrent(a, (yields,));
                if run_first {
                    let (run, spin) = futures::join!(run, spin);
                    Ok::<_, wasmtime::Error>((spin?, run?))
                } else {
                    let (spin, run) = futures::join!(spin, run);
                    Ok((spin?, run?))
                }
            })
            .await??;
        Ok(Entry {
            entered_during_hook: hook / 1_000_000,
            turns_before_hook: hook / 1000 % 1000,
            turns_during_hook: hook % 1000,
            seen_by_exports_proxy: seen,
            turns: total,
        })
    })
}

#[test]
fn entry_while_a_hook_yields() -> Result<()> {
    for run_first in [false, true] {
        let seen = within(move || entry(50, 10, run_first).map_err(|e| format!("{e:?}")));
        println!("run_first={run_first}: {seen:?}");
        let seen = seen.map_err(wasmtime::Error::msg)?;
        assert_eq!(seen.turns, 50, "run_first={run_first}: {seen:?}");
        // Started first, the exports proxy's task is ready, mid-spin, during the hook.
        if !run_first {
            assert!(
                (1..50).contains(&seen.turns_before_hook),
                "run_first={run_first}: {seen:?}"
            );
        }
        // It doesn't run until the hook returns, so no Γ call lands inside the hook.
        assert_eq!(
            (
                seen.turns_during_hook,
                seen.entered_during_hook,
                seen.seen_by_exports_proxy
            ),
            (0, 0, 0),
            "run_first={run_first}: {seen:?}"
        );
    }
    Ok(())
}

// Borrows.

/// `host` defines resource `r`. `guest` exports a callback-lifted `use(mode, borrow<r>)` that
/// reads the borrow through the host, then by `mode` drops it before or after `task.return`,
/// or keeps using it after. `driver`, the exports proxy, makes an `r`, calls `use` with a
/// borrow of it through a sync lowering, which resumes at the guest's `task.return`, then
/// drops its `r`.
const BORROWS: &str = r#"(component
  (component $host
    (type $r (resource (rep i32)))
    (core func $rnew (canon resource.new $r))
    (core module $m
      (import "" "rnew" (func $rnew (param i32) (result i32)))
      (func (export "make") (param i32) (result i32) (call $rnew (local.get 0)))
      (func (export "get") (param i32) (result i32) (local.get 0)))
    (core instance $i (instantiate $m (with "" (instance (export "rnew" (func $rnew))))))
    (export $re "r" (type $r))
    (func (export "make") (param "v" u32) (result (own $re)) (canon lift (core func $i "make")))
    (func (export "get") (param "x" (borrow $re)) (result u32) (canon lift (core func $i "get"))))

  (component $guest
    (import "r" (type $r (sub resource)))
    (import "get" (func $get (param "x" (borrow $r)) (result u32)))
    (canon lower (func $get) (core func $get))
    (core func $rdrop (canon resource.drop $r))
    (canon task.return (result u32) (core func $ret))
    (core module $m
      (import "" "get" (func $get (param i32) (result i32)))
      (import "" "rdrop" (func $rdrop (param i32)))
      (import "" "ret" (func $ret (param i32)))
      (global $h (mut i32) (i32.const 0))
      ;; 0: drop, return. 1: return, never drop. 2: return, drop.
      ;; 3: return, use, drop. 4: return, yield; next turn: use, drop.
      (func (export "use") (param $mode i32) (param $h i32) (result i32) (local $v i32)
        (global.set $h (local.get $h))
        (local.set $v (call $get (local.get $h)))
        (if (i32.eqz (local.get $mode)) (then
          (call $rdrop (local.get $h))
          (call $ret (local.get $v))
          (return (i32.const 0))))
        (call $ret (local.get $v))
        (if (i32.eq (local.get $mode) (i32.const 2)) (then (call $rdrop (local.get $h))))
        (if (i32.eq (local.get $mode) (i32.const 3)) (then
          (drop (call $get (local.get $h)))
          (call $rdrop (local.get $h))))
        (if (i32.eq (local.get $mode) (i32.const 4)) (then (return (i32.const 1)))) ;; YIELD
        (i32.const 0)) ;; EXIT
      (func (export "use-cb") (param i32 i32 i32) (result i32)
        (drop (call $get (global.get $h)))
        (call $rdrop (global.get $h))
        (i32.const 0)))
    (core instance $i (instantiate $m (with "" (instance
      (export "get" (func $get)) (export "rdrop" (func $rdrop)) (export "ret" (func $ret))))))
    (func (export "use") async (param "mode" u32) (param "x" (borrow $r)) (result u32)
      (canon lift (core func $i "use") async (callback (core func $i "use-cb")))))

  (component $driver
    (import "r" (type $r (sub resource)))
    (import "make" (func $make (param "v" u32) (result (own $r))))
    (import "use" (func $use async (param "mode" u32) (param "x" (borrow $r)) (result u32)))
    (canon lower (func $make) (core func $make))
    (canon lower (func $use) (core func $use))
    (core func $rdrop (canon resource.drop $r))
    (core module $m
      (import "" "make" (func $make (param i32) (result i32)))
      (import "" "use" (func $use (param i32 i32) (result i32)))
      (import "" "rdrop" (func $rdrop (param i32)))
      (func (export "drive") (param $mode i32) (result i32) (local $h i32) (local $v i32)
        (local.set $h (call $make (i32.const 7)))
        (local.set $v (call $use (local.get $mode) (local.get $h)))
        (call $rdrop (local.get $h))
        (local.get $v)))
    (core instance $i (instantiate $m (with "" (instance
      (export "make" (func $make)) (export "use" (func $use)) (export "rdrop" (func $rdrop))))))
    (func (export "drive") (param "mode" u32) (result u32) (canon lift (core func $i "drive"))))

  (instance $h (instantiate $host))
  (instance $g (instantiate $guest (with "r" (type $h "r")) (with "get" (func $h "get"))))
  (instance $d (instantiate $driver
    (with "r" (type $h "r")) (with "make" (func $h "make")) (with "use" (func $g "use"))))
  (export "drive" (func $d "drive")))"#;

/// Runs the borrow case `mode`: the value the driver got, or the trap.
fn borrows(mode: u32) -> std::result::Result<u32, String> {
    let run = move || -> Result<u32> {
        let engine = engine()?;
        let component = Component::new(&engine, wat::parse_str(BORROWS)?)?;
        let linker = Linker::<()>::new(&engine);
        let mut store = Store::new(&engine, ());
        futures::executor::block_on(async {
            let instance = linker.instantiate_async(&mut store, &component).await?;
            let drive = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "drive")?;
            let (v,) = store
                .run_concurrent(async |a| drive.call_concurrent(a, (mode,)).await)
                .await??;
            Ok(v)
        })
    };
    within(move || run().map_err(|e| format!("{e:?}")))
}

#[test]
fn when_a_lent_borrow_must_end() {
    let names = [
        "drop, return",
        "return, never drop",
        "return, drop",
        "return, use, drop",
        "return, yield, use, drop",
    ];
    for (mode, name) in names.iter().enumerate() {
        let outcome = borrows(mode as u32);
        println!("{mode} ({name}): {outcome:?}");
    }
    // Only dropping the borrow before `task.return` works: every other order traps there.
    assert_eq!(borrows(0), Ok(7));
    for mode in 1..names.len() as u32 {
        let trap = borrows(mode).unwrap_err();
        assert!(
            trap.contains("borrow handles still remain at the end of the call"),
            "{mode}: {trap}"
        );
    }
}
