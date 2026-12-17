# P3 record and replay with a thin ABI layer

**Status: draft design and plan.** It starts from the
[p3-abi-thread design](https://github.com/chenyan2002/proxy-component/blob/p3-abi-thread/docs/p3-record-replay.md)
and keeps its core decisions: record the guest's observations in order, keep the guest's core
modules byte-for-byte, use real runtime tasks and endpoints, no executor. It changes where the
code lives.

**Thesis.** The ABI rewriter only *wires*. Every hooked canonical site gets the same stateless
forwarding adapter, which never reads memory, holds no state and knows no types. Everything
else (the clock, Γ, pending operations, typed values, publication) lives in the generated
imports proxy, written in Rust on top of `gamma`, `trace` and the existing traits.

Nothing here has been run. The spec claims were checked against the current
[Concurrency.md](https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md)
and [CanonicalABI.md](https://github.com/WebAssembly/component-model/blob/main/design/mvp/CanonicalABI.md).
Wasmtime's behavior where the spec allows a choice is listed under [Spikes](#spikes).

## What changes from p3-abi-thread

| p3-abi-thread | This design |
| --- | --- |
| Per-operation adapter bodies in `p3.rs`, with memory loads and control flow | One adapter template driven by a table. One fixed thread trampoline. |
| `abi-shim` core module holding the cursor, bindings and selection | Removed. State lives in the imports proxy, as ordinary Rust. |
| Proxy component assembled by hand with `ComponentBuilder` (`p3/future.rs`) | The wit-bindgen proxy we already generate, plus a hook interface it exports. |
| Fixed-width rows in Wasm memory (`trace::abi`) | The JSON Lines trace only. |
| Hooks on sets and joins, and filtering live producers with `waitable.join` | No set hooks. Replay always owns the peer, so it publishes exactly one event. |
| Adapter loads the event and the future's value from guest memory | The runtime lifts them: hooks are WIT functions lowered with the guest's memory. |
| Record and replay rewrite the guest differently | One rewritten guest. The mode is the proxy it is composed with. |

## Architecture

```text
              exports proxy ──calls──▶ guest (rewritten wiring, same core modules)
                   │                     │  WIT imports        │  proxy:abi hooks
                   │ next-export         ▼                     ▼
                   └──────────────▶ imports proxy  (clock, Γ, endpoints, trace cursor)
                                         │ record: live host      │ recorder / stdin, stdout
```

The guest's WIT imports and its hook imports are bound to the **same imports proxy instance**
by the outer composition, as the p3-abi-thread plan already intends.

The guest can only call what is instantiated before it, so hooks cannot reach the exports
proxy. The exports proxy still makes every export call. What it cannot know is *when*: the
position in the trace is only known inside a hook. So it asks the component that receives the
hooks, through one function, `next-export` (see [Replay](#replay)).

Three spec rules make a WIT function a safe hook:

- **A non-`async` function ignores backpressure, explicit and implicit.** A hook enters the
  proxy at once, even while a proxy task holds the instance lock.
- **A non-`async` function cannot block the caller.** A hook returns before any other guest
  code runs, so it adds no schedule of its own.
- **When both ends belong to components, read, write, cancel and drop are deterministic.**
  A write made inside a hook completes the guest's pending read before the hook returns.

## The ABI layer

### One adapter template

```wat
(func $wrapped (param ...) (result ...)
  call $before        ;; optional
  call $original
  call $after         ;; optional
  call $drain)        ;; optional, a shared helper
```

A row of the site table says which steps a site has and how each hook argument is built. An
argument is one of: parameter *i*, the result, a constant, or the current thread index. That is
the entire code generator. It has no branch on the operation.

Two details remove the memory accesses the current adapters have:

- **Event payload.** `waitable-set.wait` and `poll` write two words at `ptr`. The hook takes
  `payload: list<tuple<u32, u32>>` and the adapter passes `(ptr, 1)`. The runtime lifts it.
- **Typed buffers.** A typed observer takes `list<T′>` and the adapter passes `(ptr, count)`,
  as in the current design.

### Hook interface

```wit
package proxy:abi;

interface hooks {
  /// `site` indexes the plan. `thread` is `thread.index` in the calling instance.
  before: func(site: u32, thread: u32, a: u32, b: u32, c: u32);
  after:  func(site: u32, thread: u32, a: u32, b: u32, c: u32, %result: u64);
  /// After wait and poll. Callback entry has its event in core parameters and uses `before`.
  event:  func(site: u32, thread: u32, set: u32, code: u32, payload: list<tuple<u32, u32>>);
  /// Buffers to observe now: an observer index + 1, or 0 when there are none left.
  next-capture: func() -> u32;
  capture-region: func() -> u64;      // ptr | count << 32
}
```

No built-in has more than three `i32` operands, and only `stream.new` and `future.new` return
an `i64`, so two scalar functions cover them all. The proxy looks the site up in the plan to
know what the operands mean. The plan is data shared by the rewriter and by codegen, which
embeds it in the proxy as a constant table.

**Deferred capture** is the one place a hook steers the adapter. A blocked read's buffer is
known at the read and filled at a later delivery. So after any site that can complete an
operation, the adapter calls a shared helper of about ten instructions:

```text
drain:  while (k = next-capture()) != 0:
            (ptr, n) = capture-region()
            call_indirect observers[k - 1] (ptr, n)
```

This replaces `destination` / `future_value` and works for any payload type and any number of
outstanding buffers. Async import results use the same path: the proxy saves `retptr` at the
call and asks for a capture when the subtask returns.

### Sites

| Site | Hooks | Why |
| --- | --- | --- |
| Lift entry, callback | before, after | Turn start. The returned `EXIT` / `YIELD` / `WAIT` code is the turn's end. |
| `waitable-set.wait`, `poll` | before, event, drain | The delivery points. |
| `thread.yield`, `suspend`, `*-then-resume`, `*-then-promote` | before, after | Turn end and turn start. |
| `thread.new-indirect` | trampoline | Sees a thread's first and last instruction, even if it calls nothing. |
| `canon lower`, async | after, drain | Binds the subtask slot. Captures results now or at delivery. |
| `canon lower`, sync, of an `async` function | before, after | The call can suspend the caller: a turn boundary. |
| `{stream,future}.{read,write}` and `cancel-*` | before, after, drain | Status and count. Replay arms the peer in `before`. |
| `subtask.cancel` | before, after | Its result is nondeterministic. |
| `{stream,future}.new` | after | Pairs the guest's two slots. |
| `*.drop-readable`, `drop-writable`, `subtask.drop` | before | Retires a slot before it can be reused. |
| Lower, lift or `task.return` whose signature carries a stream or future | a view call | Binds guest slots to labels (see [Views](#views-and-slot-binding)). |

**Not hooked:** `waitable-set.new` / `drop`, `waitable.join`, `thread.resume-later`,
`thread.index`, `backpressure.*`, `context.*`, `resource.*`, `error-context.*`, `task.cancel`,
and sync lowerings of plain synchronous functions. These are either deterministic guest
actions that replay never has to answer, or already visible to the WIT proxy.

Dropping the set hooks is safe because replay never needs set membership. It makes at most one
event pending, the one the trace delivers next, and checks the source of what the guest then
receives.

### Thread trampoline

`thread.new-indirect` is the only site the template cannot express, because the hook must run
inside the new thread. One fixed core module per site does it: create the thread on a
trampoline in that site's slot of a shared table, then copy the start `funcref`, read from the
guest's table at creation as the spec does, into a private table **indexed by the new thread's
index**. The guest may overwrite its own slot before the thread runs. The trampoline calls
`before`, the saved function, then `after`, under a second site id, `thread-start`. Creation
reports the new index through `after`. The start function never passes through proxy state.
Checking the start function's type would need `ref.test` from the GC proposal, so a wrong type
traps at the thread's start instead of at creation.

### Nested components

Toolchain output nests its code: componentize-py and wac put every canonical definition inside
nested components. Each nested definition is rewritten like the root. Its sites go through the
same adapter template, and the same `proxy:abi/hooks` instance reaches it as an import.

Site ids stay global, so the hook signatures do not change. A definition numbers its own sites
from 0. One instance's site id is its **base** plus the local id. A nested definition also
imports `proxy:abi/instance`, which exports `base: func() -> u32`, and caches the base on first
use. A definition that takes hooks (it has sites, or instantiates one that does) gets them at
each `instantiate`. The parent passes its own hooks, and an instance of a small generated
wrapper component that returns the parent's base plus a constant. Instances are numbered depth
first in binary order, root 0. A definition with `n` sites takes `n` ids plus the ids of all it
instantiates. The rewriter lists every instance's sites in id order, each with its `instance`
and `definition`, so a definition instantiated twice reports two disjoint id ranges.

**Internal and external calls.** A lowering inside the guest can call another of its own
instances, and a lift can be called only by one. No WIT proxy sees those calls, so the trace
holds no entry for them, but their hooks still mark turn boundaries. The rewriter evaluates the
guest's wiring once per instance, through every instantiation argument, alias and export. Each
`HookSite` then carries `functions`:
- for a lowering, the root import it reaches;
- for a lift and its callback, the root exports that reach it, including through
  wit-component's re-export shim;
- nothing if the call stays inside the guest.

This is per instance: one definition instantiated with a host import and again with a sibling's
export gets an external lowering in the first instance and an internal one in the second. A
hooked lift that both the host and a sibling call is rejected. For an async lowering the
caller's only hook is `after`, so the callee's `before` comes first and looks like a host call.
The proxy would bind the wrong task, or record an export call that never happened. Lifts of
synchronous functions are not hooked, so a guest may call those from both sides. The fix, if
a composition needs it, is a second `canon lift` of the same core function for the internal
callers, so the two paths enter different sites.

A definition that takes hooks may only be instantiated: exporting it or passing it as a
component argument is rejected, because its imports changed. Instantiating an imported
component is also rejected, because that code cannot be observed. Outer aliases resolve to the
enclosing definition.

## The proxy side

### Clock: turns

A **turn** is guest execution between two points where the runtime may switch: it starts at an
entry, a callback, a thread start or the return of a blocking built-in, and ends at the next
such built-in or return. Inside a turn the guest is deterministic given what its operations
return. The trace is the sequence of turns, each with the operations it performed, in order.
The cursor is a position in that sequence, as before.

The proxy runtime (a Rust module linked into the generated imports proxy) holds the state
below. As built, the first two, the cursor and Γ, are the recorder component's, which the
runtime calls (see step 2): only the scheduling has to be in the imports proxy.

- the cursor over the preloaded trace, or the recorder sink;
- **Γ**, one map from labels to bindings of one shape: τ, one identity, and the task the
  binding belongs to. The identity is attached where it becomes visible, and is one of:
  - `ProxyHandle`, for a resource: the proxy's number for it.
  - `GuestHandle`, for a subtask: its index in the guest instance's handle table.
  - `Thread`, for a task (its implicit thread) or a thread: its index in the guest instance's
    thread table. Tasks, subtasks and threads are the guest's own objects.
    The proxies have their own objects for the same calls, numbered in their own tables, and
    nothing relates the two numberings. None is needed. A `Call` is the current turn's, a
    thread is in one call at a time, and the lowering's `after` attaches the handle to its
    thread's open call. The forwarding code keeps the label for the result.
  - A stream or future end's will be a `GuestHandle` too: it is in the same table as a
    subtask. The proxy's handle for an end is renumbered whenever the end moves between
    tables, so it names nothing for long. Replay keeps the peer end it owns among the
    endpoints, by label;
- **pending operations**: per label, the buffer `(ptr, capacity, observer)` and the attempt;
- **endpoints** (replay): the proxy's own end of every stream and future, type-erased, by
  label;
- **parked calls** (replay): async imports the trace says are still pending.

### Views and slot binding

The WIT proxy sees a stream as a handle in *its* table. The guest's hooks name the same stream
by the *guest's* slot. One value must be seen from both sides.

The existing [`observation.rs`](https://github.com/chenyan2002/proxy-component/blob/p3-abi-thread/src/traits/observation.rs)
projection gives the second view: replace each `stream` and `future` leaf with a one-field
record, keeping the layout. Extend it from payloads to **signatures**. A view has the same
flattening as the original, so the adapter passes its own core parameters to the lowered view
function unchanged. A result in memory is passed as `(retptr, 1)` to a `list<R′>` parameter.

Γ binds an end's label in two steps, as it does a subtask's:

1. In the forwarding code, `Relate` on the real value binds each end's label, with no
   identity yet, and notes the call that introduced it. Replay keeps the proxy's handle among
   the endpoints.
2. In the view hook, `Relate` on the view reaches the same ends in the same order. The slot
   record's leaf attaches the guest handle to that call's next binding that has none.

There is no separate trait and no queue: the half-filled bindings in Γ are the queue. Keying
them by call keeps overlapping calls apart. A resource leaf in a view is a no-op, because Γ
knows resources by their proxy number. For a pending async import the second step runs at
delivery, through the capture path.

### Traits

| Trait | Status | Role |
| --- | --- | --- |
| `ToValue`, `ValueTyped`, `ToRust` | existing | WAVE in the trace, both directions. |
| `Relate` (Synth, Check, Elab) | existing | Labels for every value that crosses, including observed payloads. Its leaf for a view's slot record attaches the guest slot. |
| `ToProxy` | existing | Record forwarding. Its identity case decides the payload path below. |
| `Endpoint` | new, one generic impl | A type-erased proxy end: start a read or write, drain, cancel, drop. |

`Endpoint` is implemented once, over wit-bindgen's `StreamVtable<T>` / `FutureVtable<T>` raw
intrinsics plus `ToRust` / `ToValue`. It must not use wit-bindgen's `async` read and write,
which need a task to await in. A hook starts an operation; if it blocks, the completion is
taken from a private waitable set by a later hook, as `finish_write` does today.

### Recording

Nothing is controlled. Hooks only append observations.

- **Calls.** The WIT proxy records arguments and results as on `main`. An async import is
  forwarded by an async export of the proxy. The `after` hook of the guest's lowering records
  whether the guest saw `RETURNED` or `STARTED` and binds the subtask slot.
- **Deliveries.** `event` and callback `before` record the consumer thread, the source label
  and the status, then request a capture of the completed buffer.
- **Payloads whose `ToProxy` is the identity** (no resource inside): the end is passed through
  untouched and the typed observer records what the guest read or wrote. The producer and
  consumer stay directly connected.
- **Payloads that need conversion** (a resource inside, e.g. `future<result<option<trailers>>>`):
  the guest and the host disagree on the resource type, so direct connection is impossible.
  The proxy relays: it reads, converts with `ToProxy`, relates, logs the values per label, and
  writes to its own pair. The guest-side hooks still record status and count; the values are
  the next *n* in that label's log. The relay runs as ordinary wit-bindgen async work with no
  clock. It makes some schedules less likely but never records a history that did not happen.

### Replay

The imports proxy owns the peer of every end and answers every call. Two rules place results:

1. **Arm immediate outcomes.** When the trace says the guest's next operation on an end
   completes at once, the proxy starts the matching operation on its end beforehand. It stays
   pending and is invisible until the guest acts. The `after` hook of the guest's operation
   checks the count and arms the next one.
2. **Publish at the end of a turn.** In the `before` hook of a wait, poll, yield, suspend, or
   in the `after` hook of an entry or callback return, look at the next turn in the trace.
   If it is a delivery, complete exactly that operation now. If it is another thread's turn,
   publish nothing. That thread's turn end will publish.

Rule 2 reproduces the sibling example of the current design without set filtering: the wait
publishes nothing, the sibling runs, and the sibling's exit publishes B.

**Pending async imports** need a subtask the guest can wait on, and resolving it takes a
`task.return` from the proxy task that owns it. That task parks. The hook that publishes wakes
it and hands it the thread: `thread.yield-then-promote`. The parked task returns its value and
exits, and the spec then resumes the hook's thread before the hook's caller. The guest's event
is pending when the hook returns, which a `poll` requires. Spike S1 confirms this on
Wasmtime 51 for both callback-lifted and stackful parked tasks.

**Exports.** The exports proxy's `start` keeps `main`'s loop: take the next export entry,
call the export, check its result. The one change is that `replay-export` becomes
`next-export: async func() -> option<export-event>`, served by the imports proxy. It is a
parked call like any other, released by the hook that finds an export entry next in the trace.
The task's label is bound by the guest's entry hook, which fires as soon as the driver calls,
so no id is passed between the proxies. Stream ends in export arguments come from typed
functions generated next to the resource functions of `proxy:conversion`, so that all peers
live where the hooks are.

**Checks.** Every hook compares the guest's actual operation and outcome with the cursor
before the guest continues. A mismatch reports the turn, thread, operation, expected and
actual values.

**Fuzz and dialog** use the same two rules with chosen values instead of a trace. Rule 2
becomes a choice among the guest's pending operations, which gives schedule exploration.

## Trace format

JSON Lines, one observation per line, in guest observation order. The format is new; it does
not stay compatible with `main`'s. It is the only format of the `trace` crate, and the
synchronous pipeline writes it too: its `Recorder` gives every export a task and every import
call a subtask, and its `Replayer` checks that each line runs in the open task and that each
`Ret` is the open call's. A drop by the guest is `GuestDrop`, in its task; a drop by the host is
`HostDrop`, in none.

The line types are `proxy:recorder/types`'s, which the `trace` crate generates with wit-bindgen
and serde; only `Line` is written by hand, to keep the event's key at the top level. So a case
without a payload is `null` (`"Wait":null`), a case with one value is that value
(`"HostDrop":"#x-1"`, `"Poll":"#subtask-2"`), and a field with no value is `null`
(`"ret":null`), which a trace may also leave out.

Two kinds of label name Component Model objects:

| Label | Component Model object | Bound at | Consumed at |
| --- | --- | --- | --- |
| `task` field, `#task-N` | The guest's **task**, created by `canon lift` for one export call | `Export` | Its exit, or cancellation. An async task may run on after `ExportRet`. |
| `subtask` field, `#subtask-N` | The **subtask** of one import call, the caller's side of it | `Call` | `Ret` or `Deliver` |

A `Call` line's `task` is the subtask's supertask, the relation the spec fixes when an import
is called. So the trace records the async call stack and needs no parent field. When the
callee is another component, its own task is the callee's business and is not in this trace.
A call between two instances of the guest is a `Call` with no method, written at the callee's
entry, so before the callee's lines. The callee's task has no `Export`, and its results reach
no proxy, so its `Ret` or `Deliver` has none.

- **Every line names the task it runs in**, and its thread as `#thread-N` when that is not the
  task's implicit thread.
- **Labels are Γ's**, bound and consumed like a resource's, and can be rebound after. They are
  not the runtime's handle indices, which the guest and the proxies number differently.
- **Every import call gets a subtask label, even one that returns at once.** The spec creates
  a subtask for every import call; only a guest handle is skipped when it returns at once. The
  result cites the label wherever it appears. `Ret` is a result the guest got at the call site.
  `Deliver` is one it got from a wait, a poll or a callback.
- **An end names its own operation.** An end has at most one read or write in flight, so a
  delivery cites the end.

```jsonl
{"task":"#task-1","Export":{"method":"wasi:http/handler.handle","args":["#request-1"]}}
{"task":"#task-1","Call":{"subtask":"#subtask-1","method":"wasi:clocks/monotonic-clock.wait-for","args":["250000000"]}}
{"task":"#task-1","Call":{"subtask":"#subtask-2","method":"wasi:http/types/request.consume-body","args":["#request-1","#future-1"]}}
{"task":"#task-1","Ret":{"subtask":"#subtask-2","ret":"(#stream-1, #future-2)"}}
{"task":"#task-1","Read":{"end":"#stream-1","blocked":true}}
{"task":"#task-1","Wait":null}
{"task":"#task-2","Export":{"method":"wasi:http/handler.handle","args":["#request-2"]}}
{"task":"#task-2","Wait":null}
{"task":"#task-1","Deliver":{"source":"#stream-1","items":"[104, 105]"}}
{"task":"#task-1","Poll":null}
{"task":"#task-1","Wait":null}
{"task":"#task-1","Deliver":{"source":"#subtask-1","ret":"()"}}
{"task":"#task-1","ExportRet":{"ret":"ok(#response-1)"}}
```

A turn is a maximal run of lines with the same task and thread. `Export`, `Deliver`, `Resume`
and a thread's `Start` begin one.

The task of a hook comes from the current thread index, bound to the task's label at entry.
Every hooked definition reads it through `thread.index`, which belongs to the threads feature.
Stock Wasmtime leaves that off (spike S7), so hosts of an instrumented guest must enable
`component-model-threading`, e.g. `wasmtime serve -W component-model-threading`. Our embedding
and the Makefile's `wasmtime` do.

## Limits

- **Several ready guest continuations.** When two guest threads are ready, or a ready thread
  competes with an export arrival or with waiters sharing a set, the runtime chooses. Replay
  detects a wrong choice at the next turn start and stops with a specific diagnostic. It does
  not force the order. A possible extension is a gate at yield sites that yields again until
  its turn; it needs a loop in the adapter and is left out of the minimal layer.
  The generated exports proxy makes this likely in one case: an export the host called while
  another guest task was ready, e.g. one that had just yielded. The host's call enters the
  guest at once, but a replay's export goes through `next-export` and a task of the exports
  proxy first, so the ready task runs before it. `tests/fixtures/p3/driver.wat` calls its
  yielding export last for this reason.
- **A wait with an event already pending** may still switch threads according to the spec.
  Rule 2 relies on the runtime not doing so when the trace has no intervening turn. Wasmtime 51
  returns at once even with a ready sibling thread and a yielding task (spike S4); another
  runtime that switches is caught at the next turn start.
- **Relayed payloads** lose some recordable schedules (see [Recording](#recording)).
- **Trace output** through blocking stdout can still perturb timing. Unchanged.
- **Scope.** Root canonical sites only, 32-bit memories, opaque handles, cooperative
  execution, as in the current design.

## Spikes

Each is a small fixture on Wasmtime 51 and decides a design point before code depends on it.

| | Question | If it fails |
| --- | --- | --- |
| S1 | Can a sync hook resolve a parked call before returning, by `yield-then-promote` to a callback-lifted task? Does a plain `thread.yield` loop also work, without the threads feature? | Lift parked calls stackfully with raw built-ins. Last resort: resolve after the hook, and reject polls and races that need it. |
| S2 | Flat view call: a typed hook lowered in the guest, called with a lowering's own core parameters, moves no handle. | Spill to memory and reuse the list form, which the observer test already covers. |
| S3 | Are async results in the caller's memory by the time the `RETURNED` event is delivered? | Bind at first use by checking against the trace. |
| S4 | Does `waitable-set.wait` return at once when the event is already pending? | Publish from the previous turn end only when no other guest thread is ready; diagnose otherwise. |
| S5 | Raw vtable operations from a non-async export of a wit-bindgen proxy, with a completion collected by a later call. | Generate the endpoint intrinsics ourselves from the plan. |
| S6 | Can a relay run with no async import or export task alive? | The export wrapper keeps one pump call into the imports proxy open while an async export runs. |
| S7 | Does stock Wasmtime accept `thread.index` in a guest that uses no other thread built-in? | Infer the task from entries and waited sets, and reject guests whose tasks share a set. |
| S8 | With one Γ in the imports proxy, can the exports proxy's sync Γ call land in the middle of a hook's yield? Must a borrow lent to an async export end at its `task.return` or at its exit? | Serialize Γ calls behind the hooks; end lend scopes at the task's exit, which only a hook sees. |

**S1 result** (`crates/abi-instrument/tests/spike_s1.rs`, Wasmtime 51.0.1). Yes. A proxy
parks an async `get` on an internal future, in both a callback-lifted and a stackful version.
The guest async-calls `get`, calls the proxy's sync hook, then polls at once. If the hook only
writes the future, the poll sees nothing. If the hook also switches once, the poll sees `get`
RETURNED with the value. That holds for `thread.yield-then-promote` to the parked task's thread
and for a plain `thread.yield` loop, which also works without the threads feature. Either way
one switch is enough. A ready guest sibling thread does not run during the hook's switch; it
waits for the guest's own next yield. A sync task that yields only switches to work in its own
instance, so the hook cannot open a guest turn the trace lacks. **Decision:** the publishing
hook uses `thread.yield-then-promote` to the parked task's thread and loops on `thread.yield`
until that task has returned.

**S2 result** (`crates/abi-instrument/tests/spike_s2.rs`, Wasmtime 51.0.1). Yes. The guest
imports each original and its view, with every `stream` replaced by `slot { slot: u32 }`,
and one core module imports both lowerings at the same core type. Instantiation succeeds for
a bare end and a `u32` (`i32 i32`), `option` (`i32 i32`), `result<_, string>` (`i32 i32 i32`)
and `list` (`i32 i32`). Each view, called with the original's core values, sees the guest's
own handle numbers in the original's positions. The two spilled forms work as `(ptr, 1)` to
a `list` of the view: an async lowering's parameters past four flat values, read as one
`tuple<u32, u32, u32, u32, slot>`, and an async lowering's result area. Afterwards the guest
still owns every end: it moves two with the originals and drops the rest. Moving or dropping
an end traps if the end isn't the guest's. The proxy's own numbers for the moved ends differ
from the guest's, and a later end reuses a moved one's slot. **Decision:** the view hooks take
the adapter's core parameters unchanged. Spilled parameters and result areas go as `(ptr, 1)`
to a `list` of the view. The memory fallback is not built.

**S3 result** (`crates/abi-instrument/tests/spike_s3.rs`, Wasmtime 51.0.1). Yes. A
callback-lifted callee yields before `task.return`, so the guest's async call is STARTED.
The guest fills the result area with a sentinel first.
- **Before the event:** the area still holds the sentinel when the guest waits, and the
  guest's `realloc` hasn't run.
- **At RETURNED:** a `u32`, a `string` and a `future<u32>` are all in place when the event
  arrives, whether through a stackful `waitable-set.wait` or a callback. The string has been
  placed by the guest's `realloc`, and the future is a live handle in the guest's table (it
  can be dropped).
- **Polling between `thread.yield`s:** the area changes in the same turn as the poll that
  returns the event, never in an earlier one. The callee's `task.return` writes the result
  and queues the event together.

**Decision:** a lowering's result is read, and its ends bound, at its RETURNED delivery: in
the `event` or callback `before` hook, or in the lowering's `after` hook when it returns at
once. Binding at first use is not built.

**S4 result** (`crates/abi-instrument/tests/spike_s4.rs`, Wasmtime 51.0.1). Yes. The guest
completes a future read inside its own instance, so the read's event is pending in a set, then
waits on that set. It waits once with a stackful `waitable-set.wait` and once by returning
WAIT from a callback-lifted entry. Competing work is present in some runs: a guest sibling
thread made ready by `thread.resume-later`, and another task of the same instance that is
yielding (YIELD from its callback, 50 times). Every run returned FUTURE_READ with the value at
once, in the same turn. Neither the sibling nor the yielding task ran before the wait returned
or before the callback was called. Both were still live: the yielding task had none of its
callbacks done when the wait began, finished all 50 after it, and the sibling ran after it.
**Decision:** Rule 2 stands as written. A turn end with the next delivery already published
continues the same thread. The fallback (publish from the previous turn end only when no other
thread is ready) is not built. The Limits entry stays: the spec allows a switch here, and replay
diagnoses it at the next turn start if a runtime takes one.

**S5 result** (`crates/abi-instrument/tests/spike_s5.rs`, Wasmtime 51.0.1, wit-bindgen 0.63).
Yes. The proxy is a wit-bindgen crate (`tests/fixtures/spike_s5`) with sync exports only.
- **Starting:** each `begin` export starts a stream read, a stream write or a future read
  through the payload's generated vtable (`<T as wit_stream::StreamPayload>::VTABLE`,
  `wit_future::FuturePayload`), and gets BLOCKED. It joins the end to a private waitable set.
- **Completing:** between the calls, a WAT driver completes the operation from its own end at
  once.
- **Collecting:** the later `collect` export polls the set. It gets STREAM_READ (4 bytes, in
  the buffer), STREAM_WRITE (3) or FUTURE_READ (the value), for the parked end.

None of this uses wit-bindgen's async runtime or a task to await in. What the proxy has to do
itself:
- take the end out of its typed wrapper, with `StreamReader::take_handle` or by forgetting a
  `StreamWriter`, so that wit-bindgen doesn't drop the end;
- keep the buffer alive until the completion is collected;
- declare `[waitable-set-new]`, `[waitable-join]` and `[waitable-set-poll]` from `$root`
  itself, because wit-bindgen's `WaitableSet` is private.

The vtables live in wit-bindgen's `async` feature, which the workspace's wit-bindgen
dependency does not enable yet. **Decision:** `Endpoint` is built on the generated vtables.
Generating the endpoint intrinsics ourselves is not needed.

**S7 result** (`crates/abi-instrument/tests/spike_s7.rs`, Wasmtime 51.0.1). Stock Wasmtime,
as configured by `wasmtime serve -W component-model-async`, rejects `thread.index` at compile
time: it requires `component-model-threading`, which is off by default. It is the only
obstacle; the same guest compiles with a constant in its place. With the feature on, each
callback-lifted task runs on its own implicit thread: two overlapping tasks got indices 1 and
2, each the same at entry and at all three callbacks. Indices are reused after exit: a later
third task got 2. So the index names a live task only, and the label binding must be redone at
every entry. **Decision:** hosts always enable `component-model-threading`, and every hooked
definition lowers `thread.index`. The inference fallback is not built.

**S8 result** (`crates/abi-instrument/tests/spike_s8.rs`, Wasmtime 51.0.1). *Entry:* no.
A sync hook in the imports proxy yields 10 times while the exports proxy has a
callback-lifted task ready, mid-spin, whose every turn makes a sync call into the imports
proxy. None of that task's turns runs during the hook, in either start order; all 50 run
after it. So, as S1 found for a guest sibling, a hook's yield runs only the imports proxy's
own work, and a Γ call from the exports proxy never interleaves with a hook. *Borrows:* at
`task.return`. A callback-lifted export lent a borrow traps at `task.return` ("borrow handles
still remain at the end of the call") unless it has dropped the borrow, even if it drops it
later in the same turn or the next. **Decision:** the imports proxy serves Γ to the exports
proxy with no locking beyond the runtime's. A task's lend scope ends at its `ExportRet`, which
the exports proxy reports with the task's label (`export-ret`), so Γ needs no `end-scope` of
its own, and no hook. Γ calls from the exports proxy name their task, since exports overlap.

The scalar future prototype already shows the pieces S5 confirms: a write left pending by one
hook and collected by another, and a typed observer over guest memory.

## Implementation plan

**1. Thin rewriter.** *Done* in [`crates/abi-instrument`](../crates/abi-instrument):
`instrument` returns the rewritten guest and its site list. One validating pass collects every
definition's sites and wiring, then the rewriter places a prefix at the start of each
definition that takes hooks. The shim and embedded proxy of p3-abi-thread are gone, and
`abi-shim`, `p3/future.rs` and `trace::abi` were never brought over. The tests run
`future.wat` and `stream.wat` from p3-abi-thread, a new `call.wat` and nesting variants of it
on Wasmtime 51 with hooks that only log. Each log is checked line by line, the results equal
the uninstrumented runs, and every core module is kept. `tests/wasi_http_p3.wasm`, a Rust
wasi:http@0.3 service, serves requests on Wasmtime's own P3 host the same way instrumented or
not. Not yet exercised: a capture request, which needs the typed observers of step 3.

**2. Proxy runtime and calls.** Add the runtime module: cursor, slot Γ, turn bookkeeping.
Generate the hook exports and the embedded plan. Record and replay async imports, parked calls
and the export driver. Extend the trace schema with turns and deliveries.
*Done when* a guest with overlapping async imports and exports, and no streams, round-trips
under stock Wasmtime with immediate and pending results, waits, polls and callbacks.

*Done.* The trace schema is the `trace` crate's only format. Γ binds tasks, subtasks and
threads to their guest handles and thread indices
([`crates/gamma`](../crates/gamma/src/lib.rs)).
[`crates/abi-proxy`](../crates/abi-proxy) records and replays with one `Runtime`. It takes
the hooks and the forwarding code's calls and results. In a record it writes the trace in
guest observation order. In a replay it checks each line it would write against the trace
(an `ExportRet` against its task's next line, as the exports proxy sees a return when it is
scheduled). It answers a call at once if the trace has its `Ret` next, and parks it
otherwise. At each turn end it applies Rule 2: it completes the parked call the trace
delivers next, or gives `next-export` its export. If the guest is idle and the trace's next
line is no export, it ends `next-export`, and `finish` reports the line no run reached.

`proxy-component instrument -m record|replay` takes every guest through this runtime: a P2
guest is one the rewriter finds no sites in, and calls no hook. It composes the rewritten guest
with two generated proxies and the recorder:
- The **imports proxy** links the runtime
  ([`abi_proxy::component`](../crates/abi-proxy/src/component.rs)), whose sources the CLI
  embeds. It exports `proxy:abi/hooks`, and for the exports proxy
  `proxy:recorder/export-record` in a record or `proxy:recorder/export-replay` in a replay
  ([`recorder.wit`](../assets/recorder.wit)). It embeds the site list as a constant table, and
  forwards the guest's imports, `async` or not. A hook that completed a parked call yields
  until that call has returned to the guest (S1), so a poll right after it sees the result.
  That is why the runtime is in the imports proxy: a yield runs only its own instance's work,
  so the hooks and the forwarding code that parks the guest's calls must share one.
- The **exports proxy** reports each export call, result and host drop through
  `export-record` in a record. In a replay its `proxy:recorder/start.start`, async in every
  mode, takes each export from `export-replay.next-export`, calls it in a task of its own,
  checks its result against `export-replay.export-ret`, and calls `finish` once all have
  returned.
- The **recorder** ([`components/recorder`](../components/recorder/src/lib.rs)) holds what
  has no such constraint: the trace and Γ. In a record the runtime writes typed lines to it
  (`proxy:recorder/record`), which it prints to stdout. In a replay (`proxy:recorder/replay`)
  it reads the trace from stdin and keeps the cursor
  ([`trace::Cursor`](../crates/trace/src/lib.rs)): it checks each line, and tells the
  runtime the trace's next line and, at a turn end, Rule 2's step. The lines' types
  (`proxy:recorder/types`) and Γ's (`proxy:util/gamma-types`) are no one's export, as an
  exported interface's types are always generated: the components share the composition's
  imports of them, which the host meets with nothing. Every binding takes them from the
  `trace` and `gamma` crates, which generate them (wit-bindgen's `with`), so nothing converts
  between them.

`make test-p3` runs [`tests/fixtures/p3`](../tests/fixtures/p3) on the Wasmtime CLI: a guest
with five overlapping exports over one async import, between a host and a driver written in
WAT. It covers results at once and pending, a poll miss and a poll hit, waits, callbacks with
and without an event, and a blocking synchronous call. The trace replays with no host, and a
trace with other arguments, other results or a line too many fails with the line that
differs. The runtime's own tests drive the same kinds of guest with a Rust host playing both
proxies, including a call between two instances of the guest.

A composition has one Γ, the recorder's `proxy:util/gamma`, so the runtime's tasks and both
proxies' resource rules share it. Its bindings of every kind share `open`, `attach`, `close`
and `label-of`, over one `kind` (a resource type, task, subtask or thread) and one `id`; the
resource rules (`relate`, `elab`, `take`, `choices`) stay separate. The runtime's calls into
Γ and the trace are synchronous, and S8 shows the exports proxy's never land within a hook.
The imports proxy reports a divergence through `proxy:util/debug`, and aborts.

A lend is to the export call's task, as S8 requires. In a record the exports proxy opens the
task (`open-export`) before it relates the call's arguments; in a replay the trace names it.
Either way the exports proxy sets the task as the scope while it takes the arguments, and
the runtime ends the task's lends at its `ExportRet` (`end-scope`). The lent mocks of a replay
are dropped per task too.

A P3 guest may have resources. In `make test-p3`, overlapping async exports of the fixture take
the host's resource as an own handle or make one, and lend it on to an async import. The
fixture's `lend.trace` replays overlapping exports that the host lends a borrow to: a label
lent to one task is free again once that task has returned, while another task's lend is still
live, and lending it to a second task before the first has returned fails. A record cannot yet
pass a borrow of a host resource to an export, in a P2 guest either: the exports proxy has no
way to lend the guest a wrapped borrow (`ToProxy` for `&` a host resource is `unreachable!()`).

Fuzz and dialog are out of date for every guest: they wrote their sessions through `proxy:recorder/record`, which is
removed, and are out of `make test` until they run on the runtime. With `--use-host-recorder`, the host provides only `proxy:util/debug`, and
`proxy-component run --trace` gives the recorder the trace as stdin.

**3. Streams and futures with identity payloads.** Signature views, the slot side of Γ, typed
observers, deferred capture, `Endpoint`, the arm and publish rules, nested ends.
*Done when* the scalar future test, the stream tests and the nested observer test pass through
the general path, and `instrument_future` is gone.

**4. Converting payloads, cancellation, drops.** The relay, per-label value logs, cancel
outcomes with partial transfers, end and subtask drops, strict Γ checks on slot reuse.
*Done when* `wasi:http` p3 bodies and trailers round-trip, and the blocked-cancel and
resource-race fixtures pass.

**5. Concurrency and modes.** Overlapping exports with identical arguments, sibling threads,
diagnostics for unsupported schedules, the optional yield gate. Move fuzz and dialog onto the
same runtime. Add the stock-Wasmtime tests to `make test` and CI.

S1 and S4 gated step 2, and both pass. S2, S3 and S5 gated step 3, and all three pass. S6 gates
step 4.
