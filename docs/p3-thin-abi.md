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
                   └──────────────▶ imports proxy  (clock, Γ, mock ends, trace cursor)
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
  call $event)        ;; optional: wait and poll
```

A row of the site table says which steps a site has and how each hook argument is built. An
argument is one of: parameter *i*, the result, a constant, or the current thread index. That is
the entire code generator. It has no branch on the operation.

One detail removes the memory accesses the current adapters have: `waitable-set.wait` and
`poll` write two words at `ptr`, the event's payload. The hook takes
`payload: list<tuple<u32, u32>>` and the adapter passes `(ptr, 1)`. The runtime lifts it.

### Hook interface

```wit
package proxy:abi;

interface hooks {
  /// `site` indexes the plan. `thread` is `thread.index` in the calling instance.
  before: func(site: u32, thread: u32, a: u32, b: u32, c: u32);
  after:  func(site: u32, thread: u32, a: u32, b: u32, c: u32, %result: u64);
  /// After wait and poll. Callback entry has its event in core parameters and uses `before`.
  event:  func(site: u32, thread: u32, set: u32, code: u32, payload: list<tuple<u32, u32>>);
}
```

No hooked built-in has more than three `i32` operands, so two scalar functions cover them all.
The proxy looks the site up in the plan to know what the operands mean. The plan is data shared
by the rewriter and by codegen, which embeds it in the proxy as a constant table. No hook
steers the adapter: the guest's memory is never read for a value, and a stream's or future's
items are not captured from guest memory either, as the relay sees them (see
[Recording](#recording)).

### Sites

| Site | Hooks | Why |
| --- | --- | --- |
| Lift entry, callback | before, after | Turn start. The returned `EXIT` / `YIELD` / `WAIT` code is the turn's end. |
| `waitable-set.wait`, `poll` | before, event | The delivery points. |
| `thread.yield`, `suspend`, `*-then-resume`, `*-then-promote` | before, after | Turn end and turn start. |
| `thread.new-indirect` | trampoline | Sees a thread's first and last instruction, even if it calls nothing. |
| `canon lower`, async | after | Binds the subtask slot. |
| `canon lower`, sync, of an `async` function | before, after | The call can suspend the caller: a turn boundary. |
| `{stream,future}.{read,write}` and `cancel-*` | before, after | What the guest's own copy returned depends on what the host's end had done by then. A sync one also blocks the caller: a turn boundary. |
| `subtask.cancel` | before, after | Its result is nondeterministic. |

**Not hooked:** `{stream,future}.new`, their drops and
`forward`, `waitable-set.new` / `drop`,
`waitable.join`, `thread.resume-later`, `thread.index`, `backpressure.*`, `context.*`,
`resource.*`, `error-context.*`, `task.cancel`, `subtask.drop`, and sync lowerings of plain
synchronous functions. These are either deterministic guest actions that replay never has to answer, or
already visible to the WIT proxies: the other end of every stream and future the guest shares
with the outside is a relay's (see [Recording](#recording)), which sees its creation where an
end crosses, and its drop as `DROPPED`. A guest's handle for an end appears only in an event's
payload, which names it as it is until the guest can name its pair (see
[Pair identity](#pair-identity)). A subtask's handle is free in Γ once the subtask ends, at its
delivery or its cancel's result, and the guest can drop it only after that, so its drop has
nothing to retire.

Dropping the set hooks is safe because replay never needs set membership. It means to make at
most one event pending, the one the trace delivers next, and checks the source of what the guest
then receives. Mock ends can make two pending at one wait (see [Limits](#limits)).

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
- **Γ**, one map from labels to bindings of one shape: τ, one location, and the task the
  binding belongs to. The location is where the thing is in the run, is attached where it
  becomes visible, and is one of:
  - `ProxyHandle`, for a resource: the proxy's number for it.
  - `GuestHandle`, for a subtask: its index in the guest instance's handle table.
  - `Thread`, for a task (its implicit thread) or a thread: its index in the guest instance's
    thread table. Tasks, subtasks and threads are the guest's own objects.
    The proxies have their own objects for the same calls, numbered in their own tables, and
    nothing relates the two numberings. None is needed. A `Call` is the current turn's, a
    thread is in one call at a time, and the lowering's `after` attaches the handle to its
    thread's open call. The forwarding code keeps the label for the result.
  - `Pair`, for a stream or future (the guest's, never a relay's own): where each of its two
    ends is now, in the guest at a handle, in the same table as a subtask's, or out of it,
    until dropped. A guest-made stream has both in the guest until one end leaves; one the
    guest got has one. It is the only location that moves while bound: the guest's handle for
    an end changes whenever the end leaves or arrives, and the proxy's is renumbered whenever
    the end moves between tables, so the label is its only stable name. Γ keeps the guest's
    handles only; the relay or the mock end that holds the proxy's end keeps the label;
- **relays** (record): one per end the guest shares with the outside, a cooperative thread of
  the imports proxy (see [Recording](#recording));
- **mock ends** (replay): the host's end of every stream and future the guest shares, by
  label, for both proxies (see [Replay](#replay));
- **parked calls** (replay): async imports the trace says are still pending.

### Pair identity

The proxies see a stream as a handle in *their* tables. The guest names the same end by its
own handle, in the guest instance's table: the `i32` its core code passes to `stream.read`,
and the one a wait's event reports. Nothing outside the guest sees that number, and it changes
whenever the end moves. No hook sees an end cross, so Γ can't learn the number where it does.

The design assumes a canonical built-in that the Component Model doesn't have yet, a **pair
identity**: `stream.pair-id` / `future.pair-id`, `[i: i32] -> [i64]`, the same value from both
ends of a pair, wherever each end is (an issue proposes it to the spec). The guest's end and
the relay's are one pair, so with it:

- the adapter of a wait or poll asks for the identity of the end its event names, and the
  runtime finds the relay's label by it;
- the relay asks for the identity of the end it has, where the end crosses;
- an end that comes back to the proxy is found to be the other end of one of its own relays: a
  loopback, which it splices with `forward` instead of relaying it again (see
  [Limits](#limits)).

So no view of a signature, no capture of a result area, and no hook on `stream.new`, a drop or
`forward` is needed: an identity is asked for where a handle is used, and never goes stale.

Until the built-in exists, the trace names the guest's end by its handle as it is,
`@instance:handle`, and Γ keeps no handle for an end: it knows only whether each end is in the
guest or out of it. The guest's handle numbers are deterministic for the same guest operations,
so a replay can compare them as they are. What the trace lacks is the link between the guest's
lines on a handle and the relay's lines on a label. Once the built-in exists, `@instance:handle`
becomes the label, and nothing else in the trace changes.

**Clean-up once the built-in exists.** Two stopgaps of the DAG trace (see
[The trace as a DAG](#the-trace-as-a-dag)) go with it:
- **Γ's `ends-in-guest`.** A guest's line on an end names that end's one label, from its
  pair's identity, so the runtime no longer lists every end of the kind and direction that is
  in the guest. `with` is then that label, which the event's `end` already is, so `with` on
  stream and future lines goes too.
- **`with` from the trace.** A replay can't recompute `with`: Γ learns of the guest's drop of
  an end only when a relay or mock sees it `DROPPED`, at the host's time, and where the replay
  moves host lines (step 6d) Γ would answer otherwise than in the record. So a replay takes
  `with` from the trace and doesn't check it. With the label read from the handle at the line,
  no Γ state is involved, and a replay checks the end like any value. Until then, hooking the
  guest's drops of its ends only makes `with` finer.
- **A label is bound at the first line that needs it**, not at the crossing. A guest can write an
  end before it crosses, as `/wait` does its trailers. The built-in's hook asks for the pair's
  identity, and the runtime binds a label to an identity it has not seen: a fresh one in a record,
  the trace's in a replay. When the end crosses, the relay or mock asks for the same identity and
  gets that label. A pair that never leaves the guest gets a label too, which no host line names.
- **Todo: retire the guest's end when the guest sees it end.** Γ keeps an end "in the guest"
  after the guest is done with it, when the relay's or mock's end was gone first and so never
  sees the guest's drop. Retiring it at the relay's drop is wrong: the guest still holds its
  end, and its next read sees `DROPPED` because of the host's drop, which is an edge. The point
  is the guest's terminal observation, after which the canonical ABI lets it only drop the end:
  a stream copy that ends `DROPPED`, or any completed copy of a future, in a `WaitableSetWait`, `WaitableSetPoll` or `Callback` or a copy
  that completes at once. That is a guest line, so record and replay agree. With the pair's
  identity the runtime knows which label it is and retires that end. Until then it would know
  only when one candidate is left (for a `DROPPED`, those whose host end is gone; for a future,
  those whose host operation completed), so it is not built. It would take, e.g., the
  trailers futures of earlier requests out of `/random`'s `with`.

### Traits

| Trait | Status | Role |
| --- | --- | --- |
| `ToValue`, `ValueTyped` | existing | A value's WAVE in the trace, and its type for parsing one. |
| `Relate` (Synth, Check, Elab) | existing | Labels for every value that crosses, including a stream's items. An end's leaf is its relay's label. Elab (`Relate::elab`) makes a value the host sends from the trace's: a resource by Γ's rule, an end as a mock end's. |
| `ToProxy` | existing | Record forwarding. For a stream or future end, it starts the relay thread (see [Recording](#recording)), recursively for ends in the items. |
| `MockEnd` | new, one generic impl per kind | Replay's host end of a stream or future: does the trace's `HostWrite`, `HostRead`, `HostDone`, `HostReadableDrop` and `HostWritableDrop`. |

`MockEnd` is the runtime's trait (`abi_proxy::MockEnd`), implemented once per kind, in
[`assets/mock_stream.rs`](../assets/mock_stream.rs) and
[`assets/mock_future.rs`](../assets/mock_future.rs), over wit-bindgen's `StreamVtable<T>` /
`FutureVtable<T>` raw intrinsics plus `Relate`. What it shares with a record's relays is in
[`assets/copy.rs`](../assets/copy.rs). It must not use wit-bindgen's `async` read and write, which need a task to await in. A `HostWrite` or `HostRead` line starts
an operation. If it blocks, its `HostDone` line polls a private waitable set (spike S5).
For a recorded `Cancelled` result, the mock cancels a still-blocked read or write synchronously.
It leaves the set for the cancel and rejoins for the next operation. Replay checks the actual
result, count and items even if the copy completed before cancellation.

An idle future writer can receive a reader drop without ever starting a write.
On `HostWritableDrop`, the mock polls its private set for that notification.
Taking it puts the writer in `DONE` and retires the reader in Γ. This needs no
`HostWrite` or `HostDone` line. Closing an unwritten future with a live reader
still traps.

An end's Elab makes a mock: `Relate` is the proxy's own trait, with an impl for every shape
of value, so `impl<T: StreamPayload> Relate for StreamReader<T>` has the payload's vtable at
hand. (wasm-wave's `ToRust` couldn't: neither it nor `StreamReader` is the proxy's, and its
impls for containers are wasm-wave's. The proxies don't use it.)

### Recording

Nothing is controlled. Hooks and relays only append observations.

- **Calls.** The WIT proxy records arguments and results as on `main`. An async import is
  forwarded by an async export of the proxy. The `after` hook of the guest's lowering records
  whether the guest saw `RETURNED` or `STARTED` and binds the subtask slot.
- **Events.** `event` and callback `before` write each event the guest gets in the line of
  the built-in that delivered it, `WaitableSetWait`, `WaitableSetPoll` or `Callback`: its source and the event, by its code. A subtask's source is its label and its event
  carries the result. A stream or future end's source is the guest's handle,
  `@instance:handle` until the guest can name its pair (see [Pair identity](#pair-identity)),
  and its event the count copied, for a stream, and how the copy ended.
- **Streams and futures** are relayed, whatever their payload. The guest's end of every stream
  or future it shares with the outside has a relay at its other end, which the proxy the end
  crosses spawns (`ToProxy`):
  - It moves items between the guest and the host: it reads from one side, converts each item
    with `ToProxy`, relates it, and writes it to the other. So a payload with a resource inside
    (e.g. `future<result<option<trailers>>>`, whose `trailers` the guest and the host type
    differently) takes the same path as `stream<u8>`, and an end inside an item gets a relay of
    its own, which covers `stream<stream<u8>>`.
  - It writes a line when it starts an operation on the guest's side: a write of some items,
    a read of some capacity, a drop, and one when the operation completes. It reads from the
    host with a large buffer and reads again only once its write to the guest has completed, so
    it keeps the host's chunks and holds at most one.
  - It binds the stream or future the guest is a party to where an end crosses, with the end
    the guest has in the guest, and retires the guest's end when it sees it `DROPPED`.
    `Relate` and `ToProxy` both see the end, in either order (the forwarding code relates an
    argument after converting it, and a result before); whichever is first binds the label, and
    the other takes it, by the proxy's handle.
  - Its transfers mirror the guest's: exactly one side blocks, and both see the same count
    (S9). One case adds up: an operation left pending serves several of the other side's
    before its owner runs again, and its count is their sum (S10). So the relay's lines and the
    guest's hooks together say what each of the guest's operations returned. The guest's
    copies are hooked anyway, for the trace's order (see
    [The trace as a DAG](#the-trace-as-a-dag)).
  - It runs only while the guest is suspended (S10), so each of its lines falls at a turn
    boundary.

  A relay is a **cooperative thread** of the proxy ([`assets/relay.rs`](../assets/relay.rs)).
  `ToProxy` creates it with
  `thread.new-indirect`, makes it ready with `thread.resume-later`, and returns; the thread
  outlives the call that created it, sync or async (S10). It moves items with the raw vtable
  operations that `MockEnd` uses, and blocks in `waitable-set.wait` on a set of its own two
  ends. It needs no task of wit-bindgen's and no pump. All threads of the proxy share one
  shadow stack, so a relay thread blocks with nothing of its own on it: its state is on the
  heap, and each step of its work is a function that returns before the thread waits (S10).
  wit-bindgen 0.64 has no thread API, so the proxy declares `thread.new-indirect`,
  `thread.resume-later` and the waitable-set built-ins from `$root` itself and exports its
  funcref table for the start function (S10). Once wit-bindgen's thread API is ready, relays
  use it instead and these declarations go.
  Every relay is the imports proxy's, where the runtime is. The exports proxy hands over each
  end in export arguments and results through `proxy:conversion`, which has two functions for
  each stream or future type of the guest's exports, numbered by kind:
  `relay-stream-in-N: func(label: option<string>, end: stream<P>) -> tuple<stream<P'>, string>`
  relays the host's end of an argument's stream, and returns the end to give the guest, and
  `relay-stream-out-N` the guest's of a result's, the other way. `P` is the payload as the host
  sees it, `P'` as the guest does, with each resource's `host-` and `wrapped-` names. The label is
  the one `Relate` gave the end, if it related the end first (a result's), and else a new one,
  which the function returns for `Relate`. A payload of a type of the guest's own exports is not
  supported yet: the imports proxy has none of those types. A replay's mock ends are all the
  imports proxy's too (see [Replay](#replay)).

### Replay

The imports proxy owns the peer of every end, a `MockEnd` in place of the record's relay,
and answers every call. One rule places results, Rule 2 (the hook design's Rule 1, arming the
peer for an operation that completes at once, is now a case of it):

**Rule 2: publish at the end of a turn.** In the `before` hook of a wait, poll, yield, suspend, or in
the `after` hook of an entry or callback return, look at the next lines of the trace:
- A call's delivery: complete exactly that call now.
- A relay's operation (a write of the recorded items, a read of the recorded capacity, a
  completion, a drop): do it on the end's `MockEnd` now, as the record's relay did at this
  boundary, and go on to the next line.
- Another thread's turn: publish nothing. That thread's turn end will publish.

Since relays ran only at these points (S10), the guest finds each end in the state it found the
relay's in the record: an operation the record had pending is pending, so the guest's own
operation completes at once or blocks as it did, with the same count. A `HostDone` falls where
the relay saw the completion, after the guest's operation that made it, so the mock's operation
has completed when Rule 2 reaches the line, which checks it: the count of a write, the items of
a read. A pending operation that several of the guest's served completes once, with their sum,
as the relay's did.

A host outside the proxy can take a writer's completion as soon as a guest read
copies data. If the guest drops its reader in the same turn, Wasmtime changes an
uncollected `Completed(n)` to `Dropped(n)`. After an immediate stream read, replay
therefore polls a writer whose next line on the object's chain is a completed
`HostDone`. The mock keeps the actual result for the usual check at `HostDone`.
A guest line in between on that chain (via `with`) leaves the write pending so
another read can still take bytes from its buffer.

Rule 2 reproduces the sibling example of the current design without set filtering: the wait
publishes nothing, the sibling runs, and the sibling's exit publishes B.

**Pending async imports** need a subtask the guest can wait on, and resolving it takes a
`task.return` from the proxy task that owns it. That task parks. The hook that publishes wakes
it and loops on `thread.yield` until it has returned. The parked task returns its value and
exits, and the hook's thread resumes before the hook's caller. The guest's event
is pending when the hook returns, which a `poll` requires. Spike S1 confirms this on
Wasmtime 51 for both callback-lifted and stackful parked tasks.

**Exports.** The exports proxy's `start` keeps `main`'s loop: take the next export entry,
call the export, check its result. The one change is that `replay-export` becomes
`next-export: async func() -> option<export-event>`, served by the imports proxy. It is a
parked call like any other, released by the hook that finds an export entry next in the trace.
The task's label is bound by the guest's entry hook, which fires as soon as the driver calls,
so no id is passed between the proxies. The ends in export arguments and results are mock
ends of the imports proxy too, through `proxy:conversion`, which has two functions for each
stream or future type of the guest's exports, numbered by kind:
`get-mock-stream-N: func(label: string) -> stream<P>` makes a mock and gives the exports proxy
the guest's end, for its Elab of an argument's end, and
`send-mock-stream-N: func(label: string, end: stream<P>)` makes a mock of a result's end, for
its `Relate`.

**Checks.** Every hook compares the guest's actual operation and outcome with the cursor
before the guest continues. A mismatch reports the turn, thread, operation, expected and
actual values. A built-in that may block has its line written when it returns, so its
`before` hook also checks that the thread's next line (`next-of` its side) is that built-in's:
a wait, a yield, a copy or cancel, and the callback after a `CallbackCode` of `Wait` or
`Yield`. Otherwise a trace that has the thread do something else never lets the built-in
return, and the replay hangs instead of failing. Other threads' lines may come first, as
they run while this one blocks.

**Fuzz and dialog** use the same rule with chosen values instead of a trace. It becomes a
choice among the guest's pending operations, which gives schedule exploration.

## Trace format

JSON Lines, one observation per line, in guest observation order. The format is new; it does
not stay compatible with `main`'s. It is the only format of the `trace` crate, which the runtime
writes for every guest, a P2 guest's too: a synchronous export is a task, and each of its import
calls a subtask. A drop by the guest is `GuestDrop`, in its task. A drop by the host of a
guest resource is `HostDrop`, which opens a task of its own, as an `Export` does: the guest's
destructor runs in it, and its lines, e.g. the calls the destructor makes, are that task's. The
task ends when the drop returns.

A line's `side` is `host(object) | guest(task)`:

- **`Host`**, the host's line, names its object: the host's end of a stream or future, for
  `HostWrite`, `HostRead`, `HostDone`, `HostReadableDrop` and `HostWritableDrop`, or the task whose `ExportRet`
  the host saw. `{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}`.
- **`Guest`**, the guest's line, names the thread it runs on: its task's label for the
  task's implicit thread, `{"side":{"Guest":"#task-1"},"ThreadYield":null}`, or a spawned
  thread's, `#thread-N`, which runs in the task that spawned it. That includes the host's
  `Export` and its `HostDrop` of a resource, which start guest code in a new task.

  A task's label doubles as its implicit thread's, as Γ's does: a guest thread index is held
  by a task or by a spawned thread, never both. A line on a spawned thread so doesn't name its
  task. The runtime doesn't hook `thread.new-indirect` yet; once it does, that built-in's line,
  in the spawning task, binds the thread to it.

The events keep their `Host` prefix: the guest has `Read`, `Write` and `GuestDrop` of its own,
with other payloads.

The line types are `proxy:recorder/types`'s, which the `trace` crate generates with wit-bindgen
and serde; only `Line` is written by hand, to keep the event's key at the top level. So a case
without a payload is `null` (`"ThreadYield":null`), a case with one value is that value
(`"HostDrop":"#x-1"`), and a field with no value is `null`
(`"ret":null`), which a trace may also leave out.

A record gives each line its times, in nanoseconds on one monotonic clock:

```jsonl
{"side":{"Guest":"#task-1"},"Callback":{"source":"#subtask-2","event":{"Subtask":{"ret":"3"}}},"at":1480542,"overhead":5125,"called_at":1336500,"returned_at":1367208}
```

- **`at`**, on every line, is when the recorder wrote it.
- **`overhead`**, on every line, is how much of the time since the line before was the recorder's
  own work: the rest of that line's writing, and the hooks, the bookkeeping and the conversion of
  values up to this line's `at`. Where the guest ran or was in a call of the host, it had to wait
  for the recorder, and the time without it is the difference of the two `at`s less `overhead`.
  Where it waited for a timer or the network, those went on meanwhile, so there is nothing to take
  off. Not counted are the code the rewriter adds to the guest, the calls between the
  components, and the relays' copying.
- **`called_at`** and **`returned_at`** are when the imports proxy called the host and when the
  host returned. They are on a line that gives the guest the result of an import only if other
  lines may come between the call and it: that of a wait, a poll, a callback or a cancel, or the
  `Ret` of a synchronous call of an async import, which may block. No line is written when the host returns, since the guest sees
  nothing then. The host took `returned_at` − `called_at`, and the guest got the result
  `at` − `returned_at` later. Any other `Ret` needs neither: the host took the time from the
  `Call`'s `at` to the `Ret`'s, less the `overhead`.

A replay ignores the times, and a trace by hand leaves them out. The `at` of a host's line on a
stream or future is the relay's time, not that of the host behind it.

Two kinds of label name Component Model objects:

| Label | Component Model object | Bound at | Consumed at |
| --- | --- | --- | --- |
| `task` field, `#task-N` | The guest's **task**, created by `canon lift` for one export call | `Export` | Its exit, or cancellation. An async task may run on after `ExportRet`. |
| `subtask` field, `#subtask-N` | The **subtask** of one import call, the caller's side of it | `Call` | `Ret`, or the `WaitableSetWait`, `WaitableSetPoll` or `Callback` of its event |
| `#stream-N`, `#future-N` | A **stream** or **future** the guest shares with the outside: the guest's ends and the relay's | The line where an end first crosses | The drop of its last end |

A `Call` line's `task` is the subtask's supertask, the relation the spec fixes when an import
is called. So the trace records the async call stack and needs no parent field. When the
callee is another component, its own task is the callee's business and is not in this trace.
A call between two instances of the guest is a `Call` with no method, written at the callee's
entry, so before the callee's lines. The callee's task has no `Export`, and its results reach
no proxy, so its `Ret` or its event has none.

- **Every guest line names the thread it runs on**: its task's label for the task's implicit
  thread, or `#thread-N` for a spawned one.
- **Labels are Γ's**, bound and consumed like a resource's, and can be rebound after. They are
  not the runtime's handle indices, which the guest and the proxies number differently.
- **Every import call gets a subtask label, even one that returns at once.** The spec creates
  a subtask for every import call; only a guest handle is skipped when it returns at once. The
  result cites the label wherever it appears. `Ret` is a result the guest got at the call site.
  One it got from a wait, a poll or a callback is that built-in's line with a `Subtask` event.
- **An end names its own operation.** An end has at most one read or write in flight, so the
  guest's stream or future event, in the line of the built-in that delivered it, cites the end,
  with the event code
  (`StreamRead`, `StreamWrite`, `FutureRead` or `FutureWrite`), a stream's count and the copy
  result (`Completed`, `Dropped` if the other end is gone, or
  `Cancelled`). Until the guest can name the end's pair, it cites the guest's handle,
  `@instance:handle` (see [Pair identity](#pair-identity)).
- **The host's side of a stream or future names no task.** The object is the pair.
  `HostWrite` offers a WAVE list of items and `HostRead` requests a capacity. `HostDone`
  gives the count and copy result. A read also includes the items as a WAVE list,
  even when empty. A write has `items: null`. A host that cancels a blocked copy records
  `Cancelled` on this same line. The end is available for another operation.
  `HostReadableDrop` closes the reader and `HostWritableDrop` closes the writer.
  Both have a null payload. The distinction matters when the guest returns a reader
  to the host that holds its writer. Both ends share one object chain.
  In the proxy, the relay records its end's actions and the mock replays them as
  Rule 2 reaches them.
- **Each built-in the guest calls is one line, named after it, with what it returned**,
  written when it returns:
  - `WaitableSetWait`: `waitable-set.wait` returned this event (a `ready`: its source and
    event).
  - `WaitableSetPoll`: `waitable-set.poll` returned this event, or `null` if nothing was
    pending yet; it doesn't block.
  - `ThreadYield`: `thread.yield`, or another built-in that yields and comes back, returned.
  - `Read`, `Write`, `CancelRead` and `CancelWrite`: a stream's or a future's, which the
    copy's `len` tells apart (see below).

  So are the two halves of `canon lift`'s callback protocol, by the spec's names:
  - `CallbackCode`: an async lift's core function, or its callback, returned this callback
    code, `Exit`, `Yield` or `Wait`. `Exit` ends the task.
  - `Callback`: the runtime called the task's callback with this event, or `null` after a
    `Yield`, which is how a callback-lifted task resumes.

  A built-in that blocks ends the turn when it is called, and the lines of whoever ran
  meanwhile come before its own: in a cooperative store, another line in between is what says
  the guest was suspended. So a stackful task's wait is one `WaitableSetWait` line, and a
  callback-lifted task's is its `CallbackCode` of `Wait` and, later, its `Callback`.
- **The guest's own copy is a line**: `Read` or `Write` of its end, `@instance:handle`, with a
  stream's length and what it returned, as the built-in does: `"Blocked"` for BLOCKED, whose outcome a later `WaitableSetWait`,
  `WaitableSetPoll` or `Callback` gives, and else `Copied` with the count and how it ended. `CancelRead` and `CancelWrite` are its cancels.
  A replay checks them, as it checks every guest line.

```jsonl
{"side":{"Guest":"#task-1"},"Export":{"method":"wasi:http/handler.handle","args":["#request-1"]}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-1","method":"wasi:clocks/monotonic-clock.wait-for","args":["250000000"]}}
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-2","method":"wasi:http/types/request.consume-body","args":["#request-1","#future-1"]}}
{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-2","ret":"(#stream-1, #future-2)"}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#task-2"},"Export":{"method":"wasi:http/handler.handle","args":["#request-2"]}}
{"side":{"Guest":"#task-2"},"CallbackCode":"Wait"}
{"side":{"Host":"#stream-1"},"HostWrite":{"items":"[104, 105]"}}
{"side":{"Host":"#stream-1"},"HostDone":{"count":2,"items":null,"result":"Completed"}}
{"side":{"Guest":"#task-1"},"Callback":{"source":"@0:3","event":{"StreamRead":{"count":2,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"WaitableSetPoll":null}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#task-1"},"Callback":{"source":"#subtask-1","event":{"Subtask":{"ret":"()"}}}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Exit"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"ok(#response-1)"}}
```

A turn is a maximal run of lines with the same task and thread. `Export`, `Callback`, a
`WaitableSetWait` or a `ThreadYield` (each written when the guest runs again) and a thread's `Start` begin one. The host's lines on streams fall between turns.

The task of a hook comes from the current thread index, bound to the task's label at entry.
Every hooked definition reads it through `thread.index`, which belongs to the threads feature.
Stock Wasmtime leaves that off (spike S7), so hosts of an instrumented guest must enable
`component-model-threading`, e.g. `wasmtime serve -W component-model-threading`. Our embedding
and the Makefile's `wasmtime` do.

## The trace as a DAG

**Proposed, not built.** The file above is one linearization of a partial order. Hooks are
synchronous and the store is cooperative, so the file order is the order things happened in, but
part of it is accident: where a relay happened to run between two turns, or when the exports
proxy was next scheduled. A replay that follows the file line by line reproduces the accidents
too. With relays replaced by mock ends it then has two events pending at one wait where one
would do, and leaves the pick to the runtime (see [Limits](#limits)).

### Format

The file stays JSON Lines, with today's lines, and no ids and no edge lists. Three things are
added: a host's line names its object in its `side`, the guest's own reads, writes and cancels are
lines, and a line that depends on a stream or future says so in `with`.

```jsonl
{"side":{"Guest":"#task-1"},"with":["#stream-1"],"Write":{"end":"@0:5","len":33,"result":"Blocked"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Guest":"#task-1"},"with":["#stream-1"],"WaitableSetWait":{"source":"@0:5","event":{"StreamWrite":{"count":33,"result":"Completed"}}}}
```

- **`Guest`**: a line in the guest's chain, with the thread it runs on: its task's, for the
  implicit one.
- **`Host`**: a line of the host's, with the one object it acts on: its end of a stream or
  future (`HostWrite`, `HostRead`, `HostDone`, `HostReadableDrop`, `HostWritableDrop`), or the export call whose return it
  saw (`ExportRet`). The event no longer repeats the object: `end` is gone from it.
- **`with`**: the streams and futures the line depends on. Only a line with `with` is a join.

A `Host` line is the host's, and a `Guest` line is in the guest's chain. That is the whole
test, and it replaces the cursor's rules for single events.

So the dependencies of a line can be read off it, and the code that orders lines never looks
at an event:

1. The guest's lines are one chain, in file order. Turns of one instance share memory no hook
   sees, so their order is input, not accident. (One chain per instance, once a line says
   which.)
2. The host's lines on one object are one chain, in file order.
3. A line is also in the chain of every stream and future in its `with`.

Nothing else is ordered. The DAG is each line's immediate predecessors: the last earlier line
of its own chain, and of each chain in its `with`. The partial order is the transitive closure.
A recorder writes the lines as they happen, which is one topological order; a person writes any
topological order, and need not decide where an independent host line falls.

Only the lines where the guest's end meets the host's have a `with`:

| Line | Hook | What the guest saw |
| --- | --- | --- |
| `Read`, `Write` (new) | `after` of `{stream,future}.{read,write}`, async or sync | BLOCKED (`"result":"Blocked"`, and a `WaitableSetWait`, `WaitableSetPoll` or `Callback` delivers it later), or the count and how the copy ended |
| `CancelRead`, `CancelWrite` (new) | `after` of `cancel-read` and `cancel-write` | Whether the copy had completed |
| `WaitableSetWait`, `WaitableSetPoll` or `Callback` of a stream or future event | as today | The count and how the copy ended |

A poll is one line, `WaitableSetPoll`, with the event it returned, or `null`. The old `Poll` line named a
hit's source, which the `Ready` after it repeated, only so that the cursor could look one line
ahead for what to complete before the poll. Now the poll's `before` hook finds the
`WaitableSetPoll` as the guest's next line, as a wait's finds its `WaitableSetWait`.

`"WaitableSetPoll":null` is the one line that says what had *not* happened yet: no event of the set was
pending. It has no `with`, since no hook sees which ends are in the set (`waitable.join` is not
hooked). The replay below keeps it anyway, because it does a host line only once the guest's
next line follows from it, never early, so it never makes an event pending before a poll that
found none. A replay that ran the host's lines in another linearization would need the set's
ends in the poll's `with`, and so a hook on `waitable.join`.

These are what make the order **sound**: each is something the guest saw that depends on what
the host's end had done by then. Without the new lines a turn that reads at once or cancels
looks independent of the host's lines on that end. The hooks are rows in the site table, with
the same adapter: the handle in, the result code out, no memory read. A replay needs `before`
too, to do the host's lines the operation depends on first. The items still come from the
relay.

`with` holds labels, and the guest names its end by a handle. Until the guest can name an end's
pair (see [Pair identity](#pair-identity)), the runtime writes every stream or future the
handle could be: those of the operation's kind whose end of that direction is in the guest,
which Γ knows (`end-pair`). The handle stays in the event, as a value the replay checks. Extra
labels are extra edges, so this is sound, and exact unless the guest holds two ends of one kind
and direction at once, as two overlapping requests that each write a body do. A replay takes
`with` from the trace and doesn't check it, as it doesn't the times: Γ learns of the guest's drop
of an end at the host's time, which a replay may place elsewhere, so Γ could answer otherwise.
A hand-written trace may name the one end it means.

As built, Γ also keeps ends the guest has dropped: it learns of the guest's drop only from a
relay that sees it `DROPPED`, and a relay whose own end is gone first sees nothing. A stream the
host dropped, or a future the relay read and dropped, stays "in the guest" for the rest of the
run, so `with` grows with every such end: `/random` in `make test-http` has the trailers futures
of the requests before it. Still sound, but coarse. Hooking the guest's drops of its ends
(`{stream,future}.drop-{readable,writable}`, a `before` row each) would retire them where the
dropped handle can be one end only. Both this and the ambiguity go with pair identities (see
[Pair identity](#pair-identity), "Clean-up once the built-in exists").

What is deliberately no edge:

- **A subtask.** Its `Call` and its `Ret` or event are both the guest's, so the chain orders
  them. `subtask` and `source` stay in the event.
- **A resource, and a guest's line that hands over a stream or future.** A label must be
  bound before it is used, which Γ checks as the replay runs. A `Call`, a `Ret` or an `Export`
  is in the guest's chain, so the host's lines on an end it hands over come after it anyway.
  `Export`'s rule stays `Cursor`'s.

  The one hand-over that is an edge is an `ExportRet` that gives the host an end:
  `{"side":{"Host":"#task-5"},"with":["#stream-5"],"ExportRet":{"ret":"#stream-5"}}`. It is
  no guest line, so without its `with` the host's lines on the end would follow nothing of the
  return, and a guest that writes the stream after returning would have the replay read it
  from a mock that the exports proxy makes only when it checks the result. The record's
  exports proxy converts the result before it reports the return, so the relays the
  conversion starts give the runtime the ends (`handed`). A replay's exports proxy gets the
  trace's result with the call (`export-call.expected-ret`), checks the guest's against it, which makes
  the mocks, and only then reports the return (`export-ret`), when the host's lines on them may
  run.
- **The guest's drop of an end.** The guest sees nothing by it. It must have cancelled or
  received a copy in flight first, or the drop traps, and those are lines.
- **The host's `HostDrop` of a guest resource** runs the guest's destructor, in a task of
  its own: `{"side":{"Guest":"#task-9"},"HostDrop":"#counter-2"}`, a line of the guest's chain. The host can drop only what an `ExportRet` gave it, so the replay also holds it until
  no `ExportRet` before it is left. That, and that an `Export` may be called before the tasks
  before it return, are the two rules of the exports proxy's lines that stay in code.

The trace is then **complete** for streams and futures: the host's lines hold every value, and
the guest's every outcome, so a replay can place each host line. The order is not the true one
in two places, both harmless. The guest's chain orders turns that may commute, which a replay
never needs to reorder, since the run drives them. And an ambiguous handle adds edges, which
can leave two events pending as today. What the trace still lacks is unrelated to the order
and belongs to step 4: the host cancelling an export.

The end of a trace of `tests/wasi_http_p3.wasm`'s `/wait?ms=250` in this format, with the guest's two writes where
they presumably fell:

```jsonl
{"side":{"Guest":"#task-1"},"Call":{"subtask":"#subtask-7","method":"wasi:http/types/response@0.3.2.new","args":["#fields-1","some(#stream-1)","#future-1"]}}
{"side":{"Guest":"#task-1"},"Ret":{"subtask":"#subtask-7","ret":"(#response-1, #future-2)"}}
{"side":{"Guest":"#task-1"},"with":["#stream-1"],"Write":{"end":"@0:5","len":33,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"with":["#future-1"],"Write":{"end":"@0:7","len":null,"result":"Blocked"}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Yield"}
{"side":{"Host":"#task-1"},"ExportRet":{"ret":"ok(#response-1)"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Host":"#stream-1"},"HostDone":{"count":33,"items":"[97, …]","result":"Completed"}}
{"side":{"Host":"#stream-1"},"HostRead":{"capacity":64}}
{"side":{"Host":"#future-1"},"HostRead":{"capacity":1}}
{"side":{"Host":"#future-1"},"HostDone":{"count":1,"items":"[ok(none)]","result":"Completed"}}
{"side":{"Host":"#future-1"},"HostReadableDrop":null}
{"side":{"Host":"#future-2"},"HostWrite":{"items":"[ok]"}}
{"side":{"Host":"#future-2"},"HostDone":{"count":0,"items":null,"result":"Dropped"}}
{"side":{"Host":"#future-2"},"HostWritableDrop":null}
{"side":{"Guest":"#task-1"},"Callback":null}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Guest":"#task-1"},"with":["#stream-1"],"Callback":{"source":"@0:5","event":{"StreamWrite":{"count":33,"result":"Completed"}}}}
{"side":{"Guest":"#task-1"},"CallbackCode":"Wait"}
{"side":{"Host":"#stream-1"},"HostDone":{"count":0,"items":"[]","result":"Dropped"}}
{"side":{"Host":"#stream-1"},"HostReadableDrop":null}
{"side":{"Guest":"#task-1"},"with":["#future-1"],"Callback":{"source":"@0:7","event":{"FutureWrite":"Completed"}}}
```

One row per chain, and a vertical edge at each `with` (`Code:` is a `CallbackCode`):

```text
guest      Write ─────── Write ─────── Code:Yield ─ Callback ─ Code:Wait ─ Callback ─ Code:Wait ───────────────────────── Callback
               │             │                                                 │                                              │
#stream-1      ●─────────────│── HostRead ─ HostDone ─ HostRead ───────────────● ─ HostDone ─ HostReadableDrop                │
#future-1                    ●── HostRead ─ HostDone ─ HostReadableDrop ──────────────────────────────────────────────────────●
#future-2                        HostWrite ─ HostDone ─ HostWritableDrop
#task-1                          ExportRet
```

The host's three lines on `#future-1` follow the guest's `Write` to it and precede the
`Callback` that delivers it, and are unordered with everything between. The record ran them
before the first `CallbackCode` of `Wait`, so both events were pending there. The same file with them
moved below the `Callback` of `#stream-1` is the same trace, and has one event pending at each
wait.

### Code

The format is chosen for the code it leaves, not for the smallest change. `line` gets `side`
and `with`, `event` gets the guest's copies and cancels, and the site table their rows. What goes:

- **The cursor's rules for single events.** `Cursor` holds the lines, each with its
  predecessors, and never looks at an event. It answers three questions: is this line of the
  run the next one of its chain, and enabled (`check`); what is the guest's next line (`next`);
  which host line before it is not done yet (`pending`). `head`'s skip of `ExportRet`, `push`'s
  case for it, `ready`, the look-ahead after a poll and the `is_end` test of a `HostDrop` by
  Γ's kind all go: each was one event's place in the order, which `side` and `with` now say.
  `next_of` a task becomes the next line of any host's chain.
- **`step` and its five cases**, in `recorder.wit`, the cursor and the runtime. The runtime's
  `publish`, `step`, `host_end`, `host_event` and the start of `next_export` become one loop:
  do each `pending` line on its mock, then act on the guest's next line if the host starts it
  (an `Export` or a resource's `HostDrop` goes to the exports proxy; a `Ret` or a subtask's
  event completes its parked call). Whether the replay has ended is the runtime's own
  question, since it knows whether the guest is idle.
- **`end` in the host's events, and `Poll`.** *Gone* (step 6c), and with them the look-ahead
  after a poll and the `is_end` test, from the linear cursor already.
- **Perhaps the `HostDone` of a write.** The guest's `Read` lines have its count and how it
  ended, and the mock can collect the completion when it starts its next operation. To check
  before removing: a write the guest never reads.

What was weighed and left out, because it adds code or lines and removes none:

- **A subtask in `with`, or the host's return as a line of its own** (`{"side":{"Host":"#subtask-4"},
  "Return":…}`, with `Ret` and the subtask's event carrying no value). It would make completing a call
  one more `pending` line, and drop the result a call keeps until the guest observes it. But a
  replay must still hold a result that arrives before its call parks, and every call would
  take three lines instead of two, in P2 traces too.
- **Labels moved out of the events into `with`** (`subtask`, `source`). The runtime reads them
  back by position, where a typed field says what it is.
- **A `with` on the lines that hand a stream or future over**, hooks on the drop of an end, and
  a way to find a handle's label (polling the relays' sets from the guest's hook).

### Replay

The recorder derives the DAG when it loads the trace. The cursor is the set of lines not yet
consumed, and a line is **enabled** when its predecessors are consumed. `Cursor`'s special
cases are instances of this: an `ExportRet` matched out of order, an `Export` that overlaps
the tasks before it, a `HostDrop` that waits for the line that gave the host its handle.

Nothing is searched, and the run cannot be backtracked:

- **The run drives the guest's lines.** Each hook reports what the guest did, and the replay
  checks it against the guest chain's next line, which is unique.
- **The replay places the host's lines, on demand.** In every hook it does the ancestors of
  the guest's next line that are not done yet, in file order, and nothing else. This is Rule 2
  with "the next lines of the trace" read as "the ancestors of the guest's next line": at a
  wait whose next line is the delivery of one stream's event, the host's lines on that stream and none
  on another; in the `before` hook of a read the trace has complete at once, the `HostWrite`
  it took from. A host line nothing follows runs once the guest is idle.
- **A line the run produces in another order is accepted** if it is enabled: the host's lines
  on different ends, a `HostDone`, an `ExportRet`.

So at most one host-made event is pending when the guest waits, and the runtime has nothing to
pick among them. A pick the host does not make stays (see [Limits](#limits)): a task that
yielded against a new export, a thread made ready by `thread.resume-later`, two events on
streams the guest holds both ends of. These are orders within the guest's chain, which the
replay checks and cannot place. A replay that followed the runtime's pick there would run
another execution, answering by label instead of by position: that is exploration, for fuzz.

What this changes elsewhere:

- **Relays** still lift and convert the items and bind the labels. Their lines no longer carry
  the order, so they need not fall at turn boundaries. A relay's `HostDone` checks the
  copy result and, for reads, what the guest wrote.
- **`waitable.join` stays unhooked.** Which set an end is in is the guest's own deterministic
  state. Only a fuzzer that lists what the runtime could have picked needs it, and
  `thread.resume-later` with it.
- **`task.return` stays unhooked.** A replay's exports proxy gets a result when the guest
  returns it. A hook would only place a divergence at its turn, and tell a fuzzer the earliest
  point the host may use a result.
- **Fuzz** chooses the host's lines instead of reading them, one event at a time, so it
  explores the host's values, orders and timings, and writes a trace this replay reproduces.
  It cannot steer the guest's own picks without the gate or the private set of
  [Limits](#limits).

## Trace viewer

[`trace-viewer/index.html`](../trace-viewer/index.html) draws a trace: open it in a browser and load
a `.jsonl` file. It is one file with no build step. Its first script, `TraceModel`, turns the text
into a model, and the second draws the model. Comments in the first explain each part of the model.

To change it:

- **Keep `TraceModel` free of the DOM.** [`check.js`](../trace-viewer/check.js) runs it in Node
  (`make test-viewer`, in `make test`). It checks what holds for any trace, and cases worked out by
  hand: add one for new behavior. `node trace-viewer/check.js trace-viewer/index.html X.out` also
  checks the trace `X.out`. It doesn't test the drawing: look at the page, in the light and the
  dark theme.
- **Keep it the same as the `trace` crate** in the lines it keeps (`parse`), their predecessors
  (`preds`) and their text (`display`). Both are tested against
  [`crates/trace/samples`](../crates/trace/samples). After a change in the crate, run
  `BLESS=1 cargo test -p trace`, then change the viewer until `make test-viewer` passes. A new event
  needs a line in `shapes.trace`.
- **Show what helps someone debug a guest**, in their words, and only when there is something to
  show. How the model works belongs in comments, not on the page.
- **Don't read more into a time than it says.** The viewer leaves the recorder's `overhead` out, but
  tens of microseconds may still be work that isn't counted. A host's line on a stream or future has
  the relay's time, and the relay runs only while the guest is suspended.
- **`TODO(pair-id)`** marks the code that guesses which end a guest's handle is, to remove once a
  line names it (see [Pair identity](#pair-identity)).

Not handled: a trace of several instances in one file, whose labels clash. Not tested: lines of
`#thread-N`, and traces of thousands of lines, each of which is several SVG elements.

## Limits

- **Several ready continuations.** When a guest turn ends and several things are ready,
  Wasmtime picks what runs next: a guest thread, a task callback, a new export call, or one of
  several events pending in a set. The pick depends on the whole store, and the store differs
  between record and replay: relays against mock ends, and an export that reaches the guest
  through `next-export` and a task of the exports proxy. Replay detects a wrong pick, at the next
  turn start or at the event's source, but doesn't force it. Two cases are known:
  - An export the host called while another guest task was ready, e.g. one that had just
    yielded. The host's call enters the guest at once, a replay's goes through the exports
    proxy first, so the ready task runs before it. `tests/fixtures/p3/driver.wat` calls its
    yielding export last for this reason.
  - Two events pending at one wait that the host did not make, e.g. on two streams the guest
    holds both ends of. Wasmtime 51 picks the waitable of the lowest index in the store's table
    (`WaitableSet::ready` is a `BTreeSet`), neither the guest's handle order nor the order the
    events became pending (S9). Events the host's ends make are not affected: a replay makes
    them pending one at a time (see [The trace as a DAG](#the-trace-as-a-dag)), even where the
    record had two pending at one wait. In a record of `tests/wasi_http_p3.wasm`'s `/random`,
    the body's stream and the trailers' future are both pending at one wait; its replay runs
    the future's host lines only after the stream's event, so that wait has one. An ambiguous
    handle's extra edges can still leave two pending in a replay.

  Fixes, none built:
  - DAG replay, built (see [The trace as a DAG](#the-trace-as-a-dag)): the replay does a host
    line only when the guest's next line follows from it, so at most one host-made event is
    pending at a wait. That is why the second case is only the events the host does not make.
    It does not fix the export case either: the host makes neither ready.
  - Spec: in a deterministic profile, pick by the instance's own handle order, not the
    store's. That fixes pending events and ready threads, not the export case, whose ready set
    differs.
  - Gate: the turn-start hook yields until the trace's turn runs. It needs a loop in the
    adapter, and doesn't fix events: the wait has already returned one.
  - Pending events: have at most one pending, as Rule 2 intends. Either a mock holds back an
    operation until the event before it is delivered, or the wait waits on the trace's
    waitable alone: the wait's adapter for a stackful wait; for a callback, the lift's `after`
    hook swaps the returned set for a private one and the callback's `before` hook joins the
    waitable back.
- **A wait with an event already pending** may still switch threads according to the spec.
  Rule 2 relies on the runtime not doing so when the trace has no intervening turn. Wasmtime 51
  returns at once even with a ready sibling thread and a yielding task (spike S4); another
  runtime that switches is caught at the next turn start.
- **Relays** put a hop between the guest and the host. Every history recorded is one a direct
  connection could produce, and replay reproduces it, but some become less likely: data
  reaches the guest a scheduling step later, so a guest racing a stream against a timer sees
  the stream lose more often. The host sees the relay's reads, not the guest's: its write
  completes when the relay reads, and data the guest then cancels or drops unread is lost in
  the relay, where the host never sees the cancel. Reading with a large buffer and one chunk at
  a time keeps the host's chunks and bounds what the relay holds.
- **Loopbacks.** A guest that passes an end it got from the proxy straight back, as an echo
  server passes a request's trailers to its response, gives the proxy back the readable end
  of one of its own relays. Relaying it again copies within one instance, which the spec
  allows only for numeric payloads: `future<result<option<trailers>, error-code>>` traps.
  The proxy can't tell such an end from another until the guest can name pairs: its handle
  number changed on the way. With [pair identities](#pair-identity), it finds its own relay
  and splices the two pairs with `forward` instead.
- **Trace output** through blocking stdout can still perturb timing. Unchanged.
- **Payloads of the guest's own types.** A stream or future whose payload is a type of the
  guest's exports fails to generate: the imports proxy, which relays and mocks every end, has
  none of those types. A value type could be imported as types only, with an identity
  `ToProxy`. A resource the guest exports can't: only the exports proxy can name and convert it,
  so its ends would need relays there.
- **Fuzz and dialog** have no streams or futures yet: an end in their proxies is rejected.
- **Thread built-ins.** Relays and mocks declare the thread and waitable-set built-ins from
  `$root` until wit-bindgen has a thread API, and keep nothing on the shared shadow stack when
  they wait (see [Recording](#recording)).
- **Scope.** 32-bit memories; opaque handles: the adapters pass every handle as a bare `i32`
  and never resolve what it refers to, so a guest's end is named by its handle until
  [pair identity](#pair-identity) exists; cooperative execution: shared-everything threads are
  rejected, since their interleavings fall between any two instructions, not at turn
  boundaries.

## Spikes

Each is a small fixture on Wasmtime 51 and decides a design point before code depends on it.
The ones that pin down a scheduling behavior replay relies on, which a failing replay would not
point at, are one test target,
[`crates/abi-instrument/tests/spikes`](../crates/abi-instrument/tests/spikes), with a module
each: S1, S4 and S8's entry half. The others' tests are gone, and their results below are the
record of the decision:
- S2 and S3 were for the views, which are not built, and S6 for the spawned-task relays S10
  replaced.
- S5, S9 and S10 are now the mock ends and relays themselves, which `make test-p3-stream` and
  `make test-http` record and replay.
- S7's answer is what the runtime finds a task by: `overlapping_exports_record_their_own_turns` in
  `crates/abi-proxy/tests/run.rs` and `make test-p3` overlap tasks with callbacks.
- S8's borrow half is a rule of the spec, not a choice of Wasmtime's.

| | Question | If it fails |
| --- | --- | --- |
| S1 | Can a sync hook resolve a parked call before returning, by `yield-then-promote` to a callback-lifted task? Does a plain `thread.yield` loop also work? | Lift parked calls stackfully with raw built-ins. Last resort: resolve after the hook, and reject polls and races that need it. |
| S2 | Flat view call: a typed hook lowered in the guest, called with a lowering's own core parameters, moves no handle. | Spill to memory and reuse the list form, which the observer test already covers. |
| S3 | Are async results in the caller's memory by the time the `RETURNED` event is delivered? | Bind at first use by checking against the trace. |
| S4 | Does `waitable-set.wait` return at once when the event is already pending? | Publish from the previous turn end only when no other guest thread is ready; diagnose otherwise. |
| S5 | Raw vtable operations from a non-async export of a wit-bindgen proxy, with a completion collected by a later call. | Generate the endpoint intrinsics ourselves from the plan. |
| S6 | Can a relay run with no async import or export task alive? (Superseded by S10; not tested any more.) | The export wrapper keeps one pump call into the imports proxy open while an async export runs. |
| S7 | Does stock Wasmtime accept `thread.index` in a guest that uses no other thread built-in? | Infer the task from entries and waited sets, and reject guests whose tasks share a set. |
| S8 | With one Γ in the imports proxy, can the exports proxy's sync Γ call land in the middle of a hook's yield? Must a borrow lent to an async export end at its `task.return` or at its exit? | Serialize Γ calls behind the hooks; end lend scopes at the task's exit, which only a hook sees. |
| S9 | A relay of the proxy's: where can it run relative to the guest's turns, and do its transfers mirror the guest's (one side blocks, same count)? Which of two pending events does a wait return? | Hook the async stream and future operations again, to mark where each relay operation must happen in a replay. |
| S10 | Can a cooperative thread that a sync function of a wit-bindgen proxy creates outlive the return and relay a stream, blocking in `waitable-set.wait`? Do S9's answers hold for it? | The pump of S6. |

**S1 result** (`tests/spikes/s1.rs`, Wasmtime 51.0.1). Yes. A proxy
parks an async `get` on an internal future, in both a callback-lifted and a stackful version.
The guest async-calls `get`, calls the proxy's sync hook, then polls at once. If the hook only
writes the future, the poll sees nothing. If the hook also switches once, the poll sees `get`
RETURNED with the value. That holds for `thread.yield-then-promote` to the parked task's thread
and for a plain `thread.yield` loop, which also works without the threads feature. Either way
one switch is enough. (The test now has only what is built: a callback-lifted `get` and the
`thread.yield` loop.) A ready guest sibling thread does not run during the hook's switch; it
waits for the guest's own next yield. A sync task that yields only switches to work in its own
instance, so the hook cannot open a guest turn the trace lacks. **Decision:** the publishing
hook loops on `thread.yield` until the parked task has returned.

**S2 result** (Wasmtime 51.0.1). Yes. The guest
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
to a `list` of the view. The memory fallback is not built. *Superseded:* the design names
the guest's ends by their pair's identity instead (see [Pair identity](#pair-identity)), so no
view is built.

**S3 result** (Wasmtime 51.0.1). Yes. A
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
once. Binding at first use is not built. *Superseded* with the views (see S2).

**S4 result** (`tests/spikes/s4.rs`, Wasmtime 51.0.1). Yes. The guest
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

**S5 result** (Wasmtime 51.0.1, wit-bindgen 0.63). Yes. The proxy was a wit-bindgen crate, and
these are sync exports.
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

The vtables live in wit-bindgen's `async` feature, which is on by default and which the
generated projects enable through `async-spawn`. **Decision:** `Endpoint` is built on the generated vtables.
Generating the endpoint intrinsics ourselves is not needed.

**S7 result** (Wasmtime 51.0.1). Stock Wasmtime,
as configured by `wasmtime serve -W component-model-async`, rejects `thread.index` at compile
time: it requires `component-model-threading`, which is off by default. It is the only
obstacle; the same guest compiles with a constant in its place. With the feature on, each
callback-lifted task runs on its own implicit thread: two overlapping tasks got indices 1 and
2, each the same at entry and at all three callbacks. Indices are reused after exit: a later
third task got 2. So the index names a live task only, and the label binding must be redone at
every entry. **Decision:** hosts always enable `component-model-threading`, and every hooked
definition lowers `thread.index`. The inference fallback is not built.

**S8 result** (`tests/spikes/s8.rs`, Wasmtime 51.0.1). *Entry:* no.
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

**S6 result** (Wasmtime 51.0.1, wit-bindgen 0.63 with `async-spawn`; its tests were removed
with the spawned-task relays once S10 replaced them). The proxy returns each stream at once
and relays it in a task spawned with `spawn_local`; a stackful WAT guest reads and writes the
streams, and both log every step through one host function.
- **After an async call:** yes. A relay spawned by an async export keeps running after the
  export's `task.return`, in both directions: the guest reads every item a relay writes, and a
  relay reads what the guest writes after the call returned.
- **From a sync function:** no. `spawn_local` panics in a sync export, which has no task to
  spawn into.
- **With a pump:** yes. The sync function hands the relay over a channel to a pump, an async
  export the guest keeps a call to open. The pump wakes at the guest's next suspension
  (wit-bindgen's `inter-task-wakeup`), spawns the relay, and ends once its channel is dropped.

**Decision:** superseded by S10. A relay is a cooperative thread, from sync and async functions
alike, and the pump is not built.

**S9 result** (first with spawned-task relays, then with S10's relay threads). Yes, with one
caveat on event order:
- **Where a relay runs:** only while the guest is suspended at a wait or a yield, or inside the
  guest's async call that spawned it, which runs the relay until it first blocks (`produce`'s
  first write starts before the call returns). Never in the middle of a guest turn, and never
  during a sync call into the proxy.
- **Mirroring:** each transfer has exactly one side blocked, and both sides see the same count,
  also when the guest reads 2 of the relay's 3. When the relay's write is pending first, the
  guest's read completes at once; when the guest's read is pending, the relay's write completes
  at once. A relay notices its own completion only when it next runs, so the transfer's position
  is the guest's operation or the relay's start of one, never the relay's completion.
- **Two pending events:** Wasmtime picks by state of its own. The spawned-task runs suggested
  the higher guest handle first, but the relay-thread runs refute it: in two runs where the
  same end has the higher handle and becomes pending first, one wait returned it first and the
  other second, the only difference being a stream made and dropped before. So the order is
  neither the guest's handles nor the pending order, and the "several ready continuations"
  limit applies.
- **Drops:** a relay that writes its last item and drops its end before the guest waits gives the
  guest one event, DROPPED with the count.

**Decision:** relay operations happen at turn boundaries or inside the spawning call, so a replay
places them from the trace's order alone: the proxy starts each recorded operation (a write, a
read with its capacity, a drop) at the boundary where the record started it. The async stream
and future hooks are not needed for this. With S10's relay threads, the spawning-call case is
gone.

**S10 result** (sync and async functions, and both directions). Yes.
- **Building:** the proxy declares `$root::[thread-new-indirect-v0]` (`(i32 fn, i32 arg) ->
  i32`), `[thread-resume-later]` and the waitable-set built-ins itself, since wit-bindgen 0.63
  has no thread API. wit-component wants the start function in the module's exported funcref
  table, `__indirect_function_table`, which `--export-table` to the linker gives. The
  start function is `extern "C" fn(u32)`, passed by its table index. These hand-made
  declarations are a stopgap until wit-bindgen's thread API is ready.
- **Outliving:** a sync export creates the thread, makes it ready, and returns the stream. The
  thread then writes every item, blocking in `waitable-set.wait` between writes, and drops its
  end. The same holds in the other direction (`forward-thread` reads what the guest writes
  after the call returned), and from an async export.
- **Where a thread runs:** only while the guest is suspended. Not even inside the call that
  created it, unlike a spawned task, which runs until it first blocks. Two threads made ready
  by two calls ran one per guest wait, in the order they were created, and the guest's wait
  returned the first's event before the second ran.
- **Mirroring:** as in S9, with one case S9 didn't reach: the thread's write of 3 was pending
  when the guest read 2 and then 1, both at once, and the thread then saw one write of 3. A
  pending operation's count is the sum of what it served, which a replay's mock end
  reproduces by starting the same operation.
- **Shadow stack:** the threads of an instance share its `__stack_pointer`. A thread that
  waited with frames on the shadow stack would have them overwritten by the next code to run
  in the instance. The relay's start function loops over `step` and the wait, with all its
  state in a `Box`. The spike checked that its start function never read or wrote
  `__stack_pointer` in the compiled module; no test checks that of
  `assets/relay.rs`. Other code in the proxy never waits with frames on the stack:
  wit-bindgen's exports are callback-lifted.

**Decision:** a relay is a cooperative thread created by `ToProxy` wherever an end crosses, in
sync and async functions alike. It uses the raw vtable operations that `MockEnd` uses, and the
pump and wit-bindgen's `async-spawn` are not needed. Relay threads keep their state on the heap
and wait only from a start function that holds nothing on the shadow stack. Every relay line
falls at a turn boundary, so Rule 2 has no case for a call. Relays move to wit-bindgen's thread
API once it is ready.

The scalar future prototype already shows the piece S5 confirms: a write left pending by one
hook and collected by another.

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
not.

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
  embeds: a `Runtime` in one of two modes, `Record` or `Replay`. The proxy exports
  `proxy:abi/hooks`, and for the exports proxy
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
  runtime the trace's next line and, at a turn end, the host's lines that line follows from
  (`pending`). The lines' types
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
Either way the exports proxy gives Γ the task as the scope of the arguments, and the runtime
ends the task's lends at its `ExportRet` (`end-scope`). The lent mocks of a replay are dropped
per task too.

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

**3. Streams and futures.** The relay plan:
- the hooks of the ABI layer alone: no hooks on async stream and future operations, on
  `stream.new` / `future.new`, their drops or `forward`, and no payload observers; the guest's
  end named by its pair's identity once the spec has one (see [Pair identity](#pair-identity)),
  and by its handle until then;
- Γ's stream and future kinds, at the pair of their ends' places;
- `ToValue`, `Relate` and `ToProxy` for ends: a relay thread started where an end crosses,
  recursive for ends in items, converting items that carry a resource, on the same raw
  operations as `MockEnd`, with the thread built-ins declared by hand until wit-bindgen's
  thread API is ready;
- the host's lines (`HostWrite`, `HostRead`, `HostDone`, `HostReadableDrop`, `HostWritableDrop`) and the guest's
  lines of stream and future events;
- replay's `MockEnd` (S5), Rule 2's relay case, and the checks of `HostDone`.

*Done so far:* a record and its replay. Γ's kinds `stream` and `future`, with no payload type, since every
site knows it, name the stream the guest is a party to, never a relay's own. Their location is
an `end-pair`: whether each end (`end-kind`, readable or writable) is in the guest or out of
it, and none once dropped. A relay `open`s one where an end crosses, with both ends out, and
`attach-end` puts in the guest the end the guest has; `drop-end` drops either end, and the last
drop consumes the label. The rules are in
[replay-labels.md](replay-labels.md#streams-and-futures). The rewriter hooks the stream and
future reads, writes and cancels, async or not, and nothing else of streams and futures; the
runtime writes each as a line. The runtime writes a stream or future event in the line of the built-in that delivered it, naming the guest's
handle. The imports proxy relays the ends that cross either proxy, with the relays of
[`assets/relay.rs`](../assets/relay.rs), for any payload, with its vtable's lift and lower. A
replay's imports proxy holds a `MockEnd` of [`assets/mock.rs`](../assets/mock.rs) for every
end that crosses either proxy, which Rule 2 drives by the host's lines.

The fixture is [`tests/fixtures/p3-stream`](../tests/fixtures/p3-stream): a host-made
`stream<u8>` the guest reads, drops and gets again at the same handle; a guest-made one it
writes to `sum`; a `future<u32>`; and an export that reads a stream its caller made, which the
exports proxy hands to the imports proxy's relay. `make test-p3-stream`, in `make test`, records it and checks the driver's
results and the relays' lines, then replays it with no host, and checks that edited items or
counts fail. `tests/wasi_http_p3.wasm` records too, but for `/echo`, a loopback (see
[Limits](#limits)), and replays all three of its requests: `/random`, which has two events
pending at one wait, since the DAG replay (step 6), and `make test-http` is in `make test`.

*Done when* `make test-p3` covers a `stream<u8>`, a `future<u32>`, a `stream<stream<u8>>`, a
future whose payload carries a resource, ends passed both ways, a guest-made stream, a dropped
end whose handle the guest reuses, and two streams pending at one wait; and `make test-http`
records and replays `tests/wasi_http_p3.wasm` and joins `make test`.

**4. Cancellation and drops.** Cancel outcomes with partial transfers, on the relay's side and
the mock end's; `subtask.cancel`; strict Γ checks on slot reuse.
*Done when* the blocked-cancel and resource-race fixtures pass.

*Started.* `subtask.cancel` records and replays. Its line is the guest's, named after the
built-in, with what it returned:

```jsonl
{"side":{"Guest":"#task-12"},"SubtaskCancel":{"subtask":"#subtask-15","result":"CancelledBeforeReturned"}}
{"side":{"Guest":"#task-13"},"SubtaskCancel":{"subtask":"#subtask-16","result":{"Returned":{"ret":"1130"}}},"at":1480542,"overhead":5125,"called_at":1336500,"returned_at":1367208}
```

- **The result** is `Blocked`, `CancelledBeforeStarted`, `CancelledBeforeReturned`, or
  `Returned` with the call's result, when the cancel came after the host had returned. A cancel
  that returned `Blocked` ends with a SUBTASK event, `Subtask` or the new `SubtaskCancelled`.
  Each of these retires the subtask's label, as a delivery does.
- **Replay** needs nothing new from the proxies. The callee of the guest's cancel is the imports
  proxy's task, which wit-bindgen ends when it is cancelled: it drops the forwarding code, which
  in a record cancels the host's call, and calls `task.cancel`. A replay's parked call is
  dropped with it, and the runtime forgets it. A `Returned` is Rule 2's to place: the cancel's
  `before` hook completes the parked call, as for a `Ret`, so the call has returned when the
  cancel runs, and the cancel returns RETURNED as it did in the record.
- **The fixture**: `tests/fixtures/p3`'s host ends a cancelled `get` with `task.cancel`.
  `abort` cancels a pending `get` at once, and `late` cancels one after yielding until the host
  answered. `make test-p3` checks both lines, and that a trace whose `abort` cancel came too
  late replays a guest that returns 2 instead of 4.
- **Not reproduced yet: a cancel that blocks.** A host may take turns to finish a cancel. With
  the fixture's host changed to yield three times on TASK_CANCELLED, and `abort`'s cancel made
  async (which needs `-W component-model-more-async-builtins`), the record writes
  `"result":"Blocked"`, and its replay fails: the run's cancel returns
  `CancelledBeforeReturned`. A synchronous cancel that blocked fails the same way once another
  task's lines fall inside it. The trace has what a replay needs: the `Blocked`, and the
  `SubtaskCancelled` delivery later. What stops it is wit-bindgen: on TASK_CANCELLED its export
  glue drops the forwarding future, whose `TaskCancelOnDrop` calls `task.cancel` at once, so the
  imports proxy's task has ended before the guest's cancel returns.

  The fix is a parked call that stays parked: on TASK_CANCELLED the proxy's task keeps waiting,
  and Rule 2 ends it with `task.cancel` when the guest's next line is its `SubtaskCancelled`, as
  it ends a parked call with `task.return` at its delivery (S1). It needs an async export of the
  imports proxy that sees its cancellation instead of being dropped: an opt-in in wit-bindgen,
  or the proxy lifting its async forwarding functions with a callback of its own, as the relays
  declare their built-ins by hand.

A cancel of a stream copy that moved some items records and replays with nothing new.
`tests/fixtures/p3-stream`'s `peek(3)` reads the host's stream with room for 64, which blocks,
yields, and cancels: the host's 3 bytes and its drop reached the pending read first, so the
cancel returns `{"Copied":{"count":3,"result":"Dropped"}}`. The cancel's line meets the stream in
`with`, so a replay does the host's write and drop on the mock before the cancel, which then
returns the same. `make test-p3-stream` checks the line, and that a trace with another count
fails. The fixture's host yields before it writes, so that the guest's read blocks without the
proxies too, as it does behind the relay, which is a scheduling step later (see
[Limits](#limits)).

Still to do: the blocked-cancel and resource-race fixtures, which don't exist on this branch
(the `p3` branch's cancel events, `85d0540`, and its replay of a trace cut short by a trap,
`5439c1c`, were on the old executor and were not brought over); a cancel of the guest's write,
which a relay reading with a large buffer always takes whole; and the host cancelling an export.

Γ's checks on slot reuse are as strict as Γ can make them. `attach` fails (`Taken`) when a
subtask's handle or a thread's index is still a live binding's, and a subtask ends, and frees its
handle, at its delivery or its cancel's result, before the guest may drop it. So `subtask.drop`
is no longer hooked: its hook retired nothing. The guest's ends share the handle table, but Γ
keeps no handle for an end until the guest can name its pair (see
[Pair identity](#pair-identity)), so a subtask given an end's handle is the one reuse Γ can't
catch.

**5. Concurrency and modes.** Overlapping exports with identical arguments, sibling threads,
diagnostics for unsupported schedules, the optional yield gate. Move fuzz and dialog onto the
same runtime. Add the stock-Wasmtime tests to `make test` and CI.

**6. DAG replay.** *Done* (see [The trace as a DAG](#the-trace-as-a-dag)), but g, which was
weighed and left out. Each step kept `make test` passing, and the format steps (a to c) kept the
linear cursor.

- **a. The guest's copies.** *Done.* The site table hooks the async `{stream,future}.{read,write}`
  and `cancel-*` (`AROUND`, as their synchronous forms already were). The runtime's `after`
  hook writes `Read`, `Write`, `CancelRead` or `CancelWrite` with the guest's handle and what
  the operation returned; the synchronous forms, which the runtime rejected, take the same
  path. Their `before` hook ends the turn and runs `publish`. `make test-p3-stream` records and
  replays with the new lines, and fails a trace whose guest write returns otherwise.
- **b. `with`.** *Done.* Γ's `ends-in-guest` answers which live streams or futures of a kind
  have the end of a direction in the guest, in label order. The runtime fills `with` on the
  copies and cancels and on a stream or future event in a record; `line` gets `with`, left out
  when empty. A replay takes `with` from the trace and doesn't check it. `make test-p3-stream`
  checks the `with` of a write and a future's read, and replays a trace whose `with` differs. Γ's stale ends make it coarse (see
  [Format](#format)). `ends-in-guest` and `with` are stopgaps until pair identities (see
  [Pair identity](#pair-identity)).
- **c. `host`, and polls.** *Done.* `line` gets `host`: the end on `HostWrite`, `HostRead`,
  `HostDone`, `HostReadableDrop` and `HostWritableDrop`, the task on `ExportRet`, whose
  `task` goes. The two end drops have no payload. Only `HostDrop` takes a resource handle.
  Each built-in the guest calls is one line named after it, written when it
  returns, with what it returned: `WaitableSetWait`, `WaitableSetPoll`, `ThreadYield`,
  `CallbackCode` (a lift's or callback's code, `Exit` included) and `Callback` replace `Wait`,
  `Poll`, `Yield`, `Resume` and `Ready`. The copies and cancels stay `Read`, `Write`,
  `CancelRead` and `CancelWrite` for streams and futures alike: a copy's `len` tells them
  apart, and one case each keeps the runtime's and `Display`'s matches two-way.
  `Display`, the recorder's tests and the hand-written traces (`lend.trace` in
  `tests/fixtures/p3` and `proxy-run`) follow. The linear cursor's `step` loses its `is_end`
  test, which a line's `host` replaces, and its look-ahead after a poll. A relay's drop of its
  end goes through its own function, `host_end_drop`. The events keep the `Host` prefix (see
  [Trace format](#trace-format)). A line's `side` is `host(object) | guest(task)`, a field
  of its own in the JSON, and a guest's names one thread label, the task's for its implicit
  thread. So every line names one of the two: the host's `HostDrop` of a guest resource opens a task, which
  the destructor's lines are in, and which `host-dropped` (in `export-record` and
  `export-replay`) ends once the drop returns.
- **d. The DAG cursor**, in `trace`. `Cursor::new` gives each line its chain (the guest's, or
  `host`'s) and its predecessors: the last earlier line of its chain and of each object in its
  `with`, where an object's chain is its host lines and the lines that name it in `with`.
  `check` takes the first line left of the run line's chain, which must be enabled. `next` is
  the guest's first line left, `next_of` the first of a host chain, and `pending` the first
  host line left that `next` follows from. After the last guest line, `pending` selects the
  first remaining end action and checks its predecessors too. If the action needs an end
  from an outstanding `ExportRet`, the cursor returns that `ExportRet` first. An unrelated
  return can still arrive later.
  Unit tests, on an inline trace of `/wait?ms=250`'s shape: with its `#future-1` lines moved
  below the first `Callback` it replays the same, and with a `Callback` above the `HostDone` it
  follows from it fails.
  *Done.* `step` stays, on the DAG: it gives the first `pending` line before it looks at
  `next`, and a resource's `HostDrop` waits only for the `ExportRet`s before it. That alone
  replays `/random`: the trailers' host lines wait for the `Callback` that follows from them,
  so one event is pending at each wait. `make test-http` passes, five runs of five.
- **e. One loop for Rule 2.** `step`, `Step` and `next-step` go from `recorder.wit`, the
  recorder, `Cursor` and the runtime; `pending` takes their place. The runtime's `publish`
  does each `pending` line on its mock, then acts on `next`: an `Export` or a resource's
  `HostDrop` to the exports proxy (the drop once no `ExportRet` before it is left), a `Ret` or a
  subtask's event to its parked call, and the end once there is none, or the guest is idle and
  it is neither. `next_export` is `publish` with the driver waiting. `publish` runs in every
  `before` hook and at every turn end.
  *Done.* The cursor's `ready` became edges: a resource's `HostDrop` follows the `ExportRet`s
  before it, so `pending` gives such an `ExportRet` while the drop waits for it, and `publish`
  then waits for the exports proxy to report it. `next_export` always answers through its
  channel. An `ExportRet` that hands the host a stream or future meets it in its `with`, so the
  host's lines on it wait for the return as well: `make test-p3-stream`'s `produce` returns a
  stream that the guest writes after returning.
- **f. HTTP.** `make test-http` records and replays `/random` and `/wait`, and joins
  `make test`. The Limits entry and "Trace format" describe the new format, and this section
  becomes the trace's.
  *Done.* `make test-http` replays its three requests and is in `make test`. The Limits entry
  keeps the picks the DAG replay does not remove: an export called while another task is
  ready, and events the host does not make.
- **g. No `HostDone` of a host write.** *Left out.* The idea: the guest's own lines already
  have the count of each copy (a `Read` that completed at once, or the event of one that
  blocked), so the host's `HostDone` of a write repeats it, and the mock could collect the
  completion when it starts its next operation. This leaves `HostWritableDrop` unchanged. It stays: a
  write's `HostDone` is the only line for a copy the guest never completes. When the guest drops
  its end unread, the host's write ends `Dropped`, and no guest line says so, since a drop of an
  end is not hooked (the `/wait` trace's `#future-2`). Without it the check of that drop goes,
  and the mock needs a rule for when to collect a completion no line names. One line per write
  is not worth that.

S1 and S4 gated step 2, and both pass. S2, S3, S5, S6, S9 and S10 gate step 3, and all pass.
