//! Record rewritten guests under Wasmtime. The test host plays both WIT proxies: it reports the
//! export calls it makes and the import calls it answers, and passes the hooks on, all to one
//! [`Recorder`].
use abi_instrument::{INTERFACE, instrument};
use abi_proxy::{Op, Recorder, Site};
use std::task::Poll;
use trace::Line;
use wasmtime::StoreContextMut;
use wasmtime::component::{Accessor, Component, Linker};
use wasmtime::{Config, Engine, Result, Store};

const OVERLAP: &str = include_str!("fixtures/overlap.wat");
const CALL: &str = include_str!("../../abi-instrument/tests/fixtures/call.wat");

struct Host {
    rec: Recorder,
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
            s.data_mut().rec.before(site, t, a, b, c).map_err(err)
        },
    )?;
    i.func_wrap(
        "after",
        |mut s: StoreContextMut<Host>, (site, t, a, b, c, r): (u32, u32, u32, u32, u32, u64)| {
            s.data_mut().rec.after(site, t, a, b, c, r).map_err(err)
        },
    )?;
    i.func_wrap(
        "event",
        |mut s: StoreContextMut<Host>,
         (site, t, set, code, payload): (u32, u32, u32, u32, Vec<(u32, u32)>)| {
            s.data_mut()
                .rec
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
                    .with(|mut s| s.data_mut().rec.call("get".into(), vec![x.to_string()]))
                    .map_err(err)?;
                if x >= 100 {
                    turns(3).await;
                }
                let r = x * 10;
                a.with(|mut s| s.data_mut().rec.ret(&subtask, Some(r.to_string())))
                    .map_err(err)?;
                Ok((r,))
            })
        })
}

/// Instruments `wat`, and calls each `(export, x)` concurrently, in order, as the exports proxy
/// would. Returns the results and the trace.
fn record(
    wat: &str,
    link: impl Fn(&mut Linker<Host>) -> Result<()>,
    calls: &[(&'static str, u32)],
) -> Result<(Vec<u32>, Vec<Line>)> {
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
    let engine = engine();
    let component = Component::new(&engine, &out.component)?;
    let mut linker = Linker::new(&engine);
    link_hooks(&mut linker)?;
    link(&mut linker)?;
    let mut store = Store::new(
        &engine,
        Host {
            rec: Recorder::new(sites),
        },
    );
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
                        .with(|mut s| s.data_mut().rec.export(name.into(), vec![x.to_string()]))
                        .map_err(err)?;
                    let (r,) = func.call_concurrent(a, (x,)).await?;
                    a.with(|mut s| s.data_mut().rec.export_ret(&task, Some(r.to_string())))
                        .map_err(err)?;
                    wasmtime::error::Ok(r)
                });
                futures::future::try_join_all(calls).await
            })
            .await?
    })?;
    let lines = store.data_mut().rec.take_lines();
    Ok((results, lines))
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
    Ok(())
}
