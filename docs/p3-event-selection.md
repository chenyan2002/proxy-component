# Component Model proposal for Canonical ABI virtualization

**Goal.** Let a parent component virtualize a child's interactions with the
runtime through composition. A parent can already supply implementations of
the child's WIT imports. It should also be able to supply a policy for the
Canonical ABI operations that determine when calls, transfers and tasks make
progress. The child's core modules, bindings and public WIT stay unchanged.

This is a design proposal. The [P3 experiments](p3-record-replay.md#experiments)
use hand-written guest shims on an existing runtime. They test individual
behaviors, not the proposed dispatch mechanism.

## Two interfaces to the guest

Suppose a guest calls `fetch` twice and waits for the first answer. A WIT
provider can choose the two values. The runtime can still return one call
immediately, allocate a subtask for the other, or choose between two pending
completions. A policy that only intercepts waits misses the first decision.

```text
                Parent composition
  ┌──────────────────────────────────────────────┐
  │ guest ─── typed WIT calls ───► provider      │
  │   │                              ▲           │
  │   │ canonical operations         │ private   │
  │   ▼                              │ work      │
  │ runtime ◄── decisions ───────► ABI policy    │
  └──────────────────────────────────────────────┘
```

The provider handles typed values and resources. The policy intercepts
operations, can perform isolated work, and delegates execution to the runtime
in the original guest context. The runtime validates the decision and
commits the operation. No trace format, logical clock or particular scheduler
is part of the contract.

| Use | Typed provider | ABI policy |
| --- | --- | --- |
| Record | Forward calls and capture payloads | Delegate normally and log actual outcomes |
| Replay | Supply recorded values | Reproduce initial states, transfers, waiter and event order |
| Fuzz | Generate type-correct values | Explore legal delays and alternate ready events |
| Dialog | Supply user-selected answers | Pause at selected boundaries and show operation metadata |
| Debug | Forward unchanged | Observe task lifetimes or stop before a particular operation |

## Opting in through composition

A new optional clause on component instantiation designates one policy for
the child. This is illustrative component text, not accepted WAT.

```text
(instance $app (instantiate $guest
  (with "service" (instance $provider))
  (canon policy (instance $policy))))
```

The parent may import the policy or compose it from another component.
The engine supplies the privileged runtime interface to that policy.
Validate the policy's interface and the identity of its runtime resource
type at instantiation. A missing designation preserves existing behavior
and incurs no policy calls. A designation applies to one instance. It does
not implicitly install the policy on dependencies or on the policy itself.

The engine redirects the designated operations to the policy even when
the guest never explicitly calls a built-in, as with a callback returning
WAIT. The policy runs its own canonical operations normally. Delegating the
intercepted operation bypasses that interception exactly once. Subsequent
guest operations still pass through the policy.

## Lifting async built-ins into WIT imports

The [Component Model explainer][waitables] gives approximate WIT signatures for
the waitable built-ins. Here is one way to express them as an actual import.
The status word retains the ABI encoding for each event kind. Dropping the
resource represents `waitable-set.drop`. Passing `none` to `join` detaches
an operation, and `none` from `poll` means no event.

```wit
package example:waitables;

interface scheduler {
    type operation = u64;
    record completion { source: operation, status: u32 }
    variant event {
        subtask(completion),
        stream-read(completion),
        stream-write(completion),
        future-read(completion),
        future-write(completion),
        task-cancelled,
    }
    resource waitable-set {
        constructor();
        wait: async func() -> event;
        poll: func() -> option<event>;
    }
    join: func(source: operation, target: option<borrow<waitable-set>>);
}

world guest { import scheduler; }
```

This WIT works for a scheduler that owns its operations. Replacing a guest's
built-ins with these imports requires more. In Component Model terminology,
`canon lift` exposes a core function as a component function. To call an
import from core Wasm the guest uses `canon lower`. Neither transfers the
caller's execution context to the provider.

For example, async lowering creates subtask 42 in the guest. The scheduler's
own `waitable.join(42, ...)` would look up 42 in the scheduler's table.
A WIT resource for the set solves only half of this problem. WIT has no
general value for the caller's pending subtask or writable stream end.
Likewise a numeric payload pointer designates memory in just one instance.
A separate async `wait` call can itself produce a subtask that requires
waiting, and a callback returning WAIT bypasses that import altogether.

## Policy and delegation

This WIT sketch uses existing syntax. The proposed semantics are the runtime
binding, automatic dispatch and isolation. The policy can have additional
ordinary imports for its own storage, data providers or diagnostics.

```wit
package example:canonical-policy;

interface runtime {
    type id = u64;
    enum kind { task, thread, set, subtask, stream-end, future-end }
    enum path { wait, poll, callback }
    enum suspension { yield, suspend, callback-yield }
    enum direction { read, write }
    record selection { target: id, via: path }
    record transfer { endpoint: id, dir: direction, count: u64 }
    record membership { member: id, target: option<id> }
    variant action {
        lower-async(u32),
        join(membership),
        select-event(selection),
        copy(transfer),
        cancel(id),
        drop-handle(id),
        backpressure(bool),
        task-return,
        task-cancel,
        relinquish(suspension),
        resume(id),
    }
    record request { serial: id, caller: id, asynchronous: bool, action: action }
    variant decision { native, select(id), empty, defer, immediate, pending }
    enum event-kind {
        subtask, stream-read, stream-write, future-read, future-write, task-cancelled,
    }
    record event { code: event-kind, source: option<id>, status: u32 }
    enum state {
        starting, started, returned, cancelled-before-started, cancelled-before-returned,
    }
    record call-result { status: state, handle: option<id> }
    enum copy-state { completed, dropped, cancelled }
    record progress { status: copy-state, count: u64 }
    variant outcome {
        done, blocked, call(call-result), copied(progress), delivery(option<event>),
    }

    resource operation {
        perform: func(how: decision);
    }
}

interface policy {
    use runtime.{id, kind, request, operation, outcome};
    bind: func(name: id, what: kind, parent: option<id>);
    intercept: async func(op: borrow<operation>, req: request);
    committed: func(serial: id, actual: outcome);
    retire: func(name: id);
}

world provider {
    import runtime;
    export policy;
}
```

### Identity and authority

- `bind` and `retire` bracket a live identity. The caller is the current
  guest thread, linked to its task by `parent`. An endpoint or subtask is
  associated with its introducing context. Numeric names are scoped to the
  policy binding. They cannot be used to dereference guest memory or invoke
  arbitrary built-ins. [Replay labels](p3-record-replay.md#extending-γ-to-async-operations)
  are one way to match identities across runs.
- `serial` correlates one request with its outcome, including a request
  that suspends while other requests complete. Each copy attempt has its
  own serial even when several attempts share an endpoint. The integer in
  `lower-async` identifies the guest import site. Its WIT signature and the
  endpoint kind determine how to interpret the operation. The
  `asynchronous` flag describes the original ABI option, independently
  of the policy hook's ability to suspend.
- Only `borrow<operation>` grants permission to delegate. The engine retains
  the original task, arguments, types, memory, canonical options, buffers and
  handle tables. A policy cannot retain the borrow after the hook returns,
  redirect a store into different guest memory or invent a live handle.

### Dispatch and commit

1. **Intercept.** Validate the guest operation's preconditions. Before any
   irreversible effect, create the request and call `intercept` in isolation.
   The hook can await private work. Its async lowering never allocates a
   subtask in the guest.
2. **Delegate.** The policy calls `op.perform(how)` exactly once. This submits
   a decision for execution when the hook returns. A second submission, a
   missing submission, or an invalid decision traps before execution. A
   trap in the hook discards any unexecuted submission. The
   policy cannot call the native operation, inspect its side effects and
   try again.
3. **Execute.** The runtime checks the decision and executes in the original
   context. A `defer` decision queues a retry without executing or committing.
   If the original operation legitimately blocks, end isolation and let
   eligible guest tasks run. Revalidate any outstanding selection before
   consuming an event. Hold no policy borrow or global lock across a guest wait.
4. **Report.** Perform the required memory writes, handle transitions and
   wakeups exactly once. Invoke `committed` with the actual outcome before
   resuming the guest. A trap here stops execution without rolling back
   effects. A native trap propagates directly. A pending call's later
   completion is a separate observation associated with its live subtask.

Separating submission from execution lets a policy delegate a real wait
without freezing the guest thread that must satisfy it. A minimal recorder
can correlate overlapping operations by serial.

```text
intercept(op, req):
    outstanding[req.serial] = log.begin(req)
    op.perform(native)

committed(serial, actual):
    log.finish(outstanding.remove(serial), actual)
```

## Operations and legal decisions

Every operation accepts `native`, which retains the normal ABI rules.
Other choices are constrained by the operation and its canonical options.
A decision requests a real transition. Returning an arbitrary status word
or a synthetic index would leave the runtime in the wrong state.

| Boundary | What the policy sees or controls |
| --- | --- |
| `canon lower async` | Intercept before exposing the result or allocating a guest subtask. Request `immediate` or `pending`. Report the actual initial state and optional handle. |
| `stream` and `future` reads and writes | Identify the endpoint, direction and requested count (one for a future). Request `immediate` or `pending` on asynchronous copies. Report progress, closure, cancellation or `blocked`. |
| Set creation, `waitable.join`, drops | Bind and retire objects, report membership changes and preserve the guest's logical set across temporary filtering. |
| Poll, wait, callback WAIT | Select a live member with `select(id)`, mask ordinary readiness with `empty` on a poll, or `defer` an eligible waiter. Report the actual event, source and ABI status, including an empty poll. |
| Subtask and copy cancellation | Intercept the request and report the actual outcome. A request can lose to a normal return or transfer. Preserve cancellation delivery and acknowledgement rules. |
| Task return, cancellation acknowledgement, backpressure | Observe the transition before publication and delegate it with the original task's authority. |
| Thread yield or suspension, callback YIELD and resumption | Observe the scheduling point. At admission, allow `defer` only where the runtime could legally choose another eligible continuation. Preserve mandatory handoffs. |

Creation and retirement use lifecycle notifications even for operations with
no scheduling decision. The table groups related built-ins. A binary proposal
would need to assign each operation and implicit continuation an exact dispatch
point, including its error and cancellation paths.

### Immediate and pending calls

A guest might start B only if A returns `STARTED`. An extra suspension
can therefore introduce a call even when the value of A is identical.
A policy must act before the guest can branch.

- **Immediate.** Prepare the answer privately where possible. Publish the
  real result and complete the associated ownership and borrow transitions
  before returning `RETURNED`. Do not allocate a guest-visible pending handle.
- **Pending.** Arrange for the provider to withhold publication before the
  call or copy can complete. Preserve a real pending operation that can be
  joined, cancelled or dropped according to the ABI. Keep `STARTING` and
  `STARTED` distinct. A policy requiring a specific one checks the reported
  outcome.

These decisions are constraints on execution. A provider may need to
cooperate, for example by staging typed data before writing it. If the
requested transition cannot be implemented legally, trap instead of
silently changing the guest's observations. Never rerun a side-effecting
call to obtain another outcome.

### Waiter and event selection

In the [shared-set experiment](p3-record-replay.md#overlapping-exports-with-identical-arguments),
two invocations L and R wait on the same set. To let L receive R's fetch,
`defer` R's wait and submit `select(R-fetch)` for L. Retry deferred
requests when progress makes them eligible. Each retry gets a fresh borrow
for the same serial. Advance the replay cursor only when `committed`
confirms the waiter and event. No other waiter can consume that event.

A wait can suspend until the selected member becomes ready. A poll can
return `empty` with ordinary events still pending, but cannot defer to another
guest task. A selected poll may use isolated progress. Neither filtering
nor deferral may suppress required cancellation or violate set membership.
A policy that defers every possible producer cannot make progress.

## Isolated policy execution

Suppose A polls for B and a provider worker still needs to publish B.
An ordinary wait could let C run and change memory before A resumes.
Even if C yields immediately, A's caller might already have seen A suspend.

**Guarantee.** Policy work may take time but must introduce no guest-visible
scheduling point. This applies to the policy's async hook, including work
it awaits. An operation that normally returns immediately must remain
immediate to its caller. The hook's ability to suspend is independent of
the guest operation's blocking rules.

1. Keep A's continuation and caller chain in place. Do not admit other
   guest continuations because the policy suspended.
2. Allow only the policy and explicitly associated private workers to make
   progress. The binding identifies the policy. The embedding must also
   identify permitted dependencies. Calling a component does not automatically
   grant it this privilege. Exclude guest re-entry and shared services that
   can publish unrelated effects.
3. Stage effects until their permitted publication point. This includes
   buffer writes, temporary handles, notifications and effects on resource
   lifetimes. Check cancellation and membership before committing.
4. Fail if the required private progress depends on guest execution or
   would expose a suspension. Detect quiescence or enforce a work limit
   to avoid an indefinitely stalled policy. When the guest operation
   itself may block, delegate it and leave isolation before waiting.

The [current blocking rules] already let a synchronous function suspend a
thread and run eligible ready threads in its own component instance. The
call traps if it cannot return and no eligible thread remains. Progress
across designated instances without exposing guest scheduling would be a
new runtime guarantee. The [internal-wait experiment](p3-record-replay.md#early-writes-and-late-polls)
demonstrates matching observations only for one reader and an independent
writer. The experiment also shows why hiding events alone is insufficient.
An early write can change a guest buffer before any event is visible.

## What would validate the design?

Use the existing [P3 fixtures](../tests/fixtures/p3-abi-thread/) as behavioral
oracles. The proposed mechanism should pass the following tests with the
guest-side shim removed.

- **Pass-through.** Compare no policy with a policy that always submits
  `native`. Preserve legal outcomes, traps, cancellation and borrow lifetimes,
  including a genuine wait that needs a sibling guest thread.
- **Isolation.** Delay a producer inside a policy hook. Check that a sentinel
  in guest memory stays unchanged until delivery, a sibling cannot run during
  private work and a parent does not start a fallback call. Repeat with a
  synchronous parent.
- **Selection.** Reproduce both waiters' event sequences under different
  allocation orders. Test direct waits, polls and callback WAIT, including
  repeated empty polls and a shared set.
- **Adversarial policies.** Reject a stale or foreign target, a second
  delegation, an unsupported decision and a private dependency on guest
  re-entry. Verify that the original operation is never executed twice.

## Cost and open design questions

An async policy invocation on every empty poll may be expensive. A runtime
could specialize uninstrumented instances and batch observations only where
doing so preserves their order and visibility. Staging may require copying
buffers that would otherwise be shared. Policy metadata also reveals guest
activity, so policy installation belongs to a trusted composition boundary.

- How should a composition declare eligible private workers, especially
  when a provider instance also serves other guests?
- Which typed transfers can be staged without extra copies, and how should
  a failed policy release temporary resources and borrowed values?
- How should an engine distinguish an intentionally paused debugger from a
  deadlocked policy? Which fairness guarantees must survive deferral?
- Which deterministic built-ins can bypass dispatch entirely? The initial
  scope is component-level scheduling and progress. Payloads remain typed
  WIT calls. Arbitrary core memory accesses, parallel data races and host
  preemption are outside this proposal.

[waitables]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Explainer.md#-waitable-setnew
[current blocking rules]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#blocking
