// Regular builds use stock wasi-libc malloc. With 1-byte pages, libc_alloc makes it work;
// either way, don't add a #[global_allocator] (see crates/libc-alloc).
#[cfg(feature = "one-byte-page")]
extern crate libc_alloc;

mod bindings {
    wit_bindgen::generate!({
        path: ["../../assets/util.wit", "../../assets/recorder.wit"],
        world: "proxy:recorder/guest",
        // The trace's types, which `crates/trace` generates from the same WIT.
        with: { "proxy:recorder/types@0.1.0": trace },
    });
}

use std::cell::RefCell;
use trace::{Line, LineKey, Replay, Trace};

#[cfg(not(feature = "fastly"))]
thread_local! {
    // Whether to print the lines as text, with `PROXY_TRACE=text`, e.g. to read a fuzz run,
    // rather than in their stored form, which replay reads.
    static AS_TEXT: bool = std::env::var("PROXY_TRACE").is_ok_and(|format| format == "text");
}

struct Component;
impl bindings::exports::proxy::recorder::record::Guest for Component {
    // Writes the line as it comes, so that the trace has it, also of a run that traps. Its
    // labels are Γ's, which no two live handles share, so it needs no renaming.
    fn record(line: Line) {
        emit(&line);
    }
    fn fail(message: String) {
        panic!("{message}");
    }
}

// Γ, for both record and replay. No recorder function applies its rules: the generated
// components do (see docs/replay-labels.md).
gamma::export_gamma!(Component, bindings::exports::proxy::util::gamma);

#[cfg(not(feature = "fastly"))]
fn emit(line: &Line) {
    if AS_TEXT.with(|as_text| *as_text) {
        println!("{line}");
    } else {
        println!("{}", line.to_json());
    }
}

/// Writes each line to the service's `proxy-trace` log endpoint (any provider), as
/// `{"id":<sandbox id>,"seq":<n>,"event":<line>}`. Each line is written as it happens, so a
/// request that crashes keeps its trace up to the crash. Unlike `fastly log-tail`, log endpoints
/// don't tag lines with the sandbox, and mix many requests' lines in batches, possibly out of
/// order: `id` (`FASTLY_TRACE_ID`) and `seq` put each request's trace back together. Falls back
/// to stdout if the endpoint can't be opened.
#[cfg(feature = "fastly")]
fn emit(line: &Line) {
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
            None => println!("{line}"),
        }
    });
}

thread_local! {
    // The trace being replayed, read from stdin on first use.
    static REPLAY: RefCell<Option<Replay>> = const { RefCell::new(None) };
}

fn with_replay<R>(f: impl FnOnce(&mut Replay) -> R) -> R {
    REPLAY.with_borrow_mut(|replay| {
        let replay = replay.get_or_insert_with(|| {
            use std::io::Read;
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input).unwrap();
            Replay::new(Trace::parse(&input))
        });
        f(replay)
    })
}

impl bindings::exports::proxy::recorder::replay::Guest for Component {
    fn next_host_line() -> Option<Line> {
        let line = with_replay(|replay| replay.next_host_line())?;
        println!("{line}");
        Some(line)
    }
    fn take_host_line(key: LineKey) -> Option<Line> {
        let line = with_replay(|replay| replay.take_host_line(&key))?;
        println!("{line}");
        Some(line)
    }
    fn expect_guest_line(key: LineKey) -> Option<Line> {
        with_replay(|replay| replay.expect_guest_line(&key))
    }
    fn fail(message: String) {
        panic!("{message}");
    }
    fn finish() {
        with_replay(|replay| replay.finish());
    }
    fn trace_cut() -> bool {
        with_replay(|replay| replay.is_cut())
    }
    fn check(line: Line) -> Vec<Line> {
        println!("{line}");
        // A replayed `wasi:cli/exit` ends the replay with the guest's status.
        if let Some(status) = line.exit_status() {
            with_replay(|replay| replay.check(&line));
            std::process::exit(status);
        }
        let answers = with_replay(|replay| replay.check(&line));
        for answer in &answers {
            println!("{answer}");
        }
        answers
    }
}
bindings::export!(Component with_types_in bindings);
