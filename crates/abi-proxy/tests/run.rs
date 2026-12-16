//! Record and replay rewritten guests under Wasmtime. The test host plays both WIT proxies: it
//! reports the export calls it makes and the import calls it answers, and passes the hooks on,
//! all to one [`Runtime`]. In a replay it calls the exports the trace has, and its imports
//! answer from the trace.
use abi_instrument::{INTERFACE, instrument};
use abi_proxy::{Export, Op, Runtime, Site};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::task::Poll;
use trace::{Event, Line};
use wasmtime::StoreContextMut;
use wasmtime::component::{Accessor, Component, Instance, Linker, TypedFunc};
use wasmtime::{Config, Engine, Result, Store};

const OVERLAP: &str = include_str!("fixtures/overlap.wat");
const CALL: &str = include_str!("../../abi-instrument/tests/fixtures/call.wat");

struct Host {
    rt: Runtime,
}

fn err(e: abi_proxy::Error) -> wasmtime::Error {
    wasmtime::Error::msg(e.to_string())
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

fn link_hooks(linker: &mut Linker<Host>) -> Result<()> {
    let mut i = linker.instance(INTERFACE)?;
    i.func_wrap(
        "before",
        |mut s: StoreContextMut<Host>, (site, t, a, b, c): (u32, u32, u32, u32, u32)| {
            s.data_mut().rt.before(site, t, a, b, c).map_err(err)
        },
    )?;
    i.func_wrap(
        "after",
        |mut s: StoreContextMut<Host>, (site, t, a, b, c, r): (u32, u32, u32, u32, u32, u64)| {
            s.data_mut().rt.after(site, t, a, b, c, r).map_err(err)
        },
    )?;
    i.func_wrap(
        "event",
        |mut s: StoreContextMut<Host>,
         (site, t, set, code, payload): (u32, u32, u32, u32, Vec<(u32, u32)>)| {
            s.data_mut()
                .rt
                .event(site, t, set, code, payload[0])
                .map_err(err)
        },
    )?;
    i.func_wrap("next-capture", |_, (): ()| Ok((0u32,)))?;
    i.func_wrap("capture-region", |_, (): ()| -> Result<(u64,)> {
        wasmtime::bail!("no capture was requested")
    })?;
    Ok(())
}

/// Pending for `n` polls.
async fn turns(mut n: u32) {
    std::future::poll_fn(move |cx| {
        if n == 0 {
            Poll::Ready(())
        } else {
            n -= 1;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    })
    .await
}

/// The imports proxy of `overlap.wat`: `get(x)` is `x * 10`, at once for x < 100.
fn link_get(linker: &mut Linker<Host>) -> Result<()> {
    linker
        .root()
        .func_wrap_concurrent("get", |a: &Accessor<Host>, (x,): (u32,)| {
            Box::pin(async move {
                let subtask = a
                    .with(|mut s| s.data_mut().rt.call("get".into(), vec![x.to_string()]))
                    .map_err(err)?;
                if x >= 100 {
                    turns(3).await;
                }
                let r = x * 10;
                a.with(|mut s| s.data_mut().rt.ret(&subtask, Some(r.to_string())))
                    .map_err(err)?;
                Ok((r,))
            })
        })
}

/// The imports proxy of `overlap.wat` in a replay: the trace answers `get`.
fn replay_get(linker: &mut Linker<Host>) -> Result<()> {
    linker
        .root()
        .func_wrap_concurrent("get", |a: &Accessor<Host>, (x,): (u32,)| {
            Box::pin(async move {
                let reply = a
                    .with(|mut s| {
                        s.data_mut()
                            .rt
                            .replay_call("get".into(), vec![x.to_string()])
                    })
                    .map_err(err)?;
                let ret = reply.get().await.map_err(err)?;
                let ret: u32 = ret.expect("get returns a value").parse()?;
                Ok((ret,))
            })
        })
}

/// `wat`, instrumented, and its hook sites.
fn instrumented(wat: &str) -> Result<(Vec<u8>, Vec<Site>)> {
    let out =
        instrument(&wat::parse_str(wat)?).map_err(|e| wasmtime::Error::msg(format!("{e:#}")))?;
    let sites = out
        .sites
        .iter()
        .map(|s| Site {
            op: Op::of(s.op),
            instance: s.instance,
            functions: s.functions.clone(),
        })
        .collect();
    Ok((out.component, sites))
}

fn store(
    wat: &str,
    link: impl Fn(&mut Linker<Host>) -> Result<()>,
    rt: impl FnOnce(Vec<Site>) -> Runtime,
) -> Result<(Store<Host>, Linker<Host>, Component)> {
    let (component, sites) = instrumented(wat)?;
    let engine = engine();
    let component = Component::new(&engine, &component)?;
    let mut linker = Linker::new(&engine);
    link_hooks(&mut linker)?;
    link(&mut linker)?;
    let store = Store::new(&engine, Host { rt: rt(sites) });
    Ok((store, linker, component))
}

/// Instruments `wat`, and calls each `(export, x)` concurrently, in order, as the exports proxy
/// would. Returns the results and the trace.
fn record(
    wat: &str,
    link: impl Fn(&mut Linker<Host>) -> Result<()>,
    calls: &[(&'static str, u32)],
) -> Result<(Vec<u32>, Vec<Line>)> {
    let (mut store, linker, component) = store(wat, link, Runtime::record)?;
    let results = futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let funcs = calls
            .iter()
            .map(|(name, x)| {
                Ok((
                    *name,
                    *x,
                    instance.get_typed_func::<(u32,), (u32,)>(&mut store, name)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        store
            .run_concurrent(async |a| {
                let calls = funcs.into_iter().map(|(name, x, func)| async move {
                    let task = a
                        .with(|mut s| s.data_mut().rt.export(name.into(), vec![x.to_string()]))
                        .map_err(err)?;
                    let (r,) = func.call_concurrent(a, (x,)).await?;
                    a.with(|mut s| s.data_mut().rt.export_ret(&task, Some(r.to_string())))
                        .map_err(err)?;
                    wasmtime::error::Ok(r)
                });
                futures::future::try_join_all(calls).await
            })
            .await?
    })?;
    let lines = store.data_mut().rt.take_lines();
    Ok((results, lines))
}

type Funcs = HashMap<String, TypedFunc<(u32,), (u32,)>>;
type Boxed<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + 'a>>;

/// The exports `trace` calls, all `func(x: u32) -> u32` here.
fn exports(store: &mut Store<Host>, instance: Instance, trace: &[Line]) -> Result<Funcs> {
    let mut funcs = Funcs::new();
    for line in trace {
        if let Event::Export { method, .. } = &line.event
            && !funcs.contains_key(method)
        {
            let func = instance.get_typed_func(&mut *store, method.as_str())?;
            funcs.insert(method.clone(), func);
        }
    }
    Ok(funcs)
}

fn next_export(a: &Accessor<Host>) -> Boxed<'_, Option<Export>> {
    Box::pin(async move {
        let reply = a.with(|mut s| s.data_mut().rt.next_export()).map_err(err)?;
        reply.get().await.map_err(err)
    })
}

/// Calls `export`, the `n`th, and reports its result.
fn call<'a>(
    a: &'a Accessor<Host>,
    funcs: &Funcs,
    n: usize,
    export: Export,
) -> Boxed<'a, (usize, u32)> {
    let func = funcs[&export.method];
    Box::pin(async move {
        let x = export.args[0].parse()?;
        let (r,) = func.call_concurrent(a, (x,)).await?;
        a.with(|mut s| {
            s.data_mut()
                .rt
                .export_ret(&export.task, Some(r.to_string()))
        })
        .map_err(err)?;
        Ok((n, r))
    })
}

/// The exports proxy's loop: takes the next export as soon as the runtime gives it, and runs the
/// calls concurrently. Returns their results, in the order of the calls.
async fn drive(a: &Accessor<Host>, funcs: &Funcs) -> Result<Vec<u32>> {
    let mut results = Vec::new();
    let mut running = FuturesUnordered::new();
    let mut next = Some(next_export(a));
    std::future::poll_fn(|cx| -> Poll<Result<()>> {
        loop {
            if let Some(f) = next.as_mut()
                && let Poll::Ready(export) = f.as_mut().poll(cx)
            {
                next = match export? {
                    Some(export) => {
                        running.push(call(a, funcs, results.len(), export));
                        results.push(None);
                        Some(next_export(a))
                    }
                    None => None,
                };
                continue;
            }
            match running.poll_next_unpin(cx) {
                Poll::Ready(Some(r)) => {
                    let (n, r) = r?;
                    results[n] = Some(r);
                }
                Poll::Ready(None) if next.is_none() => return Poll::Ready(Ok(())),
                _ => return Poll::Pending,
            }
        }
    })
    .await?;
    Ok(results.into_iter().map(Option::unwrap).collect())
}

/// Replays `trace` on `wat`, instrumented, as the exports proxy would: it calls each export the
/// runtime gives it, concurrently, until the trace has no more. Returns the results, in the
/// order of the calls.
fn replay(
    wat: &str,
    link: impl Fn(&mut Linker<Host>) -> Result<()>,
    trace: &[Line],
) -> Result<Vec<u32>> {
    let (mut store, linker, component) =
        store(wat, link, |sites| Runtime::replay(sites, trace.to_vec()))?;
    let results = futures::executor::block_on(async {
        let instance = linker.instantiate_async(&mut store, &component).await?;
        let funcs = exports(&mut store, instance, trace)?;
        store
            .run_concurrent(async |a| drive(a, &funcs).await)
            .await?
    })?;
    store.data().rt.finish().map_err(err)?;
    Ok(results)
}

/// The lines of `task`, without it.
fn of(lines: &[Line], task: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|l| l.task.as_deref() == Some(task))
        .map(|l| {
            let mut l = l.clone();
            l.task = None;
            trace::json(&l)
        })
        .collect()
}

fn position(lines: &[Line], text: &str) -> usize {
    lines
        .iter()
        .position(|l| trace::json(l) == text)
        .unwrap_or_else(|| panic!("no line {text}"))
}

#[test]
fn overlapping_exports_record_their_own_turns() -> Result<()> {
    let calls = [
        ("run", 1),
        ("run", 2),
        ("tick", 7),
        ("fetch", 5),
        ("block", 3),
    ];
    let (results, lines) = record(OVERLAP, link_get, &calls)?;
    print!("{}", trace::print(&lines));
    assert_eq!(results, [10 + 1010, 20 + 1020, 7 + 1, 1050, 1030]);
    // Each task's lines, whatever the interleaving.
    assert_eq!(
        of(&lines, "#task-1"),
        [
            r#"{"Export":{"method":"run","args":["1"]}}"#,
            // At once: the result at the call site.
            r##"{"Call":{"subtask":"#subtask-1","method":"get","args":["1"]}}"##,
            r##"{"Ret":{"subtask":"#subtask-1","ret":"10"}}"##,
            // Pending: a poll misses, and a wait gets it.
            r##"{"Call":{"subtask":"#subtask-2","method":"get","args":["101"]}}"##,
            r#"{"Poll":{"source":null}}"#,
            r#"{"Wait":{}}"#,
            r##"{"Deliver":{"source":"#subtask-2","ret":"1010"}}"##,
            r#"{"ExportRet":{"ret":"1020"}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-3"),
        [
            r#"{"Export":{"method":"tick","args":["7"]}}"#,
            r#"{"Yield":{}}"#,
            // The callback, with no event.
            r#"{"Resume":{}}"#,
            r#"{"ExportRet":{"ret":"8"}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-4"),
        [
            r#"{"Export":{"method":"fetch","args":["5"]}}"#,
            r##"{"Call":{"subtask":"#subtask-5","method":"get","args":["105"]}}"##,
            r#"{"Wait":{}}"#,
            // The callback, with the subtask's return.
            r##"{"Deliver":{"source":"#subtask-5","ret":"1050"}}"##,
            r#"{"ExportRet":{"ret":"1050"}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-5"),
        [
            r#"{"Export":{"method":"block","args":["3"]}}"#,
            // A synchronous call: the result at the call site, after the caller blocked.
            r##"{"Call":{"subtask":"#subtask-6","method":"get","args":["103"]}}"##,
            r##"{"Ret":{"subtask":"#subtask-6","ret":"1030"}}"##,
            r#"{"ExportRet":{"ret":"1030"}}"#,
        ]
    );
    // Results are in the trace where the guest got them: the task-2 turn ran while task-1 waited,
    // and task-5's call blocked while the others ran.
    let at = |text| position(&lines, text);
    assert!(at(r##"{"task":"#task-1","Wait":{}}"##) < at(r##"{"task":"#task-2","Wait":{}}"##));
    assert!(
        at(r##"{"task":"#task-2","Wait":{}}"##)
            < at(r##"{"task":"#task-1","Deliver":{"source":"#subtask-2","ret":"1010"}}"##)
    );
    assert!(
        at(r##"{"task":"#task-4","Wait":{}}"##)
            < at(r##"{"task":"#task-5","Ret":{"subtask":"#subtask-6","ret":"1030"}}"##)
    );
    // The trace reads back as written.
    assert_eq!(trace::parse(&trace::print(&lines)), lines);
    // And replays, with no host: the trace answers every call, each in its turn.
    assert_eq!(replay(OVERLAP, replay_get, &lines)?, results);
    Ok(())
}

/// The trace of `overlap.wat`'s calls, with `edit` applied to its text.
fn tampered(edit: impl Fn(String) -> String) -> Result<Vec<Line>> {
    let calls = [("run", 1), ("tick", 7), ("block", 3)];
    let (_, lines) = record(OVERLAP, link_get, &calls)?;
    let text = trace::print(&lines);
    let edited = edit(text.clone());
    assert_ne!(edited, text, "the edit changes the trace");
    Ok(trace::parse(&edited))
}

fn replay_error(trace: &[Line]) -> String {
    format!("{:#}", replay(OVERLAP, replay_get, trace).unwrap_err())
}

#[test]
fn a_replay_checks_the_guest_s_calls() -> Result<()> {
    let trace = tampered(|t| t.replace(r#""args":["101"]"#, r#""args":["102"]"#))?;
    let e = replay_error(&trace);
    assert!(
        e.contains(r##"the trace has {"task":"#task-1","Call":{"subtask":"#subtask-2","method":"get","args":["102"]}}, but the run has {"task":"#task-1","Call":{"subtask":"#subtask-2","method":"get","args":["101"]}}"##),
        "{e}"
    );
    Ok(())
}

#[test]
fn a_replay_checks_the_export_s_result() -> Result<()> {
    // The guest adds what the trace delivers, so its result is no longer the trace's.
    let trace = tampered(|t| t.replace(r#""ret":"1010""#, r#""ret":"1011""#))?;
    let e = replay_error(&trace);
    assert!(
        e.contains(r##"the trace has {"task":"#task-1","ExportRet":{"ret":"1020"}}, but the run has {"task":"#task-1","ExportRet":{"ret":"1021"}}"##),
        "{e}"
    );
    Ok(())
}

#[test]
fn a_replay_runs_to_the_end_of_the_trace() -> Result<()> {
    let mut trace = tampered(|t| t.replace("\"tick\"", "\"tock\""))?;
    trace.retain(|l| !matches!(&l.event, Event::Export { method, .. } if method == "tock"));
    trace.retain(|l| l.task.as_deref() != Some("#task-2"));
    // The run ends where the trace does: a tick the trace lacks is never called.
    assert_eq!(replay(OVERLAP, replay_get, &trace)?, [1020, 1030]);
    // A trace with a line the run never reaches fails.
    let mut longer = trace.clone();
    longer.push(Line::new(Some("#task-1".into()), Event::Yield {}));
    let e = replay_error(&longer);
    assert!(
        e.contains(r##"the run ended before the trace's {"task":"#task-1","Yield":{}}"##),
        "{e}"
    );
    Ok(())
}

#[test]
fn a_call_between_instances_has_no_method() -> Result<()> {
    let (results, lines) = record(CALL, |_| Ok(()), &[("run", 41)])?;
    assert_eq!(results, [42]);
    // The callee's task has no Export: no proxy called it. Its call is in the caller's turn,
    // before the callee's own lines.
    assert_eq!(
        trace::print(&lines),
        r##"{"task":"#task-1","Export":{"method":"run","args":["41"]}}
{"task":"#task-1","Call":{"subtask":"#subtask-1","args":[]}}
{"task":"#task-2","Yield":{}}
{"task":"#task-1","Wait":{}}
{"task":"#task-2","Resume":{}}
{"task":"#task-1","Deliver":{"source":"#subtask-1"}}
{"task":"#task-1","ExportRet":{"ret":"42"}}
"##
    );
    assert_eq!(replay(CALL, |_| Ok(()), &lines)?, results);
    Ok(())
}
