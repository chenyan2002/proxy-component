// Regular builds use stock wasi-libc malloc. With 1-byte pages, libc_alloc makes it work;
// either way, don't add a #[global_allocator] (see crates/libc-alloc).
#[cfg(feature = "one-byte-page")]
extern crate libc_alloc;

mod bindings {
    wit_bindgen::generate!({
        path: ["../../assets/util.wit", "../../assets/recorder.wit"],
        world: "proxy:recorder/guest",
    });
}

use trace::Logger;
struct Component;
impl bindings::exports::proxy::recorder::record::Guest for Component {
    fn record_args(method: Option<String>, args: Vec<String>, is_export: bool) {
        let mut logger = Logger::new();
        let call = logger.record_args(method, args, is_export);
        emit(&call);
    }
    fn record_ret(method: Option<String>, ret: Option<String>, is_export: bool, time: Option<u64>) {
        let mut logger = Logger::new();
        let call = logger.record_ret(method, ret, is_export, time);
        emit(&call);
    }
    fn record_drop(handle: String, is_export: bool) {
        let mut logger = Logger::new();
        let call = logger.record_drop(handle, is_export);
        emit(&call);
    }
    fn now() -> u64 {
        now_ns()
    }
}

/// Nanoseconds since the first call.
fn now_ns() -> u64 {
    thread_local! {
        static START: std::time::Instant = std::time::Instant::now();
    }
    START.with(|start| start.elapsed().as_nanos() as u64)
}

// Γ, for both record and replay. No recorder function applies its rules: the generated
// components do (see docs/replay-labels.md).
gamma::export_gamma!(Component, bindings::exports::proxy::util::gamma);

#[cfg(not(feature = "fastly"))]
fn emit(call: &trace::FuncCall) {
    println!("{}", serde_json::to_string(call).unwrap());
}

/// Writes each event to the service's `proxy-trace` log endpoint (any provider), as
/// `{"id":<sandbox id>,"seq":<n>,"event":<event>}`. Each event is written as it happens, so a
/// request that crashes keeps its trace up to the crash. Unlike `fastly log-tail`, log endpoints
/// don't tag lines with the sandbox, and mix many requests' lines in batches, possibly out of
/// order: `id` (`FASTLY_TRACE_ID`) and `seq` put each request's trace back together. Falls back
/// to stdout if the endpoint can't be opened.
#[cfg(feature = "fastly")]
fn emit(call: &trace::FuncCall) {
    use fastly_sys::service_0_1::fastly::compute::log::Endpoint;
    struct Sink {
        endpoint: Option<Endpoint>,
        id: String,
        seq: u64,
    }
    thread_local! {
        static SINK: RefCell<Sink> = RefCell::new(Sink {
            endpoint: Endpoint::open("proxy-trace").ok(),
            id: std::env::var("FASTLY_TRACE_ID").unwrap_or_default(),
            seq: 0,
        });
    }
    SINK.with_borrow_mut(|sink| {
        let line = serde_json::json!({ "id": sink.id, "seq": sink.seq, "event": call }).to_string();
        sink.seq += 1;
        match &sink.endpoint {
            Some(endpoint) => endpoint.write(line.as_bytes()),
            None => println!("{line}"),
        }
    });
}

use std::cell::RefCell;
thread_local! {
    static TRACE: RefCell<Option<Logger>> = RefCell::new(None);
}

fn load_trace() {
    let load = TRACE.with_borrow(|v| v.is_none());
    if load {
        TRACE.with_borrow_mut(|v| {
            use std::io::Read;
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input).unwrap();
            let mut logger = Logger::new();
            logger.load_trace(&input);
            *v = Some(logger);
        });
    }
}

use bindings::exports::proxy::recorder::replay::{ExportCall, ExportEvent};
fn with_trace<R>(f: impl FnOnce(&mut Logger) -> R) -> R {
    load_trace();
    TRACE.with_borrow_mut(|v| f(v.as_mut().unwrap()))
}
impl bindings::exports::proxy::recorder::replay::Guest for Component {
    fn replay_export() -> Option<ExportEvent> {
        with_trace(|t| t.replay_export()).map(|event| match event {
            trace::ExportEvent::Call { method, args } => {
                ExportEvent::Call(ExportCall { method, args })
            }
            trace::ExportEvent::Drop { handle } => ExportEvent::Drop(handle),
        })
    }
    fn export_ret(method: String) -> Option<String> {
        with_trace(|t| t.export_ret(&method))
    }
    fn import_args(method: String) -> Vec<String> {
        with_trace(|t| t.import_args(&method))
    }
    fn import_ret() -> Option<String> {
        match with_trace(|t| t.import_ret()) {
            trace::ImportRet::Ret(ret) => ret,
            // The guest called `wasi:cli/exit`, which doesn't return.
            trace::ImportRet::Exit(code) => std::process::exit(code),
        }
    }
    fn import_drop() -> String {
        with_trace(|t| t.import_drop())
    }
}
bindings::export!(Component with_types_in bindings);
