//! Record and replay rewritten guests under Wasmtime. The test host plays both WIT proxies: it
//! reports the export calls it makes and the import calls it answers, and passes the hooks on,
//! all to one [`Runtime`]. In a replay it calls the exports the trace has, and its imports
//! answer from the trace.
use abi_instrument::{INTERFACE, instrument};
use abi_proxy::{
    Context, Error, Export, ExportEvent, Mode, Op, Reader, Record, Replay, Runtime, Site, Writer,
};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use gamma::{EndKind, Gamma, Kind, Location, Slot};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::task::Poll;
use trace::{Cursor, Event, Line, Ready, Returned, Side, WaitableEvent};
use wasmtime::StoreContextMut;
use wasmtime::component::{Accessor, Component, Instance, Linker, TypedFunc};
use wasmtime::{Config, Engine, Result, Store};

const OVERLAP: &str = include_str!("fixtures/overlap.wat");
const CALL: &str = include_str!("../../abi-instrument/tests/fixtures/call.wat");

/// Γ in-process.
struct LocalGamma(Gamma);

/// A record's trace in-process: the lines written so far.
struct Lines(Vec<Line>);

/// A replay's trace in-process.
struct Trace(Cursor);

fn gamma_err(e: gamma::Error) -> Error {
    Error(e.to_string())
}

impl Context for LocalGamma {
    fn open(
        &mut self,
        kind: Kind,
        label: Option<&str>,
        task: Option<&str>,
    ) -> Result<String, Error> {
        self.0.open(kind, label, task).map_err(gamma_err)
    }
    fn attach(&mut self, label: &str, kind: Kind, location: Location) -> Result<(), Error> {
        self.0.attach(label, &kind, location).map_err(gamma_err)
    }
    fn close(&mut self, label: &str, kind: Kind) -> Result<(), Error> {
        self.0.close(label, &kind).map(drop).map_err(gamma_err)
    }
    fn label_of(&self, kind: Kind, location: Location) -> Option<String> {
        self.0.label_of(&kind, location).map(str::to_string)
    }
    fn ends_in_guest(&self, kind: Kind, end: EndKind) -> Vec<String> {
        let labels = self.0.ends_in_guest(&kind, end);
        labels.into_iter().map(str::to_string).collect()
    }
    fn end_scope(&mut self, task: &str) {
        self.0.end_lends(task)
    }
    fn running(&self, slot: Slot) -> Option<(String, Option<String>)> {
        let (task, thread) = self.0.running(slot)?;
        Some((task.to_string(), thread.map(str::to_string)))
    }
    fn has_task(&self) -> bool {
        self.0.bindings().any(|(_, b)| b.kind == Kind::Task)
    }
}

impl Writer for Lines {
    fn write(&mut self, line: Line) {
        self.0.push(line)
    }
}

impl Reader for Trace {
    fn check(&mut self, line: Line) -> Result<(), Error> {
        self.0.push(&line).map_err(Error)
    }
    fn next(&self) -> Option<Line> {
        self.0.next().cloned()
    }
    fn next_of(&self, side: &Side) -> Option<Line> {
        self.0.next_of(side).cloned()
    }
    fn pending(&self) -> Option<Line> {
        self.0.pending().cloned()
    }
    fn finish(&self) -> Result<(), Error> {
        self.0.finish().map_err(Error)
    }
}

type Recording = Record<Lines>;
type Replaying = Replay<Trace>;

/// Records a run, in-process.
fn record_runtime(sites: Vec<Site>) -> Runtime<LocalGamma, Recording> {
    let mode = Record::new(Lines(Vec::new()));
    Runtime::new(sites, LocalGamma(Gamma::new()), mode)
}

/// Replays `trace`, in-process.
fn replay_runtime(sites: Vec<Site>, trace: Vec<Line>) -> Runtime<LocalGamma, Replaying> {
    let mode = Replay::new(Trace(Cursor::new(trace)));
    Runtime::new(sites, LocalGamma(Gamma::new()), mode)
}

/// The lines recorded since the last call.
fn take_lines(rt: &mut Runtime<LocalGamma, Recording>) -> Vec<Line> {
    std::mem::take(&mut rt.mode_mut().trace_mut().0)
}

/// A mode a store's data can hold.
trait HostMode: Mode<LocalGamma> + Send + 'static {}
impl<M: Mode<LocalGamma> + Send + 'static> HostMode for M {}

struct Host<M: HostMode> {
    rt: Runtime<LocalGamma, M>,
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

fn link_hooks<M: HostMode>(linker: &mut Linker<Host<M>>) -> Result<()> {
    let mut i = linker.instance(INTERFACE)?;
    i.func_wrap(
        "before",
        |mut s: StoreContextMut<Host<M>>, (site, t, a, b, c): (u32, u32, u32, u32, u32)| {
            s.data_mut().rt.before(site, t, a, b, c).map_err(err)
        },
    )?;
    i.func_wrap(
        "after",
        |mut s: StoreContextMut<Host<M>>, (site, t, a, b, c, r): (u32, u32, u32, u32, u32, u64)| {
            s.data_mut().rt.after(site, t, a, b, c, r).map_err(err)
        },
    )?;
    i.func_wrap(
        "event",
        |mut s: StoreContextMut<Host<M>>,
         (site, t, set, code, payload): (u32, u32, u32, u32, Vec<(u32, u32)>)| {
            s.data_mut()
                .rt
                .event(site, t, set, code, payload[0])
                .map_err(err)
        },
    )?;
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
fn link_get(linker: &mut Linker<Host<Recording>>) -> Result<()> {
    linker
        .root()
        .func_wrap_concurrent("get", |a: &Accessor<Host<Recording>>, (x,): (u32,)| {
            Box::pin(async move {
                let subtask = a
                    .with(|mut s| s.data_mut().rt.call("get".into(), vec![x.to_string()]))
                    .map_err(err)?;
                if x >= 100 {
                    turns(3).await;
                }
                let r = x * 10;
                a.with(|mut s| s.data_mut().rt.ret(&subtask, Some(r.to_string()), None))
                    .map_err(err)?;
                Ok((r,))
            })
        })
}

/// The imports proxy of `overlap.wat` in a replay: the trace answers `get`.
fn replay_get(linker: &mut Linker<Host<Replaying>>) -> Result<()> {
    linker
        .root()
        .func_wrap_concurrent("get", |a: &Accessor<Host<Replaying>>, (x,): (u32,)| {
            Box::pin(async move {
                let (args, reply) = a
                    .with(|mut s| s.data_mut().rt.call("get".into()))
                    .map_err(err)?;
                if args != [x.to_string()] {
                    return Err(err(Error(format!(
                        "get({x}), but the trace has get({args:?})"
                    ))));
                }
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

fn store<M: HostMode>(
    wat: &str,
    link: impl Fn(&mut Linker<Host<M>>) -> Result<()>,
    rt: impl FnOnce(Vec<Site>) -> Runtime<LocalGamma, M>,
) -> Result<(Store<Host<M>>, Linker<Host<M>>, Component)> {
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
    link: impl Fn(&mut Linker<Host<Recording>>) -> Result<()>,
    calls: &[(&'static str, u32)],
) -> Result<(Vec<u32>, Vec<Line>)> {
    let (mut store, linker, component) = store(wat, link, record_runtime)?;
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
                        .with(|mut s| {
                            let rt = &mut s.data_mut().rt;
                            let task = rt.open_export()?;
                            rt.export(&task, name.into(), vec![x.to_string()])?;
                            Ok(task)
                        })
                        .map_err(err)?;
                    let (r,) = func.call_concurrent(a, (x,)).await?;
                    a.with(|mut s| s.data_mut().rt.export_ret(&task, Some(r.to_string()), None))
                        .map_err(err)?;
                    wasmtime::error::Ok(r)
                });
                futures::future::try_join_all(calls).await
            })
            .await?
    })?;
    let lines = take_lines(&mut store.data_mut().rt);
    Ok((results, lines))
}

type Funcs = HashMap<String, TypedFunc<(u32,), (u32,)>>;
type Boxed<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + 'a>>;

/// The exports `trace` calls, all `func(x: u32) -> u32` here.
fn exports(
    store: &mut Store<Host<Replaying>>,
    instance: Instance,
    trace: &[Line],
) -> Result<Funcs> {
    let mut funcs = Funcs::new();
    for line in trace {
        if let Event::Export(trace::ExportCall { method, .. }) = &line.event
            && !funcs.contains_key(method)
        {
            let func = instance.get_typed_func(&mut *store, method.as_str())?;
            funcs.insert(method.clone(), func);
        }
    }
    Ok(funcs)
}

fn next_export(a: &Accessor<Host<Replaying>>) -> Boxed<'_, Option<Export>> {
    Box::pin(async move {
        let reply = a.with(|mut s| s.data_mut().rt.next_export()).map_err(err)?;
        match reply.get().await.map_err(err)? {
            Some(ExportEvent::Call(export)) => Ok(Some(export)),
            Some(ExportEvent::Drop(handle)) => panic!("the trace drops {handle}"),
            None => Ok(None),
        }
    })
}

/// Calls `export`, the `n`th, and checks its result.
fn call<'a>(
    a: &'a Accessor<Host<Replaying>>,
    funcs: &Funcs,
    n: usize,
    export: Export,
) -> Boxed<'a, (usize, u32)> {
    let func = funcs[&export.method];
    Box::pin(async move {
        let x = export.args[0].parse()?;
        let (r,) = func.call_concurrent(a, (x,)).await?;
        if export.expected_ret != Some(r.to_string()) {
            return Err(err(Error(format!(
                "{} returned {r}, but the trace has {:?}",
                export.method, export.expected_ret
            ))));
        }
        a.with(|mut s| s.data_mut().rt.export_ret(&export.task))
            .map_err(err)?;
        Ok((n, r))
    })
}

/// The exports proxy's loop: takes the next export as soon as the runtime gives it, and runs the
/// calls concurrently. Returns their results, in the order of the calls.
async fn drive(a: &Accessor<Host<Replaying>>, funcs: &Funcs) -> Result<Vec<u32>> {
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
    link: impl Fn(&mut Linker<Host<Replaying>>) -> Result<()>,
    trace: &[Line],
) -> Result<Vec<u32>> {
    let (mut store, linker, component) =
        store(wat, link, |sites| replay_runtime(sites, trace.to_vec()))?;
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

/// The events of `task`'s lines: the guest's in it, and the host's `ExportRet` of it.
fn of(lines: &[Line], task: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|l| l.thread() == Some(task) || l.host_object() == Some(task))
        .map(|l| serde_json::to_string(&l.event).unwrap())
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
            r##"{"Ret":{"subtask":"#subtask-1","ret":"10","time":null}}"##,
            // Pending: a poll gets nothing, and a stackful wait gets it.
            r##"{"Call":{"subtask":"#subtask-2","method":"get","args":["101"]}}"##,
            r#"{"WaitableSetPoll":null}"#,
            r##"{"WaitableSetWait":{"source":"#subtask-2","event":{"Subtask":{"ret":"1010","time":null}}}}"##,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"1020","time":null}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-3"),
        [
            r#"{"Export":{"method":"tick","args":["7"]}}"#,
            r#"{"CallbackCode":"Yield"}"#,
            // The callback, with no event.
            r#"{"Callback":null}"#,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"8","time":null}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-4"),
        [
            r#"{"Export":{"method":"fetch","args":["5"]}}"#,
            r##"{"Call":{"subtask":"#subtask-5","method":"get","args":["105"]}}"##,
            r#"{"CallbackCode":"Wait"}"#,
            // The callback, with the subtask's return.
            r##"{"Callback":{"source":"#subtask-5","event":{"Subtask":{"ret":"1050","time":null}}}}"##,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"1050","time":null}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-5"),
        [
            r#"{"Export":{"method":"block","args":["3"]}}"#,
            // A synchronous call: the result at the call site, after the caller blocked.
            r##"{"Call":{"subtask":"#subtask-6","method":"get","args":["103"]}}"##,
            r##"{"Ret":{"subtask":"#subtask-6","ret":"1030","time":null}}"##,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"1030","time":null}}"#,
        ]
    );
    // Results are in the trace where the guest got them: the task-2 turn ran while task-1 waited,
    // and task-5's call blocked while the others ran.
    let at = |text| position(&lines, text);
    assert!(
        at(r##"{"side":{"Guest":"#task-2"},"WaitableSetPoll":null}"##)
            < at(
                r##"{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"#subtask-2","event":{"Subtask":{"ret":"1010","time":null}}}}"##
            )
    );
    assert!(
        at(r##"{"side":{"Guest":"#task-4"},"CallbackCode":"Wait"}"##)
            < at(
                r##"{"side":{"Guest":"#task-5"},"Ret":{"subtask":"#subtask-6","ret":"1030","time":null}}"##
            )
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
        // The runtime gives the trace's arguments, and the proxy checks the guest's.
        e.contains(r#"get(101), but the trace has get(["102"])"#),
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
        // The runtime gives the trace's result, and the proxy checks the guest's.
        e.contains(r#"run returned 1021, but the trace has Some("1020")"#),
        "{e}"
    );
    Ok(())
}

#[test]
fn a_replay_runs_to_the_end_of_the_trace() -> Result<()> {
    let mut trace = tampered(|t| t.replace("\"tick\"", "\"tock\""))?;
    trace.retain(|l| !matches!(&l.event, Event::Export(e) if e.method == "tock"));
    trace.retain(|l| l.thread() != Some("#task-2") && l.host_object() != Some("#task-2"));
    // The run ends where the trace does: a tick the trace lacks is never called.
    assert_eq!(replay(OVERLAP, replay_get, &trace)?, [1020, 1030]);
    // A trace with a line the run never reaches fails.
    let mut longer = trace.clone();
    longer.push(Line::guest("#task-1", Event::ThreadYield));
    let e = replay_error(&longer);
    assert!(
        e.contains(
            r##"the run ended before the trace's {"side":{"Guest":"#task-1"},"ThreadYield":null}"##
        ),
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
        r##"{"side":{"Guest":"#task-1"},"Export":{"method":"run","args":["41"]}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-1","method":null,"args":[]}}
{"side":{"Guest":"#task-2"},"CallbackCode":"Yield"}
{"side":{"Guest":"#task-2"},"Callback":null}
{"side":{"Guest":"#task-2"},"CallbackCode":"Exit"}
{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"#subtask-1","event":{"Subtask":{"ret":null,"time":null}}}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"42","time":null}}
"##
    );
    assert_eq!(replay(CALL, |_| Ok(()), &lines)?, results);
    Ok(())
}

/// The runtime on its own, with the exports proxy's and the forwarding code's calls made by hand.
mod runtime {
    use super::*;

    // The canonical ABI's codes the hooks see.
    const EXIT: u64 = 0;
    const EVENT_SUBTASK: u32 = 1;
    const STARTED: u32 = 1;
    const RETURNED: u32 = 2;

    fn site(op: &str, functions: &[&str]) -> Site {
        Site {
            op: Op::of(op),
            instance: 0,
            functions: functions.iter().map(|f| f.to_string()).collect(),
        }
    }

    const LIFT: u32 = 0;
    const LOWER: u32 = 1;
    const WAIT_SITE: u32 = 2;

    /// An export `run` that calls `get`, and waits.
    fn recorder() -> Runtime<LocalGamma, Recording> {
        record_runtime(vec![
            site("lift", &["run"]),
            site("lower", &["get"]),
            site("waitable-set.wait", &[]),
        ])
    }

    fn started(handle: u32) -> u64 {
        (STARTED | handle << 4) as u64
    }

    fn json(lines: Vec<Line>) -> Vec<String> {
        lines.iter().map(trace::json).collect()
    }

    /// A stream or future event names the guest's end by its handle, with the count copied and
    /// how the copy ended; a future's carries no count.
    #[test]
    fn stream_and_future_events_name_the_guest_s_handle() {
        let mut r = record_runtime(vec![
            site("lift", &["run"]),
            site("waitable-set.wait", &[]),
            site("waitable-set.poll", &[]),
        ]);
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(0, 1, 0, 0, 0).unwrap();
        r.before(1, 1, 9, 0, 0).unwrap();
        // A read of 3 items on the guest's handle 2 completed.
        r.event(1, 1, 9, 2, (2, 3 << 4)).unwrap();
        r.before(1, 1, 9, 0, 0).unwrap();
        // The writer dropped its end after 1 more item.
        r.event(1, 1, 9, 2, (2, 1 << 4 | 1)).unwrap();
        // A poll finds a future's read complete: its `Ready` alone.
        r.event(2, 1, 9, 4, (5, 0)).unwrap();
        assert_eq!(
            json(take_lines(&mut r))[1..],
            [
                r##"{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"@0:2","event":{"StreamRead":{"count":3,"result":"Completed"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"@0:2","event":{"StreamRead":{"count":1,"result":"Dropped"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"WaitableSetPoll":{"source":"@0:5","event":{"FutureRead":"Completed"}}}"##,
            ]
        );
    }

    #[test]
    fn results_are_delivered_in_the_order_the_guest_observes_them() {
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        let a = r.call("get".into(), vec!["1".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        let b = r.call("get".into(), vec!["2".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(4)).unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        // The host answers b first, but the guest gets a first.
        r.ret(&b, Some("20".into()), None).unwrap();
        r.ret(&a, Some("10".into()), None).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
            .unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (4, RETURNED))
            .unwrap();
        r.after(LIFT, 1, 0, 0, 0, EXIT).unwrap();
        r.export_ret(&task, None, None).unwrap();
        assert_eq!(
            json(take_lines(&mut r))[3..],
            [
                r##"{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"#subtask-1","event":{"Subtask":{"ret":"10","time":null}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"WaitableSetWait":{"source":"#subtask-2","event":{"Subtask":{"ret":"20","time":null}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}"##,
                r##"{"side":{"Host":"#task-1"},"ExportRet":{"ret":null,"time":null}}"##,
            ]
        );
        // Everything is closed, and the handles and the thread are free.
        assert_eq!(r.ctx().0.bindings().count(), 0);
    }

    #[test]
    fn a_handle_is_reused_after_its_subtask_is_delivered() {
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        for (i, value) in ["10", "20"].into_iter().enumerate() {
            let sub = r.call("get".into(), vec![]).unwrap();
            r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
            r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
            r.ret(&sub, Some(value.into()), None).unwrap();
            r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
                .unwrap();
            let delivered = take_lines(&mut r).pop().unwrap();
            let source = format!("#subtask-{}", i + 1);
            assert_eq!(
                delivered.event,
                Event::WaitableSetWait(Ready {
                    source,
                    event: WaitableEvent::Subtask(Returned {
                        ret: Some(value.into()),
                        time: None,
                    }),
                })
            );
        }
    }

    #[test]
    fn an_entry_is_of_the_export_the_proxy_called() {
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "tick".into(), vec![]).unwrap();
        let err = r.before(LIFT, 1, 0, 0, 0).unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"the guest entered ["run"], but the proxy called tick"#
        );
    }

    #[test]
    fn a_started_call_is_one_the_proxy_saw() {
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        let err = r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap_err();
        assert_eq!(
            err.to_string(),
            r#"the guest called ["get"], which no proxy saw"#
        );
    }

    #[test]
    fn a_delivery_needs_the_host_s_result() {
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.call("get".into(), vec![]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        let err = r
            .event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "#subtask-1 was delivered before the host gave its result"
        );
    }

    #[test]
    fn the_proxy_names_only_its_own_export_calls() {
        let mut r = recorder();
        let err = r.export("task-1", "run".into(), vec![]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "the proxy called run in #task-1, which it did not open"
        );
        let task = r.open_export().unwrap();
        let err = r.export_ret(&task, None, None).unwrap_err();
        assert_eq!(
            err.to_string(),
            "#task-1 returned to the proxy, but it is no export call"
        );
        r.export(&task, "run".into(), vec![]).unwrap();
        assert!(r.export(&task, "run".into(), vec![]).is_err());
        r.export_ret(&task, None, None).unwrap();
        assert!(r.export_ret(&task, None, None).is_err());
    }
}
