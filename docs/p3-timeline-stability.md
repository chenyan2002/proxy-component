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

The [offline rule discovery proposal](#proposed-offline-rule-discovery)
describes how to derive independence rules for G from ABI semantics.

## Building C

An `Export` starts a guest task. `TaskReturn` publishes its result and
`ExportRet` collects it. A **copy** is a read or write on a pair. If it
blocks, a later **delivery** reports its outcome to the guest.

A **handoff** transfers a reader in a typed value. The
[trace](p3-thin-abi.md#format) names the host end in `effects`, using
`Readable` when the guest sends the reader and `Writable` when the host
sends it. Only accepted items transfer handles.

C is the union of ordered sequences and resource lifetime constraints.
An event can belong to several sequences.

```text
append(sequence, event):
    if sequence has a last event:
        add edge last(sequence) → event
    last(sequence) = event

for each event e in recorded order:
    if e is a guest event: append(Guest, e)
    if e starts, publishes or collects task t: append(Task(t), e)
    for each distinct pair p affected by e: append(Pair(p), e)
    enforce resource lifetimes at e
```

- Guest order includes `HostDrop`.
- Each task sequence gives
  `Export → TaskReturn → ExportRet`, or `Export → ExportRet` when
  publication is implicit.
- [Pair order](../crates/trace/src/semantics.rs) includes copies,
  cancellations, deliveries and drops on either end, all `Readable`
  handoffs and `Writable` handoffs at `Export`. An import or relay can
  start its writer before the guest receives the reader.
- For each resource, order binding changes (`Bind`, `Move`, `Lend`,
  lend expiry and drop). Keep each `Borrow` and the return of an export
  that borrowed the resource between the surrounding changes. Independent
  borrows can overlap.

## Building G today

Start with C. The current implementation adds edges for potential
interference using shared **locations**. An event reads a location
if it depends on the state and writes it if it may change the state.
Preserve the order of accesses to the same location whenever either
access writes it.

```text
for each location x: lastWriter[x] = ∅, readers[x] = ∅
for each event i in recorded order:
    for (x, mode) in stability accesses of i:
        add edges from lastWriter[x] to i
        if mode == read:
            readers[x] = readers[x] ∪ {i}
        else:
            add edges from readers[x] to i
            lastWriter[x] = {i}
            readers[x] = ∅
keep distinct edges between different events
```

[`trace::analyze`](../crates/trace/src/analysis.rs) uses the same edge
builder to implement C. It returns zero-based indices of direct
predecessors. `causal` gives C, `stability` gives G − C, and `stable()`
iterates over both.

### Stability accesses

A host copy runs from `HostRead` or `HostWrite` to the matching `HostDone`.
It is **handle-free** if both lines have empty effects and neither offered
nor returned items contain `#`.

**Progress** represents work that can make an operation ready. Forwarding
and queued work can connect distinct pairs. Every event writes the same
progress location unless the [classifier](../crates/trace/src/analysis/stability.rs)
proves one of these cases.

- **Closed peer.** A guest drop with no pending copy on that end proves
  closure until the next handoff. Omit progress for the idle host drop.
  For a handle-free copy reporting `Dropped`, omit progress for
  `HostDone` if the exact peer closed before completion. Omit it for
  the start only if the peer was already closed at entry and the copy
  transferred zero items. Without an identified close, a zero-item
  `Dropped` result (`[]` for a read) still proves closure in time for
  the subsequent idle host drop.
- **Drop after progress.** At `HostDone`, the guest has a pending copy
  on the exact opposite end. For handle-free transfers reporting
  `Completed`, omit progress for the subsequent idle host drop in either case.
  - A future (`len: null`) transferred one item. The guest copy may
    have started before handoff.
  - An asynchronous stream copy returned `Blocked`. Sum the positive
    counts transferred by the host during that copy, up to the guest’s
    requested length. After the drop, require a guest `Dropped` result
    with exactly that sum, delivered by a wait, poll, callback or
    immediate cancellation result. Discard the proof on an unresolved
    end, a blocked cancellation or a new handoff after the drop.
- **Initial read.** A named `Call` hands over a fresh reader. Only host
  reads intervene before its first read, which has positive capacity.
  The next operation on that pair is `WriteStart` or the caller's
  asynchronous `Write`. The read must wait for the writer, so `HostRead`
  only reads progress.
- **Buffered read.** An asynchronous guest `Write` returned `Blocked`
  with a positive length (one item for a future). Track the remaining
  length until delivery or cancellation. For each handle-free host read
  on the exact peer, require `Completed` with a positive count equal to
  `min(capacity, remaining)`. Subtract that count. Both lines only read
  progress. After exhausting a stream buffer, the next positive-capacity
  read must park, so only its start gets this rule. Discard the evidence
  on a mismatch. Require no unresolved end so far, no outstanding wait
  and no guest event between the start and completion of a transfer.
- **Published result.** For a matching `Export` and `TaskReturn`, the
  subsequent `ExportRet` only reads progress if its effects include
  no stream or future handoff. This lets buffered reads and their
  completions cross collection.
- **Read after exhaustion.** If that next read is still pending when
  the guest receives `StreamWrite(Completed)` for the full original
  length, omit progress and the guest boundary for its start. Require
  exact identity throughout, with no cancellation before delivery.
  Classify the eventual `HostDone` separately.
- **Empty poll.** A poll checks a set of operations without waiting.
  If it finds none ready, it only reads progress when the trace shows
  the set’s creation and no member has joined it since.
- **Final drop.** At the start of the trailing run of host drops, all
  tracked tasks, exports, calls, waits and copies must be finished.
  A drop whose last copy was handle-free and ended in `Completed` or
  `Dropped` only reads progress.

A copy may require the driver to suspend. An idle drop runs inline.
If its peer has already closed, the drop cannot wake a guest or change
which operations are ready. Pair order keeps it after the peer closure
and any preceding completion.

For a [future](https://github.com/WebAssembly/component-model/blob/main/design/mvp/CanonicalABI.md#stream-and-future-state),
transferring one item sets a completion on both ends. `End.drop` preserves
a pending event, and `FutureEnd.notify` reports `Completed` for that item
even if the peer has since closed. The drop changes neither readiness nor
the result. A stream can report `Dropped` instead, even for a single item.
Pair order still keeps the drop on its recorded side of guest delivery.

For a stream, `End.drop` preserves pending progress or signals zero
if none was pending. Once the peer closes, `StreamEnd.notify` reports
`Dropped` with that count. This gives two cases.

- The host writes three items to a blocked guest read. The read is
  already ready. Moving the writer drop across a yield preserves readiness.
  Pair order keeps it after the transfer and before the guest collects
  the result, so even a cancellation returns three items and `Dropped`.
- The host reads 88 bytes before the guest closes the writer. Collecting
  the result after closure cannot change those bytes or wake the writer.
  Pair order keeps collection after closure and the read start before
  the transfer.

The driver can process an unrelated idle drop between a
`Call` and its `Ret` and still answer immediately. It checks whether the
matching return is next after processing any inline work. A pending
completion that still precedes the return must finish first in a driver
that enforces the selected schedule.

Why can buffered reads change order? The ABI’s `End.copy` consumes the
smaller buffer and updates the pending event on that writer. The host
owns the reader and the guest writer is busy, so the guest cannot forward
either end. Reads on distinct pairs consume separate buffers without
transferring handles. Pair order preserves each writer’s cumulative count.
Both orders therefore leave the same results and ready operations at the
next guest event. A wait already in progress could observe the first
notification, which is why the rule excludes it.

After `TaskReturn`, the guest has already produced the result. Collecting
it without a pair handoff cannot supply a buffer or notify a writer.
A handle-free buffered read cannot change the result or its resource
bindings. C preserves publication and resource dependencies. The guest
boundary still keeps the read on its recorded side of every guest event.

Once a stream buffer is exhausted, the writer has a pending notification
and no buffer. Until delivery the writer cannot submit another write.
Starting the next read merely installs a buffer on the reader, leaving
the pending notification unchanged. Pair order keeps the start after
the last chunk and before delivery. It can cross unrelated callbacks
and callback waits within those bounds.

Pair delivery matters because an import can start its writer before
delivering the reader. Guest boundaries keep buffered reads between the
same two guest events and final drops after the guest has finished.

| Location | Writes | Reads |
| --- | --- | --- |
| Replay driver | `Call`, `Ret`, `Export`, `HostDrop`, and entry and return of synchronous copies, stackful waits, yields and subtask cancellations | Host copy starts and completions |
| Pair delivery | `Writable` handoffs | Operations on that pair |
| Result collection | Qualifying `ExportRet` | Initial reads, empty polls and qualifying final drops |
| Guest boundary | Every guest event | Buffered reads and qualifying final drops |

## Finding stable positions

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

## Proposed offline rule discovery

The current classifier is handwritten. Use
[CrossHair](https://crosshair.readthedocs.io/) to discover when two
events can exchange places in G. CrossHair runs Python functions with
symbolic inputs and uses an SMT solver to search for inputs that violate
a contract. Run it offline against a pinned revision of the
[Canonical ABI Python implementation](https://github.com/WebAssembly/component-model/blob/7f5344b11428c84e80c0783012faf44fecdfc3e4/design/mvp/canonical-abi/definitions.py).
C, replay and the interval calculation stay unchanged.

### Check a swap

Two events **commute** in a state if both orders produce the same set
of outcomes. An outcome pairs the observations with the state left for
later events. Include legality, blocking, traps, results and choices
available to a waiting guest. Attach each result to its event.

A **guard** is a conjunction of facts about the state and the two events
that the trace analyzer can establish. For example, a reader might be
outside the set being polled. Check the following contract for each guard.

```text
check(inputs):
    require legal initial state and guard(inputs)
    assert outcomes(inputs, [a, b]) == outcomes(inputs, [b, a])

outcomes(inputs, order):
    for each permitted sequence of ABI choices for this order:
        state = fresh ABI objects built from inputs
        observations = run the reference operations in order on state
        collect (observations, resulting state) by value
    return the set of collected outcomes
```

The test harness builds both states from the same symbolic inputs, calls
the reference Python methods directly and explores every relevant choice,
including which ready member a poll delivers. Independent random runs
can disagree even when both orders allow the same outcomes. Forcing the
recorded choice can hide a lost outcome. These choices stay out of the
portable trace.

For example, a guest starts a stream read with room for two items. The
host writes one item and collects its write result. The read is ready.
Can the host close the writer on either side of a guest poll? Assume the
set can contain only this reader and no other work can intervene.

| Reader in set | Poll then close | Close then poll |
| --- | --- | --- |
| Yes | `Completed(1)` | `Dropped(1)` |
| No | Miss | Miss |

CrossHair found the first row as a counterexample to using readiness
alone. The ABI computes the result when the guest takes the notification.
In the second row both orders leave the same `Dropped(1)` notification
pending. Nonmembership is a candidate guard for this scenario.

### Discover guards

Choose Boolean predicates the analyzer can infer, such as membership
and whether a transfer has made progress. Search separately for each
pair of event types, starting with copies, cancellations, drops, polls
and waits.

```text
discover(a, b, predicates):
    candidates = ∅
    for each truth assignment v to predicates:
        if v satisfies a guard in candidates: continue
        guard = conjunction of each predicate or its negation according to v
        if no legal input witnessing guard was found: continue
        if CrossHair(check under guard) != confirmed: continue
        for each condition c in guard:
            if CrossHair(check under guard without c) == confirmed:
                remove c from guard
        add guard to candidates
    return candidates
```

A witness rules out an impossible precondition. Removing a condition
generalizes a candidate only when the weaker contract also passes.
Keep counterexamples as regression tests. Require an explicit
`Confirmed over all paths` for the contract. A successful process exit
can also mean `Not confirmed`. Timeouts and unsupported paths give no
reason to relax an edge.

### Apply rules to a recording

CrossHair checks the contract as written. Before accepting a guard,
verify that the harness covers all relevant ABI states and choices and
that the comparison preserves everything later events can observe.
A check limited to one reader cannot justify a rule for arbitrary sets.
If an operation forces a symbolic value to become concrete, check any
replacement against the reference operation.

Compile the disjunction of accepted guards into a Rust function
`independent` for each pair of event types. With no accepted guard it
returns false. The analyzer needs neither Python nor a solver.

```text
G = C ∪ required driver edges
for each pair a before b in the recording with at least one movable event:
    if C already orders a before b: continue
    facts = infer facts valid at every possible adjacency of a and b
    if any assignment consistent with facts fails independent(a, b):
        add edge a → b to G
```

Consider every order consistent with C and the fixed order of guest
events and export collections. A fact observed only in the recorded
prefix can become false after another edit. For the poll example, guest
order fixes the preceding joins. If the reader’s identity is unresolved,
consider every membership still possible. A missing candidate cannot
establish nonmembership.

**Soundness.** Each accepted guard must imply commutativity, and the
trace facts must imply their disjunction at every possible swap. Keep
the edge if either implication is uncertain. Each permitted swap then
preserves the observations of the prefix together with the states from
which the suffix can run. The [swap argument](#why-it-works) extends
this to any sequence of edits.
