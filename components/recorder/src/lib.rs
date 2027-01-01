// Regular builds use stock wasi-libc malloc. With 1-byte pages, libc_alloc makes it work;
// either way, don't add a #[global_allocator] (see crates/libc-alloc).
#[cfg(feature = "one-byte-page")]
extern crate libc_alloc;

mod bindings {
    wit_bindgen::generate!({
        path: ["../../assets/util.wit", "../../assets/recorder.wit"],
        world: "proxy:recorder/guest",
        // The trace's lines and Γ's types are the crates'.
        with: {
            "proxy:recorder/types@0.1.0": trace::types,
            "proxy:util/gamma-types": gamma::types,
        },
    });
}

use std::cell::RefCell;
use trace::Cursor;
struct Component;
thread_local! {
    /// A replay's trace: the lines no run has reached yet, once loaded.
    static CURSOR: RefCell<Option<Cursor>> = const { RefCell::new(None) };
}

use bindings::exports::proxy::recorder::{record as wr, replay as wp};
use trace::{Line, Side};

/// Runs `f` on the replay's cursor.
fn cursor<R>(f: impl FnOnce(&mut Cursor) -> R) -> R {
    CURSOR.with_borrow_mut(|cursor| f(cursor.as_mut().expect("the replay has not loaded")))
}

/// A record's trace, from the runtime in the imports proxy (crates/abi-proxy).
impl wr::Guest for Component {
    fn take_effects() -> Vec<trace::Effect> {
        gamma::with(gamma::Gamma::take_effects)
    }

    fn write(line: Line) {
        emit(&line);
    }
}

/// A replay's trace and its cursor, for the runtime in the imports proxy.
impl wp::Guest for Component {
    fn load() {
        let text = std::io::read_to_string(std::io::stdin()).expect("the trace on stdin");
        CURSOR.set(Some(Cursor::new(trace::parse(&text))));
    }
    /// Prints each line the run reaches, pretty, in the order it reaches them.
    fn check(line: Line) -> Result<(), String> {
        cursor(|c| c.push(&line))?;
        println!("{line}");
        Ok(())
    }
    fn next() -> Option<Line> {
        cursor(|c| c.next().cloned())
    }
    fn next_of(side: Side) -> Option<Line> {
        cursor(|c| c.next_of(&side).cloned())
    }
    fn pending() -> Option<Line> {
        cursor(|c| c.pending().cloned())
    }
    fn finish() -> Result<(), String> {
        cursor(|c| c.finish())
    }
}

// Γ, the one of the composition: the runtime's tasks and subtasks, and the resources of both
// proxies. No recorder function applies its rules: the runtime and the generated components do
// (see docs/replay-labels.md).
gamma::export_gamma!(Component, bindings::exports::proxy::util::gamma);

/// Writes `line` and its newline to stdout in one write. Instances that share a stdout, as under
/// `wasmtime serve`, may write between two writes, and `println!` makes two of a line longer than
/// its buffer of 1 KiB.
fn write_line(mut line: String) {
    use std::io::Write;
    line.push('\n');
    std::io::stdout()
        .write_all(line.as_bytes())
        .expect("the trace on stdout");
}

#[cfg(not(feature = "fastly"))]
fn emit(line: &Line) {
    write_line(trace::json(line));
}

/// Writes each event to the service's `proxy-trace` log endpoint (any provider), as
/// `{"id":<sandbox id>,"seq":<n>,"event":<event>}`. Each event is written as it happens, so a
/// request that crashes keeps its trace up to the crash. Unlike `fastly log-tail`, log endpoints
/// don't tag lines with the sandbox, and mix many requests' lines in batches, possibly out of
/// order: `id` (`FASTLY_TRACE_ID`) and `seq` put each request's trace back together. Falls back
/// to stdout if the endpoint can't be opened.
#[cfg(feature = "fastly")]
fn emit(line: &Line) {
    emit_event(serde_json::to_value(line).unwrap());
}

#[cfg(feature = "fastly")]
fn emit_event(line: serde_json::Value) {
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
        let line = serde_json::json!({ "id": sink.id, "seq": sink.seq, "event": line }).to_string();
        sink.seq += 1;
        match &sink.endpoint {
            Some(endpoint) => endpoint.write(line.as_bytes()),
            None => write_line(line),
        }
    });
}

bindings::export!(Component with_types_in bindings);
