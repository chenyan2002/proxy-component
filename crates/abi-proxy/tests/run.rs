//! Record and replay rewritten guests under Wasmtime. The test host plays both WIT proxies: it
//! reports the export calls it makes and the import calls it answers, and passes the hooks on,
//! all to one [`Runtime`]. In a replay it calls the exports the trace has, and its imports
//! answer from the trace.
use abi_instrument::{INTERFACE, instrument};
use abi_proxy::{
    Error, Export, ExportEvent, LocalGamma, Mode, Op, Reader, Record, Replay, Runtime, Site, Times,
    Writer,
};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use gamma::Gamma;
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

/// A record's trace in-process: the lines written so far.
struct Lines(Vec<Line>);

/// A replay's trace in-process.
struct Trace(Cursor);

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

type TestSetup<M> = (Store<Host<M>>, Linker<Host<M>>, Component);

fn store<M: HostMode>(
    wat: &str,
    link: impl Fn(&mut Linker<Host<M>>) -> Result<()>,
    rt: impl FnOnce(Vec<Site>) -> Runtime<LocalGamma, M>,
) -> Result<TestSetup<M>> {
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
                    a.with(|mut s| s.data_mut().rt.export_ret(&task, Some(r.to_string())))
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
            r##"{"Ret":{"subtask":"#subtask-1","ret":"10"}}"##,
            // Pending: a poll gets nothing, and a stackful wait gets it.
            r##"{"Call":{"subtask":"#subtask-2","method":"get","args":["101"]}}"##,
            r#""WaitableSetNew""#,
            r##"{"WaitableJoin":"#subtask-2"}"##,
            r#"{"WaitableSetPoll":null}"#,
            r#""WaitableSetWaitStart""#,
            r##"{"WaitableSetWaitRet":{"source":"#subtask-2","event":{"Subtask":{"ret":"1010"}}}}"##,
            r##"{"WaitableJoin":"#subtask-2"}"##,
            r#""WaitableSetDrop""#,
            r#""TaskReturn""#,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"1020"}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-3"),
        [
            r#"{"Export":{"method":"tick","args":["7"]}}"#,
            r#"{"CallbackCode":"Yield"}"#,
            // The callback, with no event.
            r#"{"Callback":null}"#,
            r#""TaskReturn""#,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"8"}}"#,
        ]
    );
    assert_eq!(
        of(&lines, "#task-4"),
        [
            r#"{"Export":{"method":"fetch","args":["5"]}}"#,
            r##"{"Call":{"subtask":"#subtask-5","method":"get","args":["105"]}}"##,
            r#""WaitableSetNew""#,
            r##"{"WaitableJoin":"#subtask-5"}"##,
            r#"{"CallbackCode":"Wait"}"#,
            // The callback, with the subtask's return.
            r##"{"Callback":{"source":"#subtask-5","event":{"Subtask":{"ret":"1050"}}}}"##,
            r##"{"WaitableJoin":"#subtask-5"}"##,
            r#""WaitableSetDrop""#,
            r#""TaskReturn""#,
            r#"{"CallbackCode":"Exit"}"#,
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
            r#""TaskReturn""#,
            r#"{"CallbackCode":"Exit"}"#,
            r#"{"ExportRet":{"ret":"1030"}}"#,
        ]
    );
    // Results are in the trace where the guest got them: the task-2 turn ran while task-1 waited,
    // and task-5's call blocked while the others ran.
    let at = |text| position(&lines, text);
    assert!(
        at(r##"{"side":{"Guest":"#task-2"},"set":"#set-2","WaitableSetPoll":null}"##)
            < at(
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"#subtask-2","event":{"Subtask":{"ret":"1010"}}}}"##
            )
    );
    assert!(
        at(r##"{"side":{"Guest":"#task-4"},"set":"#set-3","CallbackCode":"Wait"}"##)
            < at(r##"{"side":{"Guest":"#task-5"},"Ret":{"subtask":"#subtask-6","ret":"1030"}}"##)
    );
    // The trace reads back as written.
    assert_eq!(trace::parse(&trace::print(&lines)), lines);
    // And replays, with no host: the trace answers every call, each in its turn.
    assert_eq!(replay(OVERLAP, replay_get, &lines)?, results);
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
{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetNew":null}
{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableJoin":"#subtask-1"}
{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitStart":null}
{"side":{"Guest":"#task-2"},"Callback":null}
{"side":{"Guest":"#task-2"},"TaskReturn":null}
{"side":{"Guest":"#task-2"},"CallbackCode":"Exit"}
{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"#subtask-1","event":{"Subtask":{"ret":null}}}}
{"side":{"Guest":"#task-1"},"WaitableJoin":"#subtask-1"}
{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetDrop":null}
{"side":{"Guest":"#task-1"},"TaskReturn":null}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"42"}}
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
    const NEW_SET: u32 = 3;

    /// An export `run` that calls `get`, and waits.
    fn recorder() -> Runtime<LocalGamma, Recording> {
        record_runtime(vec![
            site("lift", &["run"]),
            site("lower", &["get"]),
            site("waitable-set.wait", &[]),
            site("waitable-set.new", &[]),
        ])
    }

    fn started(handle: u32) -> u64 {
        (STARTED | handle << 4) as u64
    }

    fn json(lines: Vec<Line>) -> Vec<String> {
        lines.iter().map(trace::json).collect()
    }

    #[test]
    fn only_the_first_publication_at_copy_entry_can_defer_completion() {
        struct PendingWriter;
        impl abi_proxy::MockEnd for PendingWriter {
            fn readable(&self) -> bool {
                false
            }
            fn write(&mut self, items: &str) {
                assert_eq!(items, "[1]");
            }
            fn read(&mut self, _: u32) {
                unreachable!()
            }
            fn done(&mut self, cancel: bool) -> Option<(u32, Option<String>, u32)> {
                assert!(!cancel);
                None
            }
            fn drop_end(self: Box<Self>) {
                unreachable!()
            }
        }

        let lines = trace::parse(
            r##"{"side":{"Guest":"#task-1"},"effects":[{"Writable":"#s"}],"Export":{"method":"run","args":["#s"]}}
{"side":{"Guest":"#task-1"},"effects":[{"Writable":"#s"}],"ReadStart":{"end":"@0:1","len":1}}
{"side":{"Host":"#s"},"HostWrite":{"items":"[1]"}}
{"side":{"Host":"#s"},"HostDone":{"count":1,"items":null,"result":"Completed"}}
{"side":{"Guest":"#task-1"},"effects":[{"Writable":"#s"}],"Read":{"end":"@0:1","len":1,"result":{"Copied":{"count":1,"result":"Completed"}}}}"##,
        );
        let mut r = replay_runtime(
            vec![site("lift", &["run"]), site("stream.read-sync", &[])],
            lines,
        );
        r.next_export().unwrap();
        r.mock("#s".into(), Box::new(PendingWriter)).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.before(1, 1, 1, 0, 1).unwrap();
        // Publish again before the read returns, with no intervening guest line.
        let err = Replaying::publish_due(&mut r).unwrap_err();
        assert!(err.to_string().contains("the guest hasn't done its part"));
    }

    #[test]
    fn only_synchronous_copies_record_entry() {
        let mut r = record_runtime(vec![
            site("lift", &["run"]),
            site("stream.read-sync", &[]),
            site("future.write-sync", &[]),
            site("future.read", &[]),
            site("stream.write", &[]),
        ]);
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(0, 1, 0, 0, 0).unwrap();
        for (site, result) in [(1, 3 << 4), (2, 0), (3, 0), (4, 0xffff_ffff)] {
            r.before(site, 1, site, 100, 5).unwrap();
            r.after(site, 1, site, 100, 5, result).unwrap();
        }
        assert_eq!(
            json(take_lines(&mut r))[1..],
            [
                r##"{"side":{"Guest":"#task-1"},"ReadStart":{"end":"@0:1","len":5}}"##,
                r##"{"side":{"Guest":"#task-1"},"Read":{"end":"@0:1","len":5,"result":{"Copied":{"count":3,"result":"Completed"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"WriteStart":{"end":"@0:2","len":null}}"##,
                r##"{"side":{"Guest":"#task-1"},"Write":{"end":"@0:2","len":null,"result":{"Copied":{"count":0,"result":"Completed"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"Read":{"end":"@0:3","len":null,"result":{"Copied":{"count":0,"result":"Completed"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"Write":{"end":"@0:4","len":5,"result":"Blocked"}}"##,
            ]
        );
    }

    /// A stream or future event names the guest's end by its handle, with the count copied and
    /// how the copy ended; a future's carries no count.
    #[test]
    fn stream_and_future_events_name_the_guest_s_handle() {
        let mut r = record_runtime(vec![
            site("lift", &["run"]),
            site("waitable-set.wait", &[]),
            site("waitable-set.poll", &[]),
            site("waitable-set.new", &[]),
        ]);
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(0, 1, 0, 0, 0).unwrap();
        r.after(NEW_SET, 1, 0, 0, 0, 9).unwrap();
        r.before(1, 1, 9, 0, 0).unwrap();
        // A read of 3 items on the guest's handle 2 completed.
        r.event(1, 1, 9, 2, (2, 3 << 4)).unwrap();
        r.before(1, 1, 9, 0, 0).unwrap();
        // The writer dropped its end after 1 more item.
        r.event(1, 1, 9, 2, (2, 1 << 4 | 1)).unwrap();
        // A poll finds a future's read complete: its `Ready` alone.
        r.event(2, 1, 9, 4, (5, 0)).unwrap();
        assert_eq!(
            json(take_lines(&mut r))[2..],
            [
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitStart":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"@0:2","event":{"StreamRead":{"count":3,"result":"Completed"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitStart":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"@0:2","event":{"StreamRead":{"count":1,"result":"Dropped"}}}}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetPoll":{"source":"@0:5","event":{"FutureRead":"Completed"}}}"##,
            ]
        );
    }

    #[test]
    fn gamma_records_pairs_and_resources_in_conversion_order() {
        use gamma::{EndKind, Kind, Owner, ResourceType, Sender};
        use trace::{CopyResult, Effect::*, End, HostDone};
        let mut r = recorder();
        let task = r.open_export().unwrap();
        let counter = ResourceType::new(Owner::Host, "counter");
        let g = &mut r.ctx_mut().0;
        g.open(Kind::Stream, Some("in"), None).unwrap();
        g.attach_end("in", &Kind::Stream, EndKind::Readable)
            .unwrap();
        let lent = g
            .relate(&counter, 1, true, Sender::Host, None, Some(&task))
            .unwrap();
        r.export(&task, "run".into(), vec!["#in".into(), format!("#{lent}")])
            .unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();

        let g = &mut r.ctx_mut().0;
        g.open(Kind::Stream, Some("out"), None).unwrap();
        g.attach_end("out", &Kind::Stream, EndKind::Writable)
            .unwrap();
        let borrowed = g
            .relate(&counter, 1, true, Sender::Guest, None, None)
            .unwrap();
        let call = r
            .call("get".into(), vec!["#out".into(), format!("#{borrowed}")])
            .unwrap();
        r.ret(&call, None, None).unwrap();
        let g = &mut r.ctx_mut().0;
        let guest = ResourceType::new(Owner::Guest, "session");
        let session = g
            .relate(&guest, 2, false, Sender::Guest, None, None)
            .unwrap();
        g.open(Kind::Future, Some("f"), None).unwrap();
        g.attach_end("f", &Kind::Future, EndKind::Writable).unwrap();
        r.host_copy(
            "#out".into(),
            Event::HostDone(HostDone {
                count: 1,
                items: Some(format!("[(#{session}, #f)]")),
                result: CopyResult::Dropped,
            }),
        );
        r.export_ret(&task, None).unwrap();
        let lines = take_lines(&mut r);
        assert_eq!(
            lines[0].effects,
            [Writable("#in".into()), Lend("#counter-1".into())]
        );
        assert_eq!(
            lines[1].effects,
            [Readable("#out".into()), Borrow("#counter-1".into())]
        );
        assert!(lines[2].effects.is_empty());
        assert_eq!(lines[3].pair_end(), Some(("#out", End::Readable)));
        assert_eq!(
            lines[3].effects,
            [Bind("#session-1".into()), Readable("#f".into())]
        );
        assert!(lines[4].effects.is_empty());
        assert!(r.ctx().0.binding("counter-1").is_none());
        assert_eq!(trace::parse(&trace::print(&lines)), lines);
    }

    #[test]
    fn deferred_results_keep_their_own_effects() {
        use gamma::{Owner, ResourceType, Sender};
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.after(NEW_SET, 1, 0, 0, 0, 9).unwrap();
        let a = r.call("get".into(), vec![]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        let b = r.call("get".into(), vec![]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(4)).unwrap();
        let ty = ResourceType::new(Owner::Host, "counter");
        for (id, call) in [(2, b), (1, a)] {
            let handle = r
                .ctx_mut()
                .0
                .relate(&ty, id, false, Sender::Host, None, None)
                .unwrap();
            r.ret(&call, Some(format!("#{handle}")), None).unwrap();
        }
        for handle in [3, 4] {
            r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
            r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (handle, RETURNED))
                .unwrap();
        }
        let lines = take_lines(&mut r);
        assert!(
            lines
                .iter()
                .all(|l| l.event.subtask_result().is_some() || l.effects.is_empty())
        );
        assert_eq!(lines[5].effects, [trace::Effect::Bind("#counter-2".into())]);
        assert_eq!(lines[7].effects, [trace::Effect::Bind("#counter-1".into())]);
    }

    #[test]
    fn private_pair_movement_and_wit_transfers_are_independent() {
        use gamma::{EndKind, Kind, Place, Sender};
        use trace::{CopyResult, Effect, HostDone, HostWrite};
        let mut r = recorder();
        let g = &mut r.ctx_mut().0;
        g.open(Kind::Stream, Some("p"), None).unwrap();
        for end in [EndKind::Readable, EndKind::Writable] {
            g.move_end("p", &Kind::Stream, end, Place::Guest).unwrap();
        }
        g.move_end("p", &Kind::Stream, EndKind::Readable, Place::Out)
            .unwrap();
        assert!(g.take_effects().is_empty());
        g.relate_reader("p", Sender::Guest);
        assert_eq!(g.take_effects(), [Effect::Readable("#p".into())]);

        r.host_copy(
            "#s".into(),
            Event::HostWrite(HostWrite {
                items: "[#p]".into(),
            }),
        );
        r.ctx_mut().0.relate_reader("p", Sender::Host);
        r.host_copy(
            "#s".into(),
            Event::HostDone(HostDone {
                count: 1,
                items: None,
                result: CopyResult::Completed,
            }),
        );
        let lines = take_lines(&mut r);
        assert!(lines[0].effects.is_empty());
        assert_eq!(lines[1].effects, [Effect::Writable("#p".into())]);
        let g = &mut r.ctx_mut().0;
        g.move_end("p", &Kind::Stream, EndKind::Readable, Place::Guest)
            .unwrap();
        assert!(g.take_effects().is_empty());
    }

    #[test]
    fn a_write_delivers_only_the_accepted_prefix() {
        use gamma::{Owner, ResourceType, Sender};
        use trace::{CopyResult, Effect, HostDone, HostWrite};
        let mut r = recorder();
        let ty = ResourceType::new(Owner::Host, "counter");
        for id in 1..=3 {
            r.ctx_mut()
                .0
                .relate(&ty, id, false, Sender::Host, None, None)
                .unwrap();
            r.offer_item("#s");
        }
        for (items, result) in [
            (
                "[#counter-1, #counter-2, #counter-3]",
                CopyResult::Completed,
            ),
            ("[#counter-2, #counter-3]", CopyResult::Dropped),
        ] {
            r.host_copy(
                "#s".into(),
                Event::HostWrite(HostWrite {
                    items: items.into(),
                }),
            );
            r.host_copy(
                "#s".into(),
                Event::HostDone(HostDone {
                    count: 1,
                    items: None,
                    result,
                }),
            );
        }
        let lines = take_lines(&mut r);
        assert!(lines[0].effects.is_empty() && lines[2].effects.is_empty());
        assert_eq!(lines[1].effects, [Effect::Bind("#counter-1".into())]);
        assert_eq!(lines[3].effects, [Effect::Bind("#counter-2".into())]);
    }

    #[test]
    fn blocked_cancel_keeps_the_subtask_until_delivery() {
        let mut r = record_runtime(vec![
            site("lift", &["run"]),
            site("lower", &["get"]),
            site("subtask.cancel", &[]),
            site("thread.yield", &[]),
            site("waitable-set.poll", &[]),
            site("waitable-set.new", &[]),
            site("waitable.join", &[]),
        ]);
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.call("get".into(), vec![]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(7)).unwrap();
        r.before(2, 1, 7, 0, 0).unwrap();
        r.after(2, 1, 7, 0, 0, 0xffff_ffff).unwrap();
        r.after(5, 1, 0, 0, 0, 9).unwrap();
        r.after(6, 1, 7, 9, 0, 0).unwrap();
        r.before(3, 1, 0, 0, 0).unwrap();
        r.after(3, 1, 0, 0, 0, 0).unwrap();
        r.before(4, 1, 9, 0, 0).unwrap();
        r.event(4, 1, 9, EVENT_SUBTASK, (7, 4)).unwrap();
        assert_eq!(
            json(take_lines(&mut r))[2..],
            [
                r##"{"side":{"Guest":"#task-1"},"SubtaskCancelStart":"#subtask-1"}"##,
                r##"{"side":{"Guest":"#task-1"},"SubtaskCancel":{"subtask":"#subtask-1","result":"Blocked"}}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetNew":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableJoin":"#subtask-1"}"##,
                r##"{"side":{"Guest":"#task-1"},"ThreadYieldStart":null}"##,
                r##"{"side":{"Guest":"#task-1"},"ThreadYield":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetPoll":{"source":"#subtask-1","event":"SubtaskCancelled"}}"##,
            ]
        );
    }

    #[test]
    fn results_are_delivered_in_the_order_the_guest_observes_them() {
        let times = |called_at, returned_at| {
            Some(Times {
                called_at,
                returned_at,
            })
        };
        let mut r = recorder();
        let task = r.open_export().unwrap();
        r.export(&task, "run".into(), vec![]).unwrap();
        r.before(LIFT, 1, 0, 0, 0).unwrap();
        r.after(NEW_SET, 1, 0, 0, 0, 9).unwrap();
        let a = r.call("get".into(), vec!["1".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(3)).unwrap();
        let b = r.call("get".into(), vec!["2".into()]).unwrap();
        r.after(LOWER, 1, 0, 0, 0, started(4)).unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        // The host answers b first, but the guest gets a first.
        r.ret(&b, Some("20".into()), times(2, 5)).unwrap();
        r.ret(&a, Some("10".into()), times(1, 6)).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (3, RETURNED))
            .unwrap();
        r.before(WAIT_SITE, 1, 9, 0, 0).unwrap();
        r.event(WAIT_SITE, 1, 9, EVENT_SUBTASK, (4, RETURNED))
            .unwrap();
        // This one the guest gets in the call, so the lines around it have its times.
        let c = r.call("get".into(), vec!["3".into()]).unwrap();
        r.ret(&c, Some("30".into()), times(8, 9)).unwrap();
        r.after(LOWER, 1, 0, 0, 0, RETURNED as u64).unwrap();
        r.after(LIFT, 1, 0, 0, 0, EXIT).unwrap();
        r.export_ret(&task, None).unwrap();
        assert_eq!(
            json(take_lines(&mut r))[4..],
            [
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitStart":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"#subtask-1","event":{"Subtask":{"ret":"10"}}},"called_at":1,"returned_at":6}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitStart":null}"##,
                r##"{"side":{"Guest":"#task-1"},"set":"#set-1","WaitableSetWaitRet":{"source":"#subtask-2","event":{"Subtask":{"ret":"20"}}},"called_at":2,"returned_at":5}"##,
                r##"{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-3","method":"get","args":["3"]}}"##,
                r##"{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-3","ret":"30"}}"##,
                r##"{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}"##,
                r##"{"side":{"Host":"#task-1"},"ExportRet":{"ret":null}}"##,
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
        r.after(NEW_SET, 1, 0, 0, 0, 9).unwrap();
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
                Event::WaitableSetWaitRet(Ready {
                    source,
                    event: WaitableEvent::Subtask(Returned {
                        ret: Some(value.into()),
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
        r.after(NEW_SET, 1, 0, 0, 0, 9).unwrap();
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
        let err = r.export_ret(&task, None).unwrap_err();
        assert_eq!(
            err.to_string(),
            "#task-1 returned to the proxy, but it is no export call"
        );
        r.export(&task, "run".into(), vec![]).unwrap();
        assert!(r.export(&task, "run".into(), vec![]).is_err());
        r.export_ret(&task, None).unwrap();
        assert!(r.export_ret(&task, None).is_err());
    }
}
