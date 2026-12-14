# P3 record and replay

**Record what the guest can observe at the Canonical ABI.** Use that sequence
as the logical clock. On replay, supply typed values from the trace and
control when the guest can observe each result. Cooperative workers can
prepare values independently of that clock.

In P2 a proxy can record a poll as a WIT call. In P3 an import can return
a future, then the guest can observe its readiness without another WIT
call. Suppose reads of A and B block, a poll returns empty, and a callback later
delivers B before A. Recording both values and the order in which the
writers finished cannot tell us whether the poll was empty or which
completion the callback received. Either choice can change a branch.

This is a design backed by [targeted experiments](#evidence-and-reproduction).
The [trace format](#trace-format) is designed for overlapping operations.
Compatibility with the P2 trace and recorder interface is outside scope.
The [Canonical ABI virtualization proposal](p3-event-selection.md) describes
a possible runtime interface for the same decisions.

## Assumptions and scope

| Assumption | Consequence |
| --- | --- |
| The driver loads the complete trace before the first guest entry. | The replay component serves imports locally and makes no calls to other components. All replay-side producers and consumers run in that instance. Only recording forwards to live services. |
| The guest executes cooperatively and is deterministic between observed boundaries for the same inputs. | One ordered cursor suffices if the shim covers every guest switch that can affect behavior. Parallel data races and hidden preemption are outside scope. |
| The guest treats handles as opaque. | Replay may rename handles consistently. A guest that branches on raw slot numbers needs those numbers preserved or virtualized separately. |
| The guest waits for an operation to release its buffer before accessing it. | Replay restores transferred data by that boundary. Reproducing intermediate writes to outstanding buffers requires additional tracing and is a lower priority. |
| A result that must be immediate can be produced locally without running another guest continuation. | A successful poll or immediate return cannot depend on letting a blocked guest run first. A genuine blocking wait can allow other guest work. |

The fixtures cover individual mechanisms. Replayability for every guest
in this scope remains [an open question](#limitations-and-open-questions).

## Correctness criteria

Fix the guest, inputs, host behavior and runtime configuration. Let **G**
be the set of possible guest-visible histories without instrumentation and
**R** the set during recording. Compare histories up to consistent renaming
of opaque handles. Include termination, traps and loss of progress.

| Property | Requirement | Example failure |
| --- | --- | --- |
| Replayability | Each trace reproduces the history that produced it. | Replay stalls waiting for a recorded completion. |
| Soundness | R ⊆ G | A worker turns an immediate result into a pending call and triggers a fallback. |
| Completeness | G ⊆ R | Always choosing A removes the legal branch where B wins. |

The goal is **R = G** and faithful replay of every recording. A restriction
that makes replay easier can still hide a concurrency bug. Even equal sets
can have different race frequencies. During recording, forward operations
and log actual outcomes. Reserve turn gating, forced selection and delayed
publication for replay. Check any extra scheduling point introduced in
either mode against the guest's observations.

## Where the work runs

| Participant | Responsibility |
| --- | --- |
| Driver | Identify each export invocation, preload replay data and drive the runtime while work remains. |
| WIT proxy | Record typed arguments, results, resource operations and stream payloads. On replay, prepare local answers and control their publication. |
| Guest ABI shim | Wrap canonical operations, callback returns and entries, and relevant guest continuations. Resolve local handles and check observations against the trace. |
| Runtime | Manage handle tables and task state, schedule cooperative threads and execute the real ABI transitions. |

For a host-produced stream or future, the proxy returns the readable end
and retains the writer. Reverse the roles for guest-produced data. A
[cooperative worker][threads and tasks] can own the endpoint and buffers
after the call [returns][returning]. A synchronous import can create the
worker with `thread.new-indirect` and schedule it with `thread.resume-later`.
Release call-scoped borrows before returning. Respect backpressure,
propagate cancellation and closure, and drain or cancel workers before
teardown.

The design needs no separate executor that polls every proxy job. A
synchronous helper can submit an async write, retain a blocked writer and
collect its completion later. This lets the guest return from the helper
and issue the matching read. The embedding still drives the runtime.

### Installing the shim

[`abi-instrument`](../crates/abi-instrument/src/lib.rs) takes a **compiled
Wasm component**. It preserves the public WIT and copies the guest's core
modules byte for byte. It instruments the root component only. Nested
providers keep their own ABI.

The caller selects sites by canonical declaration, role and core signature.
Wrapping a built-in or `canon lower` redirects all uses, including indirect
call fixups. A `canon lift` can wrap entry, callback and post-return
independently, even when several lifts share a core function. A callback
can deliver an event without a call to `waitable-set.wait`.

Each selected site gets a core adapter instance. It can import
`env.original` and the declaration's `env.memory`, when present, and must
export `wrapped` with the original signature. Identical adapters share the
module definition. `instrument_with_shim` also instantiates a self-contained
core module once per root component instance. Every adapter can import
its exports under `shim`. The shim owns the shared cursor.

[`abi_instrument::p3::instrument`](../crates/abi-instrument/src/p3.rs)
generates forwarding adapters with `wasm-encoder` and links the
[Rust shim](../crates/abi-shim/src/lib.rs) compiled to core Wasm. It
supplies the shim with a private `canon waitable.join` in the guest's
handle table. The adapters marshal arguments and read event payloads
from guest memory. Empty polls ignore the destination buffer, which may
still hold an earlier event.

The shim records, verifies and selects events. It appends or compares
one observation without suspending. A wait saves its request's row number
across the blocking call and records it with the delivery. Each adapter
call into Rust ends before the adapter calls the original guest function
or blocking operation.

The [test host](../tests/fixtures/p3-abi-thread/host/examples/record.rs)
uses Wasmtime guest debugging to locate the buffer through the shim's
`abi_trace` core export. [`trace::abi`](../crates/trace/src/abi.rs) converts
between typed JSON Lines and the fixed-width rows in that buffer.
Verification still runs the real operations. The shim traps
at the first mismatch and the host reports the expected and observed
rows. The host also checks trace exhaustion on return.

The example implements a subset of Γ for one invocation per instance.
Zero-based introduction rows label sets and async future reads. A blocked
read stays bound until poll, wait or callback delivers it. A set stays
bound until drop, including when packed into a `WAIT` instruction.
Submission order identifies the two reads because the fixture always
submits A before B. The 64 KiB buffer holds up to 3,276 rows. Rust keeps
live bindings and set membership outside the buffer. The example still uses
the fixture's real producers and inputs. Full replay needs task context,
typed payloads and control over when producers make results available.

[Wirm 6](https://docs.rs/wirm/6.0.0/wirm/ir/component/struct.Component.html)
handles dependency ordering and index renumbering, which made the poll
and callback prototype shorter. Its encoder also rebuilds every embedded
core module. Since the shim only changes component wiring, we prefer
`ReencodeComponent`. We plan insertions using the guest's validated types,
remap indices in one rewrite and validate the result. Revisit Wirm if we
need to instrument instructions inside guest functions.

## Clock and trace contract

Advance the cursor at each guest observation. Associate typed payloads
with their logical operation even if workers append them in a different
order. Private worker steps, wall time and the full set of ready events
behind a poll need no trace positions of their own.

| Boundary | What the trace must distinguish |
| --- | --- |
| Export entry, import start and return | Invocation, parent, function, arguments, initial state, any pending handle, terminal state and result |
| Stream or future operation | End, direction, attempt, requested count, immediate or blocked result, transferred prefix, status and closure |
| Wait, poll and callback | Consumer, logical set and membership changes, delivery path, event kind, source, status and payload, including empty polls and callback instructions |
| Cancellation | Request, immediate answer or `BLOCKED`, later acknowledgement or competing completion, and any transferred data |
| Ownership and scheduling | Binds, borrows, moves, drops, task and thread entry, yields, suspension and relevant continuation switches |

Split a blocking request and its delivery into separate positions linked
by operation identity. Other calls can make observations in between.
Serialize cursor updates and release any lock before suspension. Check
each request before starting work and each outcome before exposing it.
Fail on a mismatched request, impossible transition, extra or missing
observation, or loss of progress. A progress limit can detect a stalled
replay but cannot prove that its trace is impossible.

### Trace format

Use **JSON Lines**, one tagged observation per line. File order is the
clock. Each row names the logical guest task and operation. Give a request
an `id` when another row needs to refer to it. Keep immediate outcomes
inline. A blocking wait and its delivery occupy separate rows. Record
typed WIT values as WAVE strings and use opaque labels for handles.

In this excerpt, the stream end `in` already belongs to set `s`. L starts
a read, finds the set empty and requests cancellation. R receives the
result of L's read, including one transferred file.

```jsonl
{"task":"L","op":"read","id":"r","end":"in","count":2,"status":"blocked"}
{"task":"L","op":"poll","set":"s","event":null}
{"task":"L","op":"cancel","target":"r","status":"blocked"}
{"task":"R","op":"wait","id":"w","set":"s"}
{"task":"R","op":"deliver","request":"w","event":{"source":"r","status":"cancelled","count":1,"items":["#file-1"]}}
{"task":"R","op":"drop","handle":"#file-1"}
```

The wait request identifies the consumer and set. The source identifies
the exact copy attempt, which determines the event kind, endpoint and
payload type. A successful poll carries the same event inline. Use the
same references for calls and their later results. Preload by indexing
results by request ID while retaining one cursor for guest order. Reject
malformed records and unresolved references. A single “last import” slot
cannot represent overlapping calls.

## Extending Γ to async operations

Use the [resource binding rules](replay-labels.md#the-context-γ) for live
identities. Assign opaque labels at introduction. Check each call against
its parent, method, arguments and occurrence within that parent. Two
identical calls can finish in either order. Binding by completion order
would silently exchange their identities.

| Identity | Introduction | Retirement |
| --- | --- | --- |
| Invocation | Driver-supplied export identity or checked import occurrence | Return or cancellation acknowledgement ends this call's borrow scope. |
| Pending subtask | Async lowering produces a handle | `subtask.drop` after resolution. A return alone leaves the handle live. |
| Waitable set | Set creation | Set drop |
| Stream or future end | Creation or receipt at a known value position | Move or drop of this local end |
| Copy attempt | Each read or write, including retries | Completion or cancellation acknowledgement |

Maintain forward and reverse maps between a label and a local
`(instance, kind, slot)`. Remove both directions before reuse. **No
generation counter is needed** if all queued references are retired or
resolved before unbinding. A deferred worker must retain the observation
it needs instead of looking up a retired slot. A new attempt on a still-live
end has its own identity even when the handle and count are unchanged.

A guest subtask handle does not reveal an engine task ID or a parent.
Carry invocation context through callback entry and thread switches.
Scope lent resources per invocation. Returned owned resources and streams
can outlive the call. Γ identifies the current object. It cannot determine
which object won a race or which waiter consumed it.

## Replay decisions

### Preserve the initial state

Choose the publication path before async lowering or copying can expose
a result. A guest may start B only if A is pending. Changing A from
`RETURNED` to `STARTED` changes the calls the guest makes even if A
eventually returns the same value.

- For [`RETURNED`][async import ABI], publish the value and ownership
  changes immediately, without a guest-visible pending handle.
- For `STARTED`, keep a real task pending that the guest can join or cancel.
  Preserve `STARTING` separately when it occurs. Check the actual state
  seen by the enclosing caller as well as the inner result.
- For a blocked copy, retain the endpoint and buffer. Control when the
  opposing operation starts. An early write can turn a blocked read into
  an immediate read before a waitable set even exists.

Under the [blocking rules], a synchronous WIT call may suspend a thread
while eligible threads in the same instance run. If none can make progress
before it returns, the call traps. A sibling that runs during the handoff
can also change shared state. These rules differ from lowering an async
function through a synchronous ABI. Preloading removes the need to wait
on an external trace service during a guest call.

### Select the consumer and the event

If L and R wait on the same set, L can receive R's completion. Replay
needs both names. The source alone cannot say which continuation ran.

1. **Admit the recorded continuation.** Check the turn before export or
   callback entry, thread start or resumption. A check at the next import
   may come after a shared memory write. Park or yield an out-of-turn
   waiter while allowing independent producers to run.
2. **Make the selected operation eligible.** Authorize necessary producers
   before suspending. Track logical membership separately. Temporarily
   detach competing members with `waitable.join(w, 0)`, retaining the
   selection through callback delivery. For an empty poll hide ordinary
   readiness without consuming it. Preserve mandatory task cancellation.
3. **Check and commit.** Verify the actual consumer, live source, event
   kind, status, data and ownership effects. Restore membership and advance
   the cursor. Consuming the wrong event and replacing its handle can
   already have released a buffer or completed a subtask.

A late producer is harmless if the guest sees the recorded result and
all intervening effects match. Filtering cannot make an absent event ready.
An internal wait during a poll is safe only if no caller observes suspension
and no other guest observation changes. A turn check cannot undo an
already visible suspension. Blocking all producers can deadlock replay.

The Rust shim implements selection for **one consumer of blocked future
reads**. The join adapter records guest joins. With `--select`, the shim looks
ahead one row before a poll, a blocking wait or returning `WAIT`. It
checks that the requested source is live and belongs to the set, then
detaches competitors through its private join. An empty poll detaches every
tracked member. After checking the real result it restores surviving
members before guest code resumes. These private joins consume no rows.
This assumes the next observation is the delivery itself. Interleaved
waiters would need independent reservations and a way to admit the
recorded continuation.

### Reconcile cancellation and ownership

A request to cancel a subtask can still end in `RETURNED`. A stream
operation can report `CANCELLED` or `DROPPED` with a nonzero count.
Record each end's status and count independently. A reader can observe
`COMPLETED(1)` while the writer observes `CANCELLED(1)`.

- **Keep a blocked cancellation live.** If cancellation returned `BLOCKED`,
  preserve the pending operation and buffer until its event. With a local
  producer the shim can defer the physical cancel until the recorded
  delivery, allow the recorded transfer and closure, then check the real
  result. Forwarding immediately can instead return `CANCELLED(0)` and
  consume the only notification.
- **Apply the transferred prefix once.** Bind files as they become
  available to the guest, before the first use. A zero-count cancellation
  advances the attempt without advancing the file position. Retry only
  the unsent suffix. Keep the count for the peer even if the guest drops
  a file before the peer learns the outcome.
- **Keep strict drop checks.** Follow the [P2 destructor](../src/codegen/replay.rs).
  A live binding identifies a guest drop to check and consume. Destruction
  of an unsent file or one already moved back is private cleanup. Binding
  at offer creates spurious drops. Binding after guest use misses real ones.
  The trace checker distinguishes moves from drops and checks trace
  exhaustion. The [affine rules](replay-labels.md#trace-rules) allow live
  bindings at exit.

## Limitations and open questions

- **Scheduling coverage.** The fixtures gate selected waiters and identify
  exports by entry position. General replay must correlate overlapping
  host requests with guest entry, propagate task-local context and cover
  all relevant resumptions. Can it preserve enclosing call states under
  contention, including when the selected completion needs another guest
  continuation to run?
- **Concurrent cancellation.** The blocked cancellation fixture collects
  events sequentially. Two simultaneous waiters, concurrent changes to set
  membership and transfers of the affected handles still need joint testing.
- **Buffer visibility.** Hiding an event leaves any earlier writes visible.
  Supporting guests that inspect outstanding buffers would require tracking
  changes across turns, including partial copies and guest modifications.
  Staging during recording can eliminate legal observations.
- **Wasmtime 51.0.1.** The runtime rejects transfers of owned resources
  between stream ends in the same component instance. Only the blocked
  cancellation fixture uses an extra component instance to work around
  this restriction. We expect lazy lowering to remove it. The corresponding
  single-instance transfer remains unverified.
- **Runtime support.** The current shim has no general guarantee of
  invisible suspension. The [policy proposal](p3-event-selection.md)
  would move interception, waiter admission and isolated progress into
  the runtime. It would still require a legal way to produce each result.

## Evidence and reproduction

Run `cargo test -p abi-instrument -p abi-shim -p trace` for the binary
rewrite, policy and trace tests.
To record a callback followed by a wait, verify it and then reproduce the
result under reversed allocation, run these commands from the workspace
root. Omitting `--select` on the last line demonstrates the divergence.
The host passes no replay plan to the guest in any of these calls.

```sh
make build-abi-shim
wasm-tools parse tests/fixtures/p3-abi-thread/race.wat -o target/race.wasm
cargo run -p abi-instrument --example rewire -- target/race.wasm target/record.wasm \
  target/wasm32-unknown-unknown/release/abi_shim.wasm
cargo build --manifest-path tests/fixtures/p3-abi-thread/host/Cargo.toml \
  --target-dir target --example record
target/debug/examples/record target/record.wasm 4 false 1 > target/race.jsonl
target/debug/examples/record target/record.wasm 4 false 1 target/race.jsonl
target/debug/examples/record target/record.wasm 4 true 1 target/race.jsonl --select
```

Run `make test-p3-abi-thread` with Python 3, wasm-tools, Wasmtime and Rust
with the `wasm32-unknown-unknown` target. This includes `make test-p3-rewire`
and the standalone `make test-p3-blocked-cancel` Rust host.
The [driver](../tests/fixtures/p3-abi-thread/run.py)
and [host](../tests/fixtures/p3-abi-thread/host/src/main.rs) use fresh
processes and stores respectively. Results below use Wasmtime 51.0.1
and wasm-tools 1.262.0. Counts describe the tested schedules only.

| Design question | Evidence |
| --- | --- |
| Can the shim be inserted automatically? | [Rewiring a compiled component](../tests/fixtures/p3-abi-thread/rewire.py) preserved all original core modules, the public WIT and 10 of 10 race results. |
| Can verification distinguish renaming from a changed winner? | All 12 traces verified with original slots and with the set allocated after acquiring the futures. Reversing the winner diverged at the first changed delivery in 12 of 12 runs. |
| Can the injected shim select the winner? | All 12 reversed races matched the original guest result with both original and shifted slots. Seven early-producer runs preserved empty polls. A late producer failed at the required successful poll. The tests rejected 18 malformed or inconsistent traces. |
| Does recording change behavior? | [Forwarding and logging](../tests/fixtures/p3-abi-thread/coverage.wat) preserved six observed histories. Staging lost two. With shared waiters an extra yield lost six orders and added three. |
| Are delivery events sufficient? | Guests inspecting outstanding buffers diverged in 2 of 8 event-only replays. Recording visible writes closed those two gaps. [Controlled publication](../tests/fixtures/p3-abi-thread/publish.wat) matched 12 of 12 runs. |
| Can trace loading affect the caller? | [Preloading](../tests/fixtures/p3-abi-thread/prebuffer.wat) matched 16 of 16 runs. On-demand loading changed the enclosing state in six. [Nested calls](../tests/fixtures/p3-abi-thread/nested.wat) exposed sibling interference and synchronous traps. |
| Can allocation and scheduling differ? | [Futures](../tests/fixtures/p3-abi-thread/race.wat) and [subtasks](../tests/fixtures/p3-abi-thread/tasks.wat) replayed under changed allocation and slot reuse. [Overlapping calls](../tests/fixtures/p3-abi-thread/overlap.wat) reproduced 24 private-set and 144 shared-set delivery plans, including synthetic orders. |
| Does ownership survive retries and races? | Strict Γ checks passed in 34 [single-transfer and async open](../tests/fixtures/p3-abi-thread/resources.wat) replays, 88 consecutive-write replays and 384 [concurrent replays](../tests/fixtures/p3-abi-thread/resource-race.wat). Controls rejected stale attempts and invalid drops. |
| Can cancellation finish later? | All 64 [blocked cancellation](../tests/fixtures/p3-abi-thread/host/cancel.wat) replays matched both event order and ownership. Both read-first and write-first orders occurred. |

[threads and tasks]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#threads-and-tasks
[returning]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#returning
[blocking rules]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#blocking
[async import ABI]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#async-import-abi
