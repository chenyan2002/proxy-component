# P3 replay with cooperative threads and a guest ABI shim

**Proposal.** Let the runtime run background work. Use the sequence of observations
at the guest's Canonical ABI as the logical clock for replay. The first experiment
is a race between two futures. The CLI and the [P2 recorder](../assets/recorder.wit)
keep their existing behavior and trace format.

## Why instrument the guest?

In P2 we can record the result of an imported poll. In P3 a synchronous import can
return a future, and the guest can observe its readiness without another WIT call.
Two futures can both be ready when the guest waits. The runtime may choose either.
Recording the values and even the order in which the producers finished leaves
the guest's choice unknown.

For example, the guest might see the following sequence. Each row advances the
clock by one. A and B are logical names.

| Position | Guest operation | Observation |
| --- | --- | --- |
| 1 | read A | blocked |
| 2 | read B | blocked |
| 3 | poll S | empty |
| 4 | return WAIT(S), then enter callback | B completed with 22 |
| 5 | poll S | A completed with 11 |
| 6 | poll S | empty |

Replaying A first can change a branch even when the final values match. Making
either value visible at position 3 can also change the program. Time measured by
the recorder and the number of times a proxy worker ran tell us neither fact.

### What must match?

Compare observations at the guest boundary. Two producers can run at different
times, and two internal polls can disagree, without causing a replay divergence.
If the guest sees the same results, effects and subsequent behavior, there is
no reason to record which producer was early. In particular, replay need not
reproduce the full set of ready events behind a poll.

| Recorded guest poll | Replay inside the shim | What matters |
| --- | --- | --- |
| Empty | B is ready but hidden | The guest sees empty, with no premature visible writes. B remains available for later delivery. |
| B | A and B are ready | The same waiter receives B with its status and data. A remains pending. |
| B | First internal poll is empty | Replay can still match if it can obtain B before returning without changing another guest observation. |
| B | The shim returns empty to the guest | Divergence, even if the guest receives B on its next poll. |

The same event code alone is insufficient. Check the logical source, consumer,
status, payload and any observable changes to memory or handle state. Internal
work is free to differ only while the guest cannot tell the difference.

## Where the work runs

```text
                          WIT calls
guest core module  ---------------------->  imports proxy  ---> host or trace
        |                                         |
        | core calls and callback returns         | owns ends and payloads
        v                                         v
guest ABI shim  <---- logical identities ---->  cooperative workers
        |                                         |
        +---------- real canonical built-ins -----+
                 in each instance separately
```

**Proxy.** For a host-produced stream or future, create a pair, return its
readable end and give the writable end and original input to a worker. Reverse
the direction for guest-produced data. A synchronous function can create a
thread with `thread.new-indirect` and schedule it with `thread.resume-later`
before returning. The thread belongs to the originating task and can continue
after the result has been returned. It can use blocking copies. For a stream
pump, return the readable end before waiting for its consumer. Transfer
ownership of buffers and ends to the worker and release all call-scoped
borrows before return.
See [threads and tasks] and [returning].

For an async import, forward the call in its own task. Preserve the recorded
immediate or pending outcome at the guest boundary. Once pending, the task
can await the underlying operation and publish the result when permitted.
A dedicated executor that polls all
proxy jobs should be unnecessary. The embedding still has to drive the runtime
while work is outstanding. Track live workers, propagate cancellation and peer
drops, and drain or explicitly cancel workers before tearing down an instance.
Bound stacks and outstanding work for long-lived instances.

**Guest.** Rewrite core function wiring in the guest component. Wrap the
canonical operations and both directions of the callback ABI. A callback-based
guest can return `WAIT(S)` without ever calling `waitable-set.wait`. The shim
must see the requested set before returning control and the event on re-entry.
The shim needs the guest's handle table, task context and access to the memory
selected by each operation. An ordinary imported component receiving a numeric
handle would look it up in its own table. Keep the actual built-ins local and
pass only trace data across WIT. This requires binary instrumentation in
addition to composition, without changing the guest's source or public WIT.

### Mapping the shim to a virtualized Canonical ABI

The [ABI virtualization proposal](p3-event-selection.md) would let a parent
attach a policy when instantiating the original guest. The experiments here
use the guest shim and require no runtime changes. Both approaches target
the same guest observations.

| Replay responsibility | Proposed implementation |
| --- | --- |
| Supply typed answers | Keep the WIT proxy for calls, resources and stream payloads. |
| Relate local identities to trace labels | Use `bind` and `retire` to maintain Γ for each instance. |
| Record a runtime operation | In `intercept`, associate the request serial with its trace entry and submit `native`. Capture the outcome in `committed`. |
| Reproduce an initial call or copy state | Intercept before async lowering or copying publishes anything. Coordinate with the provider and request `immediate` or `pending`. |
| Reproduce a delivery | Resolve the recorded source and waiter. Defer another eligible waiter or submit `select` or `empty`. Check the real outcome before advancing past the delivery. |
| Prepare data without introducing a guest suspension | Await explicitly designated workers in [isolated policy execution](p3-event-selection.md#isolated-policy-execution). |

The trace and its cursor belong to the recorder and replay policy. The runtime
only needs to know the current operation and the legal decisions for it.
For example, a policy awaiting an independent recorded answer may run privately.
If the answer requires a guest writer to run, the policy should delegate a
genuine blocking wait. A recorded successful poll cannot take that path.

## Clock and trace contract

Record external values at the proxy and scheduling observations at the shim.
Bind a logical call or endpoint to the corresponding guest handle when it
becomes visible. Follow the [label lifetime rules](replay-labels.md) for moves,
drops and reuse. Distinguish successive reads on one stream and concurrent
invocations of one export. A worker finishing its write may log later than the
guest sees the value. Associate payloads by operation identity, independently
of the order in which workers append log lines.

For a single sequential guest, the cursor in the observation sequence is the
clock. Each observation carries the operation, logical arguments, result and
relevant task. The shim needs to cover these boundaries.

- export entry and return, import start and immediate versus pending outcome
- stream and future operations, including blocked, transfer count, end and drop
- wait, poll (including empty), callback return and delivery, yield and cancellation
- guest thread switches that affect shared state

Proxy worker switches alone do not advance this clock. For overlapping guest
tasks, log a blocking operation's request and delivery separately with a shared
identifier. Other tasks can make observations between them. Serialize access
to the cursor and avoid holding a lock across a suspension. A single cursor
assumes cooperative execution and coverage of all relevant scheduling choices.
Parallel guest threads and hidden runtime preemption are outside this proposal.

## Enforcing a recorded observation

1. At entry, check the next request and look up its recorded outcome. Authorize
   any necessary producer **before** suspending. Waiting for the completion to
   advance the cursor before allowing the write would deadlock.
2. Control which events the real operation can select. For a wait on a private
   set, temporarily detach other members with `waitable.join(w, 0)`. Keep the
   expected member joined through callback delivery. For an empty poll, hide
   all ordinary members during the poll. Track logical membership separately.
   For a shared set, admit the recorded waiter before arming the set. An event
   label alone cannot identify its consumer.
3. Perform the real operation. Check the event kind, live identity, status and
   transferred data, restore membership and commit the observation. Fail on
   divergence. Consuming the wrong event and substituting the recorded handle
   can release a buffer or complete a subtask prematurely.

Set filtering addresses **selection**. If the expected event is missing, the
shim needs another way to obtain it. Staging before the poll is one option.
An internal wait can also work when suspension is legal and unobservable, as
in the [single-reader experiment](#early-writes-and-late-polls). It can fail
if a caller sees STARTED instead of RETURNED, a sibling runs in the gap, or
producing B requires the polling guest to make progress. Conversely, an early
write can change a read from blocked to immediate before any set exists.
The proxy needs publication control for those cases. Stream forwarding must
also respect backpressure and avoid reading data the guest never requests.
Task cancellation can be delivered independently of set membership. Concurrent
waiters, other users of the same endpoints, and guest-visible memory changes
while events are hidden require additional synchronization or runtime support.
If an expected event never arrives, replay needs a progress check or timeout.

### Whose turn is it?

Suppose A records a successful poll for B, then calls `foo` before C calls
`bar`. During replay A's shim waits internally for B. The trace already says
that C must not overtake A. Checking that order at `bar` can be too late if
C has already modified memory that A reads.

A guest-side approach is to check the trace **before executing the next
guest continuation**. Wrap export entry, callback entry, cooperative thread
start and resumption after a potentially suspending operation. If C is out
of turn, yield and recheck, or park C and wake it when the cursor advances.
Allow B's independent replay worker to run. Record enough scheduling choices
to identify the next eligible guest continuation, including switches that
affect shared state before the next import.

The [overlap experiment](#overlapping-exports-with-identical-arguments)
applies this check to waiters. Generalizing it to every continuation remains
untested. A check inside guest code cannot undo a suspension already visible
to the caller. Repeated yields also need fair scheduling, and parking all
threads that could produce B prevents progress.

### Cooperative work inside a synchronous call

The [blocking rules] distinguish suspending a thread from blocking a task.
Before a synchronous WIT function returns, its thread can suspend while
eligible ready threads in the **same component instance** run. For example,
a worker can decode a buffered answer, store it and wake the original thread,
which returns the value. If no eligible thread remains before the result is
returned, the call traps. Spawning a worker that itself waits for the caller
or for a different component to run does not guarantee progress.

This restriction follows the WIT function type. Calling an async function
through the synchronous ABI is a separate case. Its caller can suspend while
waiting for the result, subject to the enclosing task's own blocking rules.

### Preserving an async call's initial result

With the [async import ABI], `RETURNED` means the result is available and
the guest has no pending handle. `STARTED` gives the guest a live subtask.
The guest can branch on that distinction immediately. For example, a guest
that tries A first and starts B only if A is pending can issue an extra
import, choose B or cancel A. Equal eventual values cannot repair that branch.

The shim could wrap `canon lower async` and compare its initial result with
the recorded one before returning control to guest code.

| Recorded | Underlying replay call | Required action |
| --- | --- | --- |
| `RETURNED` | `STARTED` | If private progress is safe, wait for the real return, consume the completion, check the result buffer and release the internal subtask. Expose `RETURNED` without a guest binding. |
| `STARTED` | `RETURNED` | Arrange for a proxy task to stay pending before publishing the answer. The guest needs a real waitable it can join or cancel. Changing the status word alone cannot create one. |

Keep other initial states such as `STARTING` distinct when present. The
first row fails if waiting exposes a suspension to an enclosing caller,
changes visible handle allocation or produces a different terminal outcome.
The second requires planning before the call if an immediate return would
already write guest memory. These are proposed strategies. The spike checks
initial states and demonstrates an internal wait for a poll, but does not
translate between initial call states. The proposed [call interception
point](p3-event-selection.md#immediate-and-pending-calls) would let a policy
act before the initial state becomes visible.

## Extending Γ to async operations

The [resource rules](replay-labels.md#the-context-γ) give us a useful test.
Consistently renaming a live label must preserve behavior. That test rules out
sorting by label spelling or turning a label into the runtime handle to await.
It also rules out binding a call by its completion position. Swapping two
completions would then silently swap their identities.

### Bind at introduction

Give each recorded call an opaque label when it starts. At replay, check the
method, parent invocation, arguments and occurrence in that parent's sequence.
Bind the label at that occurrence even if two sibling calls have identical
inputs. For a host-initiated export the driver supplies the invocation label.
Concurrent exports need separate scopes for their lent resources. A call can
return a stream that outlives this scope.

Keep a per-instance map from logical names to local identities, with a reverse
map for events. A local handle identity is `(instance, kind, slot)`. The
instance scopes the slot and the kind checks its expected type. At most one
live binding names that identity. Consume both directions of the binding on
move or drop before the slot can be reused. No generation counter is needed.

This relies on the same lifetime discipline as resource moves. Complete or
retire outstanding uses before unbinding, including queued callbacks and
deferred work. A worker cannot keep an unscoped number and resolve it again
after reuse. If a later operation needs a historical observation, retain the
observation itself. Never look it up through a retired binding.

| Object | Introduce | Use | End |
| --- | --- | --- | --- |
| Invocation | Checked call occurrence | Associate arguments, results and cancellation | Return or cancellation acknowledgement ends its call scope |
| Pending subtask | Async lowering produces a handle | Resolve events and cancel requests against its call | Retire the handle on `subtask.drop` after resolution |
| Waitable set | Set creation in the guest | Track membership, wait, poll and callback requests | Set drop |
| Stream or future end | Creation or transfer at a known value position | Identify the end across operations | Move or drop ends this local binding |
| Read or write | Next attempt on an end, including retries | Check readiness, result, count and payload | Completion or acknowledged cancellation |

An immediately returned call has a logical occurrence and no subtask handle.
A pending call can have several state notifications. A cancellation **request**
does not retire a binding, since a normal result may win. Preserve a resolved
subtask's binding until drop even if the call scope has ended. If a trace
reuses a label, references to a previous occurrence must be retired first.

For example, recording might bind A to handle 2 and B to 3, then reuse 3 for
a new A after both drops. Replay might instead bind A to 3, B to 4, then reuse
4. To replay a wait for A, resolve the recorded label in the current map,
make handle 3 eligible, and check the returned handle by reverse lookup.
Matching the old number 2 could select an unrelated object.

### What ordering can be recovered?

**Identity and selection are independent.** Γ translates a recorded winner
to a local handle. It cannot force the runtime to select that handle. If a
guest may observe either A or B, record the choice and filter membership as
above. There is no need to reproduce private allocations. If the runtime were
to offer deterministic tie-breaking, a possible key would be the sequence
number of the guest's logical introduction, independent of the chosen label
and of private allocations. This requires matching ready sets and the same
policy during recording. It cannot reconstruct a past arbitrary choice.

The shim can see a guest subtask handle. It cannot inspect an engine's internal
task ID or reconstruct a parent call from a handle number. A full implementation
would propagate the invocation label through export entry, the associated
callback context and guest thread switches. A single global current call would
lose the parent on interleaving. The experiments below use fixed-size tables
and identify each export by entry position. They leave the P2 Γ implementation
unchanged.

## Experiments

Run `make test-p3-abi-thread` with Python 3, wasm-tools and the Wasmtime CLI.
This is an opt-in test because it enables experimental component threading.
The [component](../tests/fixtures/p3-abi-thread/race.wat) is handwritten WAT
with the shim inlined into the guest. The [driver](../tests/fixtures/p3-abi-thread/run.py)
runs each recording and replay in a fresh process. The tests use cooperative
threads, extra async built-ins and stackful async lifting. Measurements below
are for Wasmtime 51.0.1 and wasm-tools 1.262.0.

### Two pending futures

Two synchronous calls each start a cooperative writer and return a
`future<u32>`. The guest starts two asynchronous reads. A third future is a
test barrier that the last writer signals after both writes. During recording
the guest crosses the barrier after a chosen number of polls. During replay
it crosses **before the first poll**, so both values are already in guest
memory. The shim hides both events, counts real empty polls, exposes the
recorded winner, then restores the other member for an immediate drain poll.
The guest only inspects each buffer after the corresponding completion.

The WAVE tuple `(1, 1, 2, 22, 1, 11)` encodes the example above. Its fields
are the delivery path (0 for wait, 1 for callback, 2 for poll), empty poll
count, first label and value, then second label and value. The two initial
blocked reads and final empty poll are fixed and checked. The tuple is a
compressed trace for this one guest. Replay gets different provider inputs
and must recover both values from the trace.

Reversing the provider's private allocation order reversed the unfiltered
winner on every staged path. The driver
checks that the perturbation actually worked, then replays each trace under
the opposite allocation order. Both directions passed for wait and callback
after one empty poll and for polling after zero, one and four empty polls.
The guest rejected duplicate labels, a mismatched path and an invalid probe
count. The allocation effect is specific to the runtime, outside the ABI
contract. A runtime with a different tie-break may need another perturbation.

### Futures without a barrier

Paths 3 and 4 omit the barrier entirely. Both reads block, the probe is empty
and the guest enters an explicit wait or returns WAIT to the runtime. These
runs also reverse the order of scheduling the two workers. In replay only the
recorded winner is eligible at the first wait. The other end rejoins for a
second wait because its worker may still need to run. Both delivery paths
reproduced either order. This demonstrates progress for independent producers.
Filtering could deadlock if producing A depends on the guest first consuming B.

### Different providers and reused subtask handles

The driver links the same [guest](../tests/fixtures/p3-abi-thread/tasks.wat)
separately with a [record provider](../tests/fixtures/p3-abi-thread/record.wat)
that computes values and a [replay provider](../tests/fixtures/p3-abi-thread/replay.wat)
that takes values from the trace and delays A by an extra yield. The guest
also has a switch to allocate an extra private waitable set. This separates
the effect of changing the guest table from changing the provider. The three
raw handles in the test output are diagnostics excluded from replay input.

| Provider | Extra guest set | Handles for A, B, later A | Winner without filtering |
| --- | --- | --- | --- |
| Record | No | 2, 3, 3 | A |
| Record | Yes | 3, 4, 4 | A |
| Replay | No | 2, 3, 3 | B |
| Replay | Yes | 3, 4, 4 | B |

With identical handles the winner changed. With different handles the same
winner could be recovered. The test binds the two calls by position, selects
by forward lookup and checks the actual event by reverse lookup. It repeats
with labels (93, 17), (0, 4099) and (17, 93). All yield the same logical
result. The later A runs after the race bindings expire and reuses B's slot.
The later call has its own result position. Neither lookup direction needs
the expired race bindings.

Each run checks an immediate return, two STARTED calls and a subsequent call.
In two more variants either A or B parks on an empty set. The guest cancels
the loser and checks `CANCELLED_BEFORE_RETURNED` and an untouched result buffer.
Both providers acknowledge cancellation in a callback. In the late-cancellation
case the guest detaches the losing handle, yields twice and calls
`subtask.cancel` before consuming its notification. Cancellation returns
`RETURNED` with the regular result. The trace needs the outcome as well as
the request, even though the application always asks to cancel the loser.

A separate attempt using a suspended stackful worker timed out on this
toolchain. The callback experiments below use a different suspension point.

### Stream readiness, cancellation and EOF

The [stream fixture](../tests/fixtures/p3-abi-thread/stream.wat) writes two
items, then one, then closes. The driver tries all eight placements of a yield
before the three possible reads, with and without cancelling a pending first
read and retrying it. Each replay derives where to yield from the observed
blocked reads. All 16 runs reproduced values, status and readiness. There
were five distinct patterns excluding the initial cancellation.

| Blocked reads | Second read | Separate EOF read |
| --- | --- | --- |
| None | One item | Immediate |
| First | One item | Immediate |
| Second | One item and EOF | No |
| EOF | One item | Blocked |
| First and EOF | One item | Blocked |

The packed second result was either 16 (one item) or 17 (one item plus
DROPPED). Another read after 17 traps. Record the status and count together
for each attempt, including cancellation and retry. Replaying just three
items in order loses an observable branch. A yield only gives a worker an
opportunity to run. This small workload does not establish that one yield
can reproduce readiness with other competing tasks.

### Overlapping exports with identical arguments

The [overlap fixture](../tests/fixtures/p3-abi-thread/overlap.wat) starts
two calls to the same export on one instance. Both calls receive identical
arguments and must report STARTED before the driver collects either result.
Each starts a fetch and a stream read. The shim assigns entry positions L
and R, keeps separate buffers and tracks four live operation handles. A
waiter can only consume a completion once. The test checks the actual event
kind, handle, status and payload, then drains the remaining stream data.
Cleanup runs after the fourth delivery because the other call may still need
handles that the first finisher introduced.

Each call consumes two events. With private sets, each can receive only its
own events. With a shared set, either can receive any of the four. Each entry
in the following table names the **consumer** followed by the **source**.
For example, `L/R-fetch` means L consumed the completion of R's fetch.

| Sets | Run | First | Second | Third | Fourth |
| --- | --- | --- | --- | --- | --- |
| Either | Record | L/L-fetch | L/L-stream | R/R-fetch | R/R-stream |
| Private | Replay provider, uncontrolled | L/L-stream | R/R-fetch | R/R-stream | L/L-fetch |
| Shared | Replay provider, uncontrolled | L/L-stream | L/R-fetch | R/R-stream | R/L-fetch |

The two uncontrolled runs have the **same source order**. Recording just
that order would miss which invocation handled each fetch. Replay uses one
cursor over pairs of waiter and source. Only the indicated waiter joins the
selected handle and performs a real wait. Other callers yield until their
turn. This serializes delivery while producers can still run concurrently.
The shim checks the actual sequence against the plan in the driver.

For each set configuration we first replayed the observed recording under
the different provider. We then supplied synthetic plans covering the other
permutations. All 24 private-set plans passed. All 144 shared-set plans passed
(24 source orders times six choices of the two positions consumed by R).
These are feasible deliveries under the test's admission policy. They are
not a count of naturally observed schedules. The test rejects duplicate
sources, incorrect waiter counts and cross-owner private waits before entry.

The driver prints a compact hexadecimal sequence, starting with the least
significant digit. Sources 1 through 4 are L-fetch, L-stream, R-fetch and
R-stream respectively. Adding 8 denotes consumer R. Thus `cb21` is the
recording above. Only the delivery order varies in this fixture. Both
providers receive the same fixed test data.

### Cancellation at the return boundary

While the two exports overlap, R also starts two subcalls that have a result
ready and yield immediately before returning it. R requests cancellation as
soon as each reports STARTED. Both providers check that the next callback
actually receives `TASK_CANCELLED`. The fixture deliberately takes each legal
response once.

| Callback action | `subtask.cancel` result | Caller result buffer |
| --- | --- | --- |
| `task.cancel` | `CANCELLED_BEFORE_RETURNED` | Sentinel 999 retained |
| `task.return(33)` | `RETURNED` | 33 |

This distinguishes a request delivered to a callee that still returns from
a late request after the call has already resolved. The trace must retain
the actual terminal state and any value. The callback choices are scripted,
so this test measures the two outcomes without estimating their frequency.

### Early writes and late polls

The stream fixture's `probe` starts a blocked two-item read, keeping its
handle outside the set. The first poll always sees an empty set. The guest
then reads the first word of its destination, joins the handle and polls
again. The early case gives the writer one yield before the first poll.
The staging variant directs the read into reserved scratch space and copies
both words into the destination only on delivery.

| Writer | Destination of ABI read | Guest word after empty poll | Poll after join |
| --- | --- | --- | --- |
| Early | Guest buffer | 12 | STREAM_READ |
| Early | Scratch | 999 | STREAM_READ |
| Late | Guest buffer | 999 | Empty |
| Late | Scratch | 999 | Empty |

All four eventually delivered (12, 45). The two early rows have identical
poll results but different memory observations. The two late rows agree
with each other. The guest has no reason to distinguish those late rows.

One more control compares the early scratch row with a late writer. When
replay expects STREAM_READ, the shim tries the real poll. If empty, it waits
on the private set and returns the real event to the guest. The early and
late runs both produced `(999, 2, 12, 45)` for the word after the first empty
poll, the second guest poll's event code and the two transferred words. The
extra internal poll and wait do not advance the guest clock.

This guest has one reader, an independent writer and an async entry point.
The test checks the listed observations. It does not establish that an extra
suspension is invisible to a caller or another guest task in general.

### Remaining questions

- Can the shim establish that an internal wait preserves the enclosing
  caller's initial result? Test a nested async caller that starts a fallback
  on `STARTED` and a synchronous caller with and without an eligible worker.
  Compare with the guarantees proposed for [isolated policy execution](p3-event-selection.md#isolated-policy-execution).
- Scratch storage works for the two numeric words here. General staging
  needs a policy for allocation, ownership transfer, partial copies and
  cancellation. If the guest can observe intermediate writes during record,
  replay must reproduce those writes or stage in both modes.
- Yielding until a turn arrives relies on runtime progress. The producers
  here are independent. A selected completion that depends on another
  blocked guest continuation may require a different admission policy.
  Arbitrary concurrent joins, moves and drops remain untested.
- Entry positions distinguish identical invocations when the driver controls
  entry order. A general recorder still needs to correlate overlapping host
  requests with guest entry, return and task-local borrow scopes.

[threads and tasks]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#threads-and-tasks
[returning]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#returning
[blocking rules]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#blocking
[async import ABI]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#async-import-abi
