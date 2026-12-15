//! Spike S7 of docs/p3-thin-abi.md: does stock Wasmtime accept `thread.index` in a guest
//! that uses no other thread built-in, and does it tell tasks apart across callbacks?
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

// A callback-lifted export that logs `thread.index` at entry and at each of three
// callbacks, keeping its task id in context slot 0. It uses no other thread built-in.
const GUEST: &str = r#"(component
  (import "log" (func $log (param "task" u32) (param "step" u32) (param "thread" u32)))
  (core module $mem (memory (export "mem") 1))
  (core instance $mem (instantiate $mem))
  (alias core export $mem "mem" (core memory $memory))
  (canon lower (func $log) (core func $log))
  (canon thread.index (core func $index))
  (canon context.get i32 0 (core func $get))
  (canon context.set i32 0 (core func $set))
  (canon task.return (result u32) (core func $return))
  (core module $m
    (import "" "mem" (memory 1))
    (import "" "log" (func $log (param i32 i32 i32)))
    (import "" "index" (func $index (result i32)))
    (import "" "get" (func $get (result i32)))
    (import "" "set" (func $set (param i32)))
    (import "" "return" (func $return (param i32)))
    (func (export "run") (param $task i32) (result i32)
      (call $set (local.get $task))
      (call $log (local.get $task) (i32.const 0) (call $index))
      (i32.const 1)) ;; YIELD
    (func (export "callback") (param i32 i32 i32) (result i32) (local $task i32) (local $step i32)
      (local.set $task (call $get))
      (local.set $step (i32.add (i32.load (i32.shl (local.get $task) (i32.const 2))) (i32.const 1)))
      (i32.store (i32.shl (local.get $task) (i32.const 2)) (local.get $step))
      (call $log (local.get $task) (local.get $step) (call $index))
      (if (result i32) (i32.lt_u (local.get $step) (i32.const 3))
        (then (i32.const 1)) ;; YIELD
        (else (call $return (call $index)) (i32.const 0))))) ;; EXIT
  (core instance $i (instantiate $m (with "" (instance
    (export "mem" (memory $memory)) (export "log" (func $log)) (export "index" (func $index))
    (export "get" (func $get)) (export "set" (func $set)) (export "return" (func $return))))))
  (func (export "run") async (param "task" u32) (result u32)
    (canon lift (core func $i "run") async (callback (core func $i "callback")))))"#;

/// The configuration of `wasmtime serve -W component-model-async`.
fn stock() -> Config {
    let mut config = Config::new();
    config.wasm_component_model_async(true);
    config
}

#[test]
fn stock_wasmtime_rejects_thread_index_alone() -> Result<()> {
    let guest = wat::parse_str(GUEST)?;
    let Err(err) = Component::new(&Engine::new(&stock())?, &guest) else {
        panic!("stock Wasmtime accepted thread.index");
    };
    let err = format!("{err:?}");
    assert!(err.contains("threading feature"), "{err}");
    // It is the only obstacle: the same guest with a constant in its place compiles.
    let without = GUEST.replace(
        "(canon thread.index (core func $index))",
        r#"(core module $zero (func (export "z") (result i32) i32.const 0))
  (core instance $zero (instantiate $zero))
  (alias core export $zero "z" (core func $index))"#,
    );
    Component::new(&Engine::new(&stock())?, &wat::parse_str(&without)?)?;
    Ok(())
}

#[test]
fn with_threading_each_task_keeps_its_own_index() -> Result<()> {
    let mut config = stock();
    config.wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, wat::parse_str(GUEST)?)?;
    let mut linker = Linker::<Vec<(u32, u32, u32)>>::new(&engine);
    linker
        .root()
        .func_wrap("log", |mut s, (task, step, thread): (u32, u32, u32)| {
            s.data_mut().push((task, step, thread));
            Ok(())
        })?;
    let mut store = Store::new(&engine, Vec::new());
    let (results, log) = futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let run = instance.get_typed_func::<(u32,), (u32,)>(&mut store, "run")?;
        let results = store
            .run_concurrent(async |a| {
                // Two overlapping tasks, then a third after both exit.
                let (x, y) =
                    futures::join!(run.call_concurrent(a, (1,)), run.call_concurrent(a, (2,)));
                let z = run.call_concurrent(a, (3,)).await?;
                wasmtime::error::Ok((x?.0, y?.0, z.0))
            })
            .await??;
        wasmtime::error::Ok((results, std::mem::take(store.data_mut())))
    })?;
    println!("returned {results:?}");
    for line in &log {
        println!("task {} step {} thread {}", line.0, line.1, line.2);
    }
    let index = |task| {
        let mut seen: Vec<_> = log.iter().filter(|l| l.0 == task).map(|l| l.2).collect();
        assert_eq!(seen.len(), 4, "task {task}");
        seen.dedup();
        assert_eq!(seen.len(), 1, "task {task} changed thread: {log:?}");
        seen[0]
    };
    let (a, b, c) = (index(1), index(2), index(3));
    assert_ne!(a, b, "overlapping tasks share a thread index");
    assert_eq!(results, (a, b, c));
    // The tasks interleave: task 2 enters before task 1 exits.
    let entered = log.iter().position(|l| *l == (2, 0, b)).unwrap();
    let exited = log.iter().position(|l| *l == (1, 3, a)).unwrap();
    assert!(entered < exited, "{log:?}");
    Ok(())
}
