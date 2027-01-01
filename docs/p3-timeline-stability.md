# Inferring stable host moves

A trace records one interleaving of guest and host events. Some of that
order comes from dependencies. Some comes from when the host happened
to run. How far can we move a host event without changing what the guest
could observe?

For example, a guest polls for a pending read and finds nothing ready.
A host write follows. Moving the write earlier might make the read ready
in time for the poll to report its completion. The trace records only
the original outcome.

Given a trace and one host read, write, completion or drop, find all
positions where we can insert that event while keeping the other events
in order. Call a position **stable** if the move preserves what the guest
can observe, including values, blocking behavior and which operations a
wait can deliver. Use only the trace. When the evidence is inconclusive,
leave the position out of the stable interval.

Assume **pair identity**. A stream or future has two ends, a reader and a
writer. They share a stable label such as `#p`. Each end is the other’s peer.

## Two ordering constraints

Build two graphs from the recording. In either graph, an edge `a → b`
requires `a` to precede `b`.

- The **causal graph C** orders guest events and preserves the dependencies
  of each task result, stream or future pair, and resource binding. For
  example, a task must produce its result before the host collects it.
- The **stability graph G** extends C by ordering events whose exchange
  could change what the guest can observe. This includes which operations
  are ready when the guest waits. When the trace cannot rule out
  interference, G keeps the recorded order.

A move that violates C breaks a dependency. A move that respects C
can still change an observation. We infer stability only when the
entire resulting order respects G.

For example, the guest closes an idle reader, then polls for ready
operations and finds none. The host tries to write an integer. The write
transfers zero items because the reader is closed (`Dropped`).

```text
guest:  drop reader #p    poll → miss
host:                                  write #p    done → 0, Dropped
```

Moving the write before the drop violates C because it reverses two
operations on the same pair. Moving it just before the poll respects G.
The reader is already closed, so the write cannot make a read ready.

## Why replay uses C

Suppose the guest has pending reads on two streams, `A` and `B`, and waits
for either one. Closing a writer makes the corresponding read ready.
If both are ready, the runtime chooses which one to deliver.

```text
recording:  close A    close B    wait → A               wait → B
replay:     close A               wait → A    close B    wait → B
```

C allows `close B` to move past the first wait as long as it precedes
delivery of `B`. G keeps it before the first wait because delaying it
removes one of the runtime’s choices.

Replay needs one execution that reproduces the recorded observations in
order. Enforcing G would make both reads ready before the first wait,
leaving the runtime free to deliver `B` first. The portable ABI gives the
proxy no way to select `A` from two ready reads.

The [replay cursor](../crates/trace/src/cursor.rs) uses C to find the host
work required by the next guest event. Here the proxy can close `A` alone,
then close `B` after the guest receives `A`. Both graphs preserve the order
of guest events. Replay checks the actual observations as the guest runs
and can still fail if a choice outside the proxy’s control differs.

## Algorithm

Both graphs use the same algorithm. Only the accesses differ.

A **location** represents shared state. An event *reads* a location if it
depends on that state and *writes* it if it can change the state. Two
events conflict when they access the same location and at least one
writes it. Preserve their recorded order.

```text
conflicts(accesses):
    for each location x: lastWriter[x] = ∅, readers[x] = ∅
    for each event i in recorded order:
        for (x, mode) in accesses[i]:
            add edges from lastWriter[x] to i
            if mode == read:
                readers[x] = readers[x] ∪ {i}
            else:
                add edges from readers[x] to i
                lastWriter[x] = {i}
                readers[x] = ∅
    return the distinct edges between different events

C = conflicts(causal accesses)
G = C ∪ conflicts(stability accesses)
```

[`trace::analyze`](../crates/trace/src/analysis.rs) returns zero-based
indices of each event’s direct predecessors. `causal` gives C,
`stability` gives G − C, and `stable()` iterates over both.

### Causal accesses

An `Export` starts a guest task. `TaskReturn` publishes its result and
`ExportRet` collects it. A **copy** is a read or write on a pair. If it
blocks, a later **delivery** reports its outcome to the guest.

A **handoff** transfers a reader in a typed value. The
[trace](p3-thin-abi.md#format) names the host end in `effects`, using `Readable`
when the guest sends the reader and `Writable` when the host sends it.
Only accepted items transfer handles.
A **resource binding** associates a handle with a resource.

| Location | Writes | Reads |
| --- | --- | --- |
| Guest order | Every guest event, including `HostDrop` | — |
| Task result | `Export`, `TaskReturn`, `ExportRet` for that task | — |
| [Pair](../crates/trace/src/semantics.rs) | Copies, cancellations, deliveries and drops on either end, all `Readable` handoffs and `Writable` handoffs at `Export` | — |
| Resource binding | `Bind`, `Move`, `Lend`, lend expiry and resource drops | `Borrow` and the return of an export that borrowed the resource |

The task rule gives `Export → TaskReturn → ExportRet`. Without an explicit
`TaskReturn`, it gives `Export → ExportRet`.

### Stability accesses

A host copy runs from `HostRead` or `HostWrite` to the matching `HostDone`.
It is **handle-free** if both lines have empty effects and neither offered
nor returned items contain `#`.

**Progress** represents work that can make an operation ready. Forwarding
and queued work can connect distinct pairs. Every event writes the same
progress location unless the [classifier](../crates/trace/src/analysis/stability.rs)
proves one of these cases.

- **Closed peer.** A guest drop with no pending copy on that end proves
  closure until the next handoff. Omit progress for a host drop with no
  pending copy. Also omit it for both lines of a handle-free copy started
  after closure that returns zero items and `Dropped`, with `[]` for a read.
- **Initial read.** A named `Call` hands over a fresh reader. Only host
  reads intervene before its first read, which has positive capacity.
  The next operation on that pair is `WriteStart` or the caller's
  asynchronous `Write`. The read must wait for the writer, so `HostRead`
  only reads progress.
- **Empty poll.** A poll checks a set of operations without waiting.
  If it finds none ready, it only reads progress when the trace shows
  the set’s creation and no member has joined it since.
- **Final drop.** At the start of the trailing run of host drops, all
  tracked tasks, exports, calls, waits and copies must be finished.
  A drop whose last copy was handle-free and ended in `Completed` or
  `Dropped` only reads progress.

The replay driver can drop an idle end before, during or after a stackful
wait. Once its peer is closed, the drop cannot wake a guest or change the
set of ready operations. Pair order keeps it after the peer closure and
any outstanding completion. All other drops still conflict with the wait
through progress. Copies may need the driver to suspend, so both their
start and completion stay on the recorded side of each wait boundary.

Pair delivery matters because an import can start its writer before
delivering the reader. Shutdown keeps final drops after the guest has
finished.

| Location | Writes | Reads |
| --- | --- | --- |
| Replay driver | `Export`, `HostDrop`, `Call`, `Ret`, and entry and return of synchronous copies, yields and subtask cancellations | Host copy starts, completions and end drops |
| Stackful wait | `WaitableSetWaitStart`, `WaitableSetWaitRet` | Host copy starts and completions |
| Pair delivery | `Writable` handoffs | Operations on that pair |
| Shutdown | Every guest event | Qualifying final drops |

### Finding stable positions

Build both graphs once from the recording. Keep guest events and
`ExportRet` in their original relative order. Remove the selected host
event `x` from the current order. Number the remaining events from zero.
Slot `k` inserts `x` after `k` events.

```text
bounds(graph, x, rest):
    if any edge of graph is reversed within rest: return empty
    lo = max({0} ∪ {position(a) + 1 for a → x in graph})
    hi = min({length(rest)} ∪ {position(b) for x → b in graph})
    return [lo, hi] if lo ≤ hi else empty
```

Use `bounds(C, x, rest)` to find the positions that preserve causal
dependencies and `bounds(G, x, rest)` to find the stable interval.
A driver may impose further restrictions.

## Why it works

**Edges.** Each read follows the last write. Each write follows that write
and all intervening reads. Earlier conflicts are ordered transitively.

**Swaps.** Any two orders respecting G and the fixed relative order of
guest events and export collections are connected by adjacent swaps of
unordered events. Move the first desired event to the front and repeat on
the suffix. Every event it passes must be unordered with it.

Each relaxation must remain valid across these swaps. In the
[stream example](../crates/trace/src/analysis/stability/tests.rs), the
pair edge keeps the drop before the write throughout. The runtime can
still choose differently among the same ready operations.

**Bounds.** Inserting `x` cannot repair an inversion among the remaining
events. Otherwise, placing `x` after all its predecessors and before all
its successors satisfies every edge.
