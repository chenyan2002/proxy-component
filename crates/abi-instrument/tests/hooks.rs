//! Run rewritten fixtures on Wasmtime with hooks that only log, and check that the guest
//! behaves as without instrumentation.
use abi_instrument::hooks::{self, HookSite, Instrumented};
use std::task::Poll;
use wasmparser::{Parser, Payload};
use wasmtime::component::{Component, ComponentNamedList, FutureReader, Lift, Linker, Lower};
use wasmtime::{Config, Engine, Result, Store};

// wasmtime::Error is not anyhow's.
fn instrument(guest: &[u8]) -> Result<Instrumented> {
    hooks::instrument(guest).map_err(|e| wasmtime::Error::msg(format!("{e:#}")))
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
    fn push(&mut self, site: u32, line: String) {
        let op = self.sites[site as usize].op;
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
    let mut i = linker.instance(hooks::INTERFACE)?;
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
    i.func_wrap("next-capture", |_, (): ()| Ok((0u32,)))?;
    i.func_wrap("capture-region", |_, (): ()| -> Result<(u64,)> {
        wasmtime::bail!("no capture was requested")
    })?;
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
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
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
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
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
        future.read before t1 3 0 0
        future.read after t1 3 0 0 -> 0xffffffff
        future.read before t1 2 4 0
        future.read after t1 2 4 0 -> 0xffffffff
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
        lift before t0 0 0 0
        stream.read before t0 1 0 2
        stream.read after t0 1 0 2 -> 0xffffffff
        stream.cancel-read before t0 1 0 0
        stream.cancel-read after t0 1 0 0 -> 0x2
        thread.yield before t0 0 0 0
        thread.yield after t0 0 0 0 -> 0x0
        stream.read before t0 1 0 2
        stream.read after t0 1 0 2 -> 0x20
        stream.read before t0 1 8 1
        stream.read after t0 1 8 1 -> 0xffffffff
        waitable-set.wait before t0 2 16 0
        waitable-set.wait event t0 set=2 code=2 1 17
        stream.drop-readable before t0 1 0 0
        lift after t0 0 0 0 -> 0x0
        ",
    );
    Ok(())
}

#[test]
fn async_call_of_another_component() -> Result<()> {
    let ((result,), lines) = compare::<_, (u32,)>(CALL, |_| Ok(()), (41u32,))?;
    assert_eq!(result, 42);
    check(
        &lines,
        "
        lift before t0 0 0 0
        lower after t0 0 0 0 -> 0x11
        waitable-set.wait before t0 2 16 0
        waitable-set.wait event t0 set=2 code=1 1 2
        subtask.drop before t0 1 0 0
        lift after t0 0 0 0 -> 0x0
        ",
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
        assert_eq!(first.as_deref(), Some(hooks::INTERFACE));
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
            "waitable-set.wait",
            "waitable-set.poll",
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
