//! Spike S5 of docs/p3-thin-abi.md: can a wit-bindgen proxy run raw stream and future
//! operations from its *sync* exports, and collect the completion in a later call?
//!
//! The proxy (`tests/fixtures/spike_s5`, wit-bindgen 0.63) has only sync exports. Each
//! `begin` starts an operation through the payload's `StreamVtable` / `FutureVtable`, which
//! blocks, and joins the end to a private waitable set; the later `collect` polls that set.
//! It never uses wit-bindgen's async runtime. A WAT driver plays the other side: between the
//! two calls it completes the operation from its end of the stream or future.
use std::process::Command;
use wasm_encoder::{
    Alias, ComponentAliasSection, ComponentExportKind, ComponentExportSection,
    ComponentInstanceSection, ComponentSectionId, RawSection,
};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const DRIVER: &str = r#"(component
  (type $s (stream u8))
  (type $f (future u32))
  (import "begin-read" (func $begin-read (param "s" $s) (param "n" u32) (result u32)))
  (import "collect-read" (func $collect-read (result (list u8))))
  (import "open-write" (func $open-write (result $s)))
  (import "collect-write" (func $collect-write (result u32)))
  (import "begin-future" (func $begin-future (param "f" $f) (result u32)))
  (import "collect-future" (func $collect-future (result u32)))
  (core module $base
    (memory (export "mem") 1)
    (data (i32.const 600) "abcd")
    (global $next (mut i32) (i32.const 4096))
    (func (export "realloc") (param i32 i32 i32 i32) (result i32) (local $p i32)
      (local.set $p (i32.and (i32.add (global.get $next) (i32.sub (local.get 2) (i32.const 1)))
        (i32.sub (i32.const 0) (local.get 2))))
      (global.set $next (i32.add (local.get $p) (local.get 3)))
      (local.get $p)))
  (core instance $b (instantiate $base))
  (alias core export $b "mem" (core memory $memory))
  (alias core export $b "realloc" (core func $realloc))
  (canon lower (func $begin-read) (core func $begin-read))
  (canon lower (func $collect-read) (memory $memory) (realloc $realloc) (core func $collect-read))
  (canon lower (func $open-write) (core func $open-write))
  (canon lower (func $collect-write) (core func $collect-write))
  (canon lower (func $begin-future) (core func $begin-future))
  (canon lower (func $collect-future) (core func $collect-future))
  (canon stream.new $s (core func $snew))
  (canon stream.write $s async (memory $memory) (core func $swrite))
  (canon stream.read $s async (memory $memory) (core func $sread))
  (canon stream.drop-readable $s (core func $sdropr))
  (canon stream.drop-writable $s (core func $sdropw))
  (canon future.new $f (core func $fnew))
  (canon future.write $f async (memory $memory) (core func $fwrite))
  (canon future.drop-writable $f (core func $fdropw))
  (type $report (tuple u32 u32 u32 u32 u32 u32 u32 u32 u32 u32))
  (canon task.return (result $report) (core func $ret))
  (core module $m
    (import "" "mem" (memory 1))
    (import "" "begin-read" (func $begin-read (param i32 i32) (result i32)))
    (import "" "collect-read" (func $collect-read (param i32)))
    (import "" "open-write" (func $open-write (result i32)))
    (import "" "collect-write" (func $collect-write (result i32)))
    (import "" "begin-future" (func $begin-future (param i32) (result i32)))
    (import "" "collect-future" (func $collect-future (result i32)))
    (import "" "snew" (func $snew (result i64)))
    (import "" "swrite" (func $swrite (param i32 i32 i32) (result i32)))
    (import "" "sread" (func $sread (param i32 i32 i32) (result i32)))
    (import "" "sdropr" (func $sdropr (param i32)))
    (import "" "sdropw" (func $sdropw (param i32)))
    (import "" "fnew" (func $fnew (result i64)))
    (import "" "fwrite" (func $fwrite (param i32 i32) (result i32)))
    (import "" "fdropw" (func $fdropw (param i32)))
    (import "" "ret" (func $ret (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
    (func (export "run")
      (local $ends i64) (local $r i32) (local $w i32) (local $ptr i32)
      (local $a i32) (local $b i32) (local $c i32) (local $d i32) (local $e i32)
      (local $f i32) (local $g i32) (local $h i32) (local $i i32) (local $j i32)
      ;; The proxy reads: begin, the driver writes "abcd", collect.
      (local.set $ends (call $snew))
      (local.set $r (i32.wrap_i64 (local.get $ends)))
      (local.set $w (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
      (local.set $a (call $begin-read (local.get $r) (i32.const 4)))
      (local.set $b (call $swrite (local.get $w) (i32.const 600) (i32.const 4)))
      (call $collect-read (i32.const 700))
      (local.set $ptr (i32.load (i32.const 700)))
      (local.set $c (i32.or (i32.load8_u (local.get $ptr)) (i32.or
        (i32.shl (i32.load8_u offset=1 (local.get $ptr)) (i32.const 8))
        (i32.shl (i32.load8_u offset=2 (local.get $ptr)) (i32.const 16)))))
      (local.set $d (i32.load offset=3 (local.get $ptr)))
      (call $sdropw (local.get $w))
      ;; The proxy writes: begin (open), the driver reads, collect.
      (local.set $r (call $open-write))
      (local.set $e (call $sread (local.get $r) (i32.const 800) (i32.const 4)))
      (local.set $f (i32.load (i32.const 800)))
      (local.set $g (call $collect-write))
      (call $sdropr (local.get $r))
      ;; The proxy reads a future: begin, the driver writes 42, collect.
      (local.set $ends (call $fnew))
      (local.set $h (call $begin-future (i32.wrap_i64 (local.get $ends))))
      (i32.store (i32.const 900) (i32.const 42))
      (local.set $i (call $fwrite (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32)))
        (i32.const 900)))
      (local.set $j (call $collect-future))
      (call $fdropw (i32.wrap_i64 (i64.shr_u (local.get $ends) (i64.const 32))))
      (call $ret (local.get $a) (local.get $b) (local.get $c) (local.get $d) (local.get $e)
        (local.get $f) (local.get $g) (local.get $h) (local.get $i) (local.get $j))))
  (core instance $i (instantiate $m (with "" (instance
    (export "mem" (memory $memory))
    (export "begin-read" (func $begin-read)) (export "collect-read" (func $collect-read))
    (export "open-write" (func $open-write)) (export "collect-write" (func $collect-write))
    (export "begin-future" (func $begin-future)) (export "collect-future" (func $collect-future))
    (export "snew" (func $snew)) (export "swrite" (func $swrite)) (export "sread" (func $sread))
    (export "sdropr" (func $sdropr)) (export "sdropw" (func $sdropw)) (export "fnew" (func $fnew))
    (export "fwrite" (func $fwrite)) (export "fdropw" (func $fdropw)) (export "ret" (func $ret))))))
  (func (export "run") async (result $report) (canon lift (core func $i "run") async)))"#;

const NAMES: [&str; 6] = [
    "begin-read",
    "collect-read",
    "open-write",
    "collect-write",
    "begin-future",
    "collect-future",
];

/// Builds the proxy with cargo and makes it a component.
fn proxy() -> Vec<u8> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spike_s5");
    let target = concat!(env!("CARGO_TARGET_TMPDIR"), "/spike_s5");
    let status = Command::new(env!("CARGO"))
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .args(["--manifest-path", &format!("{dir}/Cargo.toml")])
        .args(["--target-dir", target])
        .status()
        .unwrap();
    assert!(status.success(), "building the proxy failed");
    let module = std::fs::read(format!(
        "{target}/wasm32-unknown-unknown/release/spike_s5.wasm"
    ))
    .unwrap();
    wit_component::ComponentEncoder::default()
        .validate(true)
        .module(&module)
        .unwrap()
        .encode()
        .unwrap()
}

/// The driver, instantiated with the proxy's exports.
fn compose(proxy: &[u8]) -> Vec<u8> {
    let driver = wat::parse_str(DRIVER).unwrap();
    let mut c = wasm_encoder::Component::new();
    for bytes in [proxy, &driver[..]] {
        c.section(&RawSection {
            id: ComponentSectionId::Component.into(),
            data: bytes,
        });
    }
    let mut instances = ComponentInstanceSection::new();
    instances.instantiate(0, Vec::<(&str, ComponentExportKind, u32)>::new());
    c.section(&instances);
    let mut aliases = ComponentAliasSection::new();
    for name in NAMES {
        aliases.alias(Alias::InstanceExport {
            instance: 0,
            kind: ComponentExportKind::Func,
            name,
        });
    }
    c.section(&aliases);
    let mut instances = ComponentInstanceSection::new();
    instances.instantiate(
        1,
        NAMES
            .iter()
            .enumerate()
            .map(|(i, name)| (*name, ComponentExportKind::Func, i as u32)),
    );
    c.section(&instances);
    let mut aliases = ComponentAliasSection::new();
    aliases.alias(Alias::InstanceExport {
        instance: 1,
        kind: ComponentExportKind::Func,
        name: "run",
    });
    c.section(&aliases);
    let mut exports = ComponentExportSection::new();
    exports.export("run", ComponentExportKind::Func, NAMES.len() as u32, None);
    c.section(&exports);
    c.finish()
}

type Report = (u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);

fn run() -> Result<Report> {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    let engine = Engine::new(&config)?;
    let component = Component::new(&engine, compose(&proxy()))?;
    let linker = Linker::<()>::new(&engine);
    let mut store = Store::new(&engine, ());
    futures::executor::block_on(async move {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let run = instance.get_typed_func::<(), (Report,)>(&mut store, "run")?;
        let (report,) = store
            .run_concurrent(async move |a| run.call_concurrent(a, ()).await)
            .await??;
        Ok(report)
    })
}

const BLOCKED: u32 = u32::MAX;
const COMPLETED: u32 = 0;
const STREAM_READ: u32 = 2;
const STREAM_WRITE: u32 = 3;
const FUTURE_READ: u32 = 4;

#[test]
fn sync_exports_start_raw_operations_and_a_later_call_collects_them() {
    let (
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
    ) = run().unwrap();
    // A stream read: it blocks in `begin-read`, the driver's write completes it at once, and
    // `collect-read` finds STREAM_READ of 4 for the parked end, with the bytes in its buffer.
    assert_eq!(begin_read, BLOCKED);
    assert_eq!(wrote, (4 << 4) | COMPLETED);
    assert_eq!(read, STREAM_READ | (1 << 8) | (4 << 16), "{read:#x}");
    assert_eq!(bytes.to_le_bytes(), *b"abcd");
    // A stream write: it blocks in `open-write`, the driver reads the 3 bytes at once, and
    // `collect-write` finds STREAM_WRITE of 3.
    assert_eq!(driver_read, (3 << 4) | COMPLETED);
    assert_eq!(driver_bytes, 0x030201);
    assert_eq!(write, (STREAM_WRITE << 16) | 3, "{write:#x}");
    // A future read: likewise, with the value.
    assert_eq!(begin_future, BLOCKED);
    assert_eq!(fwrote, COMPLETED);
    assert_eq!(fread, (FUTURE_READ << 16) | 42, "{fread:#x}");
}
