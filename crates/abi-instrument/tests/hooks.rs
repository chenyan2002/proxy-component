//! Run rewritten fixtures on Wasmtime with hooks that only log, and check that the guest
//! behaves as without instrumentation.
use abi_instrument::{HookSite, INTERFACE, Instrumented};
use std::task::Poll;
use wasmparser::{Parser, Payload};
use wasmtime::component::{Component, ComponentNamedList, FutureReader, Lift, Linker, Lower};
use wasmtime::{Config, Engine, Result, Store};

// wasmtime::Error is not anyhow's.
fn instrument(guest: &[u8]) -> Result<Instrumented> {
    abi_instrument::instrument(guest).map_err(|e| wasmtime::Error::msg(format!("{e:#}")))
}

const FUTURE: &str = include_str!("fixtures/future.wat");
const STREAM: &str = include_str!("fixtures/stream.wat");
const CALL: &str = include_str!("fixtures/call.wat");

#[derive(Default)]
struct Log {
    sites: Vec<HookSite>,
    lines: Vec<String>,
}

impl Log {
    // `op` for the root, `op@n` for the nth component instance.
    fn push(&mut self, site: u32, line: String) {
        let site = &self.sites[site as usize];
        let op = match site.instance {
            0 => site.op.to_string(),
            n => format!("{}@{n}", site.op),
        };
        self.lines.push(format!("{op} {line}"));
    }
}

fn engine() -> Engine {
    let mut config = Config::new();
    config
        .wasm_component_model_async(true)
        .wasm_component_model_more_async_builtins(true)
        .wasm_component_model_async_stackful(true)
        .wasm_component_model_threading(true);
    Engine::new(&config).unwrap()
}

fn link_hooks(linker: &mut Linker<Log>) -> Result<()> {
    let mut i = linker.instance(INTERFACE)?;
    i.func_wrap(
        "before",
        |mut s, (site, t, a, b, c): (u32, u32, u32, u32, u32)| {
            s.data_mut().push(site, format!("before t{t} {a} {b} {c}"));
            Ok(())
        },
    )?;
    i.func_wrap(
        "after",
        |mut s, (site, t, a, b, c, r): (u32, u32, u32, u32, u32, u64)| {
            s.data_mut()
                .push(site, format!("after t{t} {a} {b} {c} -> {r:#x}"));
            Ok(())
        },
    )?;
    i.func_wrap(
        "event",
        |mut s, (site, t, set, code, payload): (u32, u32, u32, u32, Vec<(u32, u32)>)| {
            assert_eq!(payload.len(), 1);
            // A poll that returns no event leaves stale payload words.
            let (a, b) = if code == 0 { (0, 0) } else { payload[0] };
            s.data_mut()
                .push(site, format!("event t{t} set={set} code={code} {a} {b}"));
            Ok(())
        },
    )?;
    Ok(())
}

/// The `get` provider of `future.wat`: id 3 is ready at once, the winner after one turn and
/// the other after four.
fn link_get(linker: &mut Linker<Log>, winner: u32) -> Result<()> {
    linker.root().func_wrap("get", move |store, (id,): (u32,)| {
        let mut pending = match id {
            3 => 0,
            _ if id == winner => 1,
            _ => 4,
        };
        Ok((FutureReader::new(
            store,
            std::future::poll_fn(move |cx| {
                if pending == 0 {
                    Poll::Ready(Ok::<_, wasmtime::Error>(100 + id))
                } else {
                    pending -= 1;
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            }),
        )?,))
    })
}

/// Call `run` on the component, instrumented or not. Returns the result and the hook log.
fn run<P, R>(
    wat: &str,
    hooked: bool,
    link: impl Fn(&mut Linker<Log>) -> Result<()>,
    args: P,
) -> Result<(R, Vec<String>)>
where
    P: ComponentNamedList + Lower + Send + Sync + 'static,
    R: ComponentNamedList + Lift + Send + Sync + 'static,
{
    let guest = wat::parse_str(wat)?;
    let mut log = Log::default();
    let bytes = if hooked {
        let out = instrument(&guest)?;
        log.sites = out.sites;
        out.component
    } else {
        guest
    };
    let engine = engine();
    let component = Component::new(&engine, &bytes)?;
    let mut linker = Linker::new(&engine);
    if hooked {
        link_hooks(&mut linker)?;
    }
    link(&mut linker)?;
    let mut store = Store::new(&engine, log);
    futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let func = instance.get_typed_func::<P, R>(&mut store, "run")?;
        let result = func.call_async(&mut store, args).await?;
        Ok((result, std::mem::take(&mut store.data_mut().lines)))
    })
}

/// Run both ways, require the same result, and return the hook log.
fn compare<P, R>(
    wat: &str,
    link: impl Fn(&mut Linker<Log>) -> Result<()>,
    args: P,
) -> Result<(R, Vec<String>)>
where
    P: ComponentNamedList + Lower + Send + Sync + Clone + 'static,
    R: ComponentNamedList + Lift + Send + Sync + PartialEq + std::fmt::Debug + 'static,
{
    let (plain, none) = run::<P, R>(wat, false, &link, args.clone())?;
    assert!(none.is_empty());
    let (hooked, lines) = run::<P, R>(wat, true, &link, args)?;
    assert_eq!(plain, hooked, "instrumentation changed the result");
    Ok((hooked, lines))
}

fn check(lines: &[String], expected: &str) {
    let expected: Vec<_> = expected
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines != expected {
        panic!("hook log differs. Actual:\n{}", lines.join("\n"));
    }
}

type Five = ((u32, u32, u32, u32, u32),);

#[test]
fn future_wait_inline() -> Result<()> {
    let (_, lines) = compare::<_, Five>(FUTURE, |l| link_get(l, 1), (0u32,))?;
    check(
        &lines,
        "
        lift before t1 0 0 0
        thread.new-indirect after t1 0 1 0 -> 0x2
        future.read before t1 1 8 0
        future.read after t1 1 8 0 -> 0x0
        future.drop-readable before t1 1 0 0
        waitable-set.new after t1 0 0 0 -> 0x1
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        waitable.join after t1 3 1 0 -> 0x0
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
        waitable.join after t1 2 1 0 -> 0x0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        waitable-set.wait before t1 1 16 0
        waitable-set.wait event t1 set=1 code=4 3 0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        waitable-set.wait before t1 1 16 0
        thread-start before t2 1 0 0
        thread-start after t2 1 0 0 -> 0x0
        waitable-set.wait event t1 set=1 code=4 2 0
        future.drop-readable before t1 3 0 0
        future.drop-readable before t1 2 0 0
        waitable-set.drop after t1 1 0 0 -> 0x0
        task.return before t1 0 0 0
        lift after t1 0 0 0 -> 0x0
        ",
    );
    Ok(())
}

#[test]
fn future_callback() -> Result<()> {
    let (_, lines) = compare::<_, Five>(FUTURE, |l| link_get(l, 2), (1u32,))?;
    check(
        &lines,
        "
        lift before t1 0 0 0
        thread.new-indirect after t1 0 1 0 -> 0x2
        future.read before t1 1 8 0
        future.read after t1 1 8 0 -> 0x0
        future.drop-readable before t1 1 0 0
        waitable-set.new after t1 0 0 0 -> 0x1
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        waitable.join after t1 3 1 0 -> 0x0
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
        waitable.join after t1 2 1 0 -> 0x0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        lift after t1 0 0 0 -> 0x12
        callback before t1 4 2 0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        waitable-set.wait before t1 1 16 0
        thread-start before t2 1 0 0
        thread-start after t2 1 0 0 -> 0x0
        waitable-set.wait event t1 set=1 code=4 3 0
        future.drop-readable before t1 3 0 0
        future.drop-readable before t1 2 0 0
        waitable-set.drop after t1 1 0 0 -> 0x0
        task.return before t1 0 0 0
        callback after t1 4 2 0 -> 0x0
        ",
    );
    Ok(())
}

#[test]
fn future_yield_runs_the_sibling() -> Result<()> {
    let (_, lines) = compare::<_, Five>(FUTURE, |l| link_get(l, 1), (3u32,))?;
    check(
        &lines,
        "
        lift before t1 0 0 0
        thread.new-indirect after t1 0 1 0 -> 0x2
        future.read before t1 1 8 0
        future.read after t1 1 8 0 -> 0x0
        future.drop-readable before t1 1 0 0
        waitable-set.new after t1 0 0 0 -> 0x1
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        waitable.join after t1 3 1 0 -> 0x0
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
        waitable.join after t1 2 1 0 -> 0x0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        thread.yield before t1 0 0 0
        thread-start before t2 1 0 0
        thread-start after t2 1 0 0 -> 0x0
        thread.yield after t1 0 0 0 -> 0x0
        lift after t1 0 0 0 -> 0x12
        callback before t1 4 3 0
        waitable-set.poll before t1 1 16 0
        waitable-set.poll event t1 set=1 code=0 0 0
        waitable-set.wait before t1 1 16 0
        waitable-set.wait event t1 set=1 code=4 2 0
        future.drop-readable before t1 3 0 0
        future.drop-readable before t1 2 0 0
        waitable-set.drop after t1 1 0 0 -> 0x0
        task.return before t1 0 0 0
        callback after t1 4 3 0 -> 0x0
        ",
    );
    Ok(())
}

#[test]
fn stream_with_cancel_and_retry() -> Result<()> {
    type Eight = ((u32, u32, u32, u32, u32, u32, u32, u32),);
    let (_, lines) = compare::<_, Eight>(STREAM, |_| Ok(()), (1u32, true, (12u32, 45u32, 63u32)))?;
    check(
        &lines,
        "
        lift before t1 0 0 0
        thread.new-indirect@1 after t1 0 2 0 -> 0x2
        waitable-set.new after t1 0 0 0 -> 0x2
        stream.read before t1 1 0 2
        stream.read after t1 1 0 2 -> 0xffffffff
        stream.cancel-read before t1 1 0 0
        stream.cancel-read after t1 1 0 0 -> 0x2
        waitable.join after t1 1 2 0 -> 0x0
        thread.yield before t1 0 0 0
        thread-start@1 before t2 2 0 0
        stream.write-sync@1 before t2 2 0 2
        thread.yield after t1 0 0 0 -> 0x0
        stream.read before t1 1 0 2
        stream.read after t1 1 0 2 -> 0x20
        stream.read before t1 1 8 1
        stream.read after t1 1 8 1 -> 0xffffffff
        waitable-set.wait before t1 2 16 0
        stream.write-sync@1 after t2 2 0 2 -> 0x20
        stream.write-sync@1 before t2 2 8 1
        stream.write-sync@1 after t2 2 8 1 -> 0x10
        stream.drop-writable@1 before t2 2 0 0
        thread-start@1 after t2 2 0 0 -> 0x0
        waitable-set.wait event t1 set=2 code=2 1 17
        stream.drop-readable before t1 1 0 0
        waitable-set.drop after t1 2 0 0 -> 0x0
        task.return before t1 0 0 0
        lift after t1 0 0 0 -> 0x0
        ",
    );
    Ok(())
}

// The callee yields, so its callback runs while the caller waits.
const CALL_LOG: &str = "
    lift before t1 0 0 0
    lift@1 before t1 0 0 0
    lift@1 after t1 0 0 0 -> 0x1
    lower after t1 0 0 0 -> 0x11
    waitable-set.new after t1 0 0 0 -> 0x2
    waitable.join after t1 1 2 0 -> 0x0
    waitable-set.wait before t1 2 16 0
    callback@1 before t1 0 0 0
    task.return@1 before t1 0 0 0
    callback@1 after t1 0 0 0 -> 0x0
    waitable-set.wait event t1 set=2 code=1 1 2
    waitable.join after t1 1 0 0 -> 0x0
    subtask.drop after t1 1 0 0 -> 0x0
    waitable-set.drop after t1 2 0 0 -> 0x0
    task.return before t1 0 0 0
    lift after t1 0 0 0 -> 0x0
";

#[test]
fn async_call_of_another_component() -> Result<()> {
    let ((result,), lines) = compare::<_, (u32,)>(CALL, |_| Ok(()), (41u32,))?;
    assert_eq!(result, 42);
    check(&lines, CALL_LOG);
    Ok(())
}

#[test]
fn each_instance_of_a_definition_gets_its_own_sites() -> Result<()> {
    // Call a second instance of the callee and leave the first unused.
    let wat = CALL.replace(
        r#"(alias export $callee "inc" (func $inc))"#,
        r#"(instance $other (instantiate $callee))
  (alias export $other "inc" (func $inc))"#,
    );
    let out = instrument(&wat::parse_str(&wat)?)?;
    let at: Vec<_> = out
        .sites
        .iter()
        .map(|s| (s.instance, s.definition, s.op))
        .collect();
    assert_eq!(
        at,
        [
            (0, 0, "lower"),
            (0, 0, "waitable-set.new"),
            (0, 0, "waitable.join"),
            (0, 0, "waitable-set.wait"),
            (0, 0, "subtask.drop"),
            (0, 0, "waitable-set.drop"),
            (0, 0, "task.return"),
            (0, 0, "lift"),
            (1, 1, "task.return"),
            (1, 1, "lift"),
            (1, 1, "callback"),
            (2, 1, "task.return"),
            (2, 1, "lift"),
            (2, 1, "callback"),
        ]
    );
    let ((result,), lines) = compare::<_, (u32,)>(&wat, |_| Ok(()), (41u32,))?;
    assert_eq!(result, 42);
    check(&lines, &CALL_LOG.replace("@1", "@2"));
    Ok(())
}

/// `call.wat` as a nested definition of a root whose one site is never called, so the
/// nested instances start at site 1.
fn nested_call() -> String {
    let body = &CALL[CALL.find("(component").unwrap() + "(component".len()..];
    let body = body.trim_end().strip_suffix(')').unwrap();
    format!(
        r#"(component
  (core module $m (memory (export "m") 1))
  (core instance $m (instantiate $m))
  (canon waitable-set.wait (memory (core memory $m "m")) (core func))
  (component $inner {body})
  (instance $i (instantiate $inner))
  (alias export $i "run" (func $run))
  (export "run" (func $run)))"#
    )
}

#[test]
fn instances_nested_twice_add_their_bases() -> Result<()> {
    let wat = nested_call();
    let out = instrument(&wat::parse_str(&wat)?)?;
    let bases: Vec<_> = out
        .sites
        .iter()
        .map(|s| (s.instance, s.definition))
        .collect();
    assert_eq!(
        bases,
        [
            (0, 0),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (2, 2),
            (2, 2),
            (2, 2)
        ]
    );
    let ((result,), lines) = compare::<_, (u32,)>(&wat, |_| Ok(()), (41u32,))?;
    assert_eq!(result, 42);
    let expected = CALL_LOG
        .replace("@1", "@2")
        .lines()
        .map(|l| match l.trim().split_once(' ') {
            Some((op, rest)) if !op.contains('@') => format!("{op}@1 {rest}"),
            _ => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    check(&lines, &expected);
    Ok(())
}

#[test]
fn outer_aliases_follow_the_prefix() -> Result<()> {
    // The callee's lift takes its type from the root, its core module is the root's, and
    // a nested definition instantiates the callee through an outer alias.
    let start = CALL.find("    (core module $m\n").unwrap();
    let end = CALL.find(";; EXIT\n").unwrap() + ";; EXIT\n".len();
    let module = CALL[start..end].replace("(core module $m", "(core module $callee");
    let wat = CALL
        .replace(
            &CALL[start..end],
            "    (alias outer 1 $callee (core module $m))\n",
        )
        .replace(
            "(component $callee",
            &format!(
                r#"(type $inc (func async (param "x" u32) (result u32)))
{module}  (component $callee
    (alias outer 1 $inc (type $inc))"#
            ),
        )
        .replace(
            r#"(func (export "inc") async (param "x" u32) (result u32)"#,
            r#"(func (export "inc") (type $inc)"#,
        )
        .replace(
            r#"(instance $callee (instantiate $callee))"#,
            r#"(component $outer
    (alias outer 1 $callee (component $c))
    (instance $c (instantiate $c))
    (alias export $c "inc" (func $inc))
    (export "inc" (func $inc)))
  (instance $callee (instantiate $outer))"#,
        );
    let ((result,), lines) = compare::<_, (u32,)>(&wat, |_| Ok(()), (41u32,))?;
    assert_eq!(result, 42);
    // The outer definition has no sites. Its callee instance is the second.
    check(&lines, &CALL_LOG.replace("@1", "@2"));
    Ok(())
}

#[test]
fn two_lifts_of_one_core_function_get_their_own_adapters() -> Result<()> {
    let guest = wat::parse_str(
        r#"(component
        (core module $m (func (export "run")))
        (core instance $i (instantiate $m))
        (alias core export $i "run" (core func $run))
        (func (export "a") async (canon lift (core func $run) async))
        (func (export "b") async (canon lift (core func $run) async)))"#,
    )?;
    let out = instrument(&guest)?;
    assert_eq!(
        functions(&out),
        [(0, "lift", vec!["a"]), (0, "lift", vec!["b"])]
    );
    // Each root lift enters a different adapter, and neither enters the guest's function.
    let mut entries = Vec::new();
    for payload in Parser::new(0).parse_all(&out.component) {
        if let Payload::ComponentCanonicalSection(section) = payload? {
            for op in section {
                if let wasmparser::CanonicalFunction::Lift {
                    core_func_index, ..
                } = op?
                {
                    entries.push(core_func_index);
                }
            }
        }
    }
    let original = 0;
    assert_eq!(entries.len(), 2);
    assert!(
        entries[0] != entries[1] && !entries.contains(&original),
        "{entries:?}"
    );
    Component::new(&engine(), &out.component)?;
    Ok(())
}

#[test]
fn rejects_what_cannot_take_the_hooks() -> Result<()> {
    for bytes in [
        wat::parse_str("(module)")?,
        b"(component)".to_vec(),
        wat::parse_str("(component (core module))")?[..12].to_vec(),
    ] {
        assert!(instrument(&bytes).is_err());
    }
    let hooked = r#"(component $c
    (core module $m (func (export "run")))
    (core instance $i (instantiate $m))
    (func (export "run") async (canon lift (core func $i "run") async)))"#;
    let exported = format!(r#"(component {hooked} (export "c" (component $c)))"#);
    let err = instrument(&wat::parse_str(&exported)?).err().unwrap();
    assert!(err.to_string().contains("cannot export"), "{err}");
    let passed = format!(
        r#"(component {hooked}
  (component $user (import "c" (component)))
  (instance (instantiate $user (with "c" (component $c)))))"#
    );
    let err = instrument(&wat::parse_str(&passed)?).err().unwrap();
    assert!(err.to_string().contains("cannot pass"), "{err}");
    // The provider's `get` is called by a sibling and, once exported, by the host.
    let both = WIRING.replace(
        r#"(export "run" (func $external "run"))"#,
        r#"(export "run" (func $external "run"))
  (export "get" (func $p "get"))"#,
    );
    let err = instrument(&wat::parse_str(&both)?).err().unwrap();
    assert!(
        err.to_string().contains("calls its own export `get`"),
        "{err}"
    );
    let imported = r#"(component
  (import "c" (component $c))
  (instance (instantiate $c)))"#;
    let err = instrument(&wat::parse_str(imported)?).err().unwrap();
    assert!(err.to_string().contains("imported"), "{err}");
    Ok(())
}

fn functions(out: &Instrumented) -> Vec<(u32, &str, Vec<&str>)> {
    out.sites
        .iter()
        .map(|s| {
            let names = s.functions.iter().map(String::as_str).collect();
            (s.instance, s.op, names)
        })
        .collect()
}

// One definition, instantiated with the host's `get` and with a sibling's.
const WIRING: &str = r#"(component
  (import "host" (instance $host (export "get" (func async (result u32)))))
  (component $user
    (import "get" (func $get async (result u32)))
    (core module $m (memory (export "mem") 1))
    (core instance $m (instantiate $m))
    (canon lower (func $get) async (memory (core memory $m "mem")) (core func $get))
    (core module $g
      (import "" "get" (func (param i32) (result i32)))
      (func (export "run")))
    (core instance $g (instantiate $g (with "" (instance (export "get" (func $get))))))
    (func (export "run") async (canon lift (core func $g "run") async)))
  (component $provider
    (canon task.return (result u32) (core func $return))
    (core module $p
      (import "" "return" (func $return (param i32)))
      (func (export "get") (call $return (i32.const 7))))
    (core instance $p (instantiate $p (with "" (instance (export "return" (func $return))))))
    (func (export "get") async (result u32) (canon lift (core func $p "get") async)))
  (instance $p (instantiate $provider))
  (instance $external (instantiate $user (with "get" (func $host "get"))))
  (instance $internal (instantiate $user (with "get" (func $p "get"))))
  (export "run" (func $external "run"))
  (export "api" (instance $external)))"#;

#[test]
fn each_instance_resolves_its_own_wiring() -> Result<()> {
    let out = instrument(&wat::parse_str(WIRING)?)?;
    assert_eq!(
        functions(&out),
        [
            // The provider is only called by the second user.
            (1, "task.return", vec![]),
            (1, "lift", vec![]),
            (2, "lower", vec!["host.get"]),
            (2, "lift", vec!["run", "api.run"]),
            (3, "lower", vec![]),
            (3, "lift", vec![]),
        ]
    );
    Ok(())
}

fn core_modules(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut modules = Vec::new();
    let mut depth = 0;
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.unwrap() {
            Payload::ModuleSection {
                unchecked_range, ..
            } => {
                if depth == 0 {
                    modules.push(
                        bytes[unchecked_range.start as usize..unchecked_range.end as usize]
                            .to_vec(),
                    );
                }
                depth += 1;
            }
            Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth > 0 => depth -= 1,
            _ => {}
        }
    }
    modules
}

#[test]
fn keeps_every_core_module_and_imports_the_hooks_first() -> Result<()> {
    for wat in [FUTURE, STREAM, CALL] {
        let guest = wat::parse_str(wat)?;
        let out = instrument(&guest)?.component;
        let rewritten = core_modules(&out);
        for module in core_modules(&guest) {
            assert!(rewritten.contains(&module), "a guest core module changed");
        }
        let first = Parser::new(0)
            .parse_all(&out)
            .find_map(|p| match p.unwrap() {
                Payload::ComponentImportSection(s) => {
                    Some(s.into_iter().next().unwrap().unwrap().name.name.to_string())
                }
                _ => None,
            });
        assert_eq!(first.as_deref(), Some(INTERFACE));
    }
    Ok(())
}

#[test]
fn synchronous_guest_is_left_alone() -> Result<()> {
    let guest = wat::parse_str(
        r#"(component
        (import "get" (func $get (result u32)))
        (canon lower (func $get) (core func $get))
        (core module $m
            (import "" "get" (func $get (result i32)))
            (func (export "run") (result i32) call $get))
        (core instance $i (instantiate $m (with "" (instance (export "get" (func $get))))))
        (func (export "run") (result u32) (canon lift (core func $i "run"))))"#,
    )?;
    let out = instrument(&guest)?;
    assert!(out.sites.is_empty());
    assert_eq!(out.component, guest);
    Ok(())
}

#[test]
fn site_list_names_each_hooked_operation() -> Result<()> {
    let out = instrument(&wat::parse_str(FUTURE)?)?;
    let ops: Vec<_> = out.sites.iter().map(|s| s.op).collect();
    assert_eq!(
        ops,
        [
            "thread.new-indirect",
            "thread-start",
            "thread.suspend",
            "thread.yield",
            "future.read",
            "future.drop-readable",
            "waitable-set.new",
            "waitable.join",
            "waitable-set.wait",
            "waitable-set.poll",
            "waitable-set.drop",
            "task.return",
            "lift",
            "callback",
        ]
    );
    let lift = out.sites.iter().find(|s| s.op == "lift").unwrap();
    assert_eq!(lift.functions, ["run"]);
    Ok(())
}

#[test]
fn each_thread_site_gets_its_own_trampoline() -> Result<()> {
    // A second, unused thread.new-indirect site shares the guest table.
    let wat = FUTURE.replace(
        "(canon thread.resume-later ",
        "(canon thread.new-indirect $sibling (core table $memory \"table\") (core func $spawn2))\n  (canon thread.resume-later ",
    );
    let out = instrument(&wat::parse_str(&wat)?)?;
    let starts = out.sites.iter().filter(|s| s.op == "thread-start").count();
    assert_eq!(starts, 2);
    // The used site still runs its own start function.
    let engine = engine();
    Component::new(&engine, &out.component)?;
    Ok(())
}
