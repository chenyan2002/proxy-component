# Component Model proposal for Canonical ABI virtualization

**Proposal.** Let a parent designate a policy for the Canonical ABI
operations of one child instance. The runtime consults the policy before
the guest can observe an outcome, executes the operation in the guest's
context and reports the actual result. The guest's core modules, bindings
and public WIT stay unchanged.

A WIT provider can supply both answers to two calls to `fetch`. The guest
can still branch on whether the first call returned immediately, which
waiter resumed and which answer it received. Interception must cover all
three decisions, including implicit operations such as callback delivery.

This extension requires runtime support. The [P3 replay experiments](p3-record-replay.md#evidence-and-reproduction)
use a guest shim to test individual behaviors. Policy dispatch and
isolation remain unimplemented.

## Scope and assumptions

| Participant | Responsibility |
| --- | --- |
| Trusted parent | Choose the typed provider and policy, and identify any workers allowed to run privately. |
| WIT provider | Supply typed values, resources and stream data. Cooperate when publication must be delayed or made immediate. |
| ABI policy | Observe requests and outcomes. Request legal scheduling and publication decisions for the designated child. |
| Runtime | Preserve guest authority, validate decisions, isolate policy work and commit real transitions exactly once. |

The runtime supplies the policy with privileged access to operation
metadata. The parent must trust it with that information. The policy can
implement recording, replay, debugging, dialog or fuzzing. Trace formats, logical
clocks and scheduling strategies belong to the policy.

The scope is cooperative component execution. Arbitrary core memory
accesses, parallel data races and host preemption are outside it. The
policy cannot force a guest to produce data without running the guest,
undo an observable write or turn an illegal transition into a legal one.

## Opting in through composition

An optional instantiation clause designates the policy. The following
illustrates the proposed syntax and requires an extension to component text.

```text
(instance $app (instantiate $guest
  (with "service" (instance $provider))
  (canon policy (instance $policy))))
```

The parent may import or compose the policy. At instantiation the engine
validates its interface and the identity of the runtime's operation resource.
An instance without a designation retains native behavior and incurs no
policy calls. The designation applies only to this child. Dependencies
and the policy's own operations retain their usual behavior.

The engine redirects covered operations automatically. Delegating an
operation bypasses interception for that execution only. Later guest
operations, including callback instructions and resumptions, still pass
through the policy.

## Policy and delegation

The WIT sketch expresses the interface using current syntax. Binding the
runtime import, dispatching hooks and isolating their execution require
engine support.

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

- `bind` and `retire` bracket a live identity scoped to this policy binding.
  The caller is the guest thread. Its parent identifies the task. A subtask
  or endpoint is associated with its introducing context. IDs grant no
  access to guest memory or arbitrary built-ins. A replay policy can map
  them to [logical labels](p3-record-replay.md#extending-γ-to-async-operations).
- `serial` associates one request with its outcome across suspension and
  interleaving. Each new copy attempt has its own serial. The integer in
  `lower-async` identifies an import site. The original WIT signature,
  endpoint type and ABI options determine how to interpret a request.
- Only `borrow<operation>` authorizes delegation, and only during the
  hook. The engine retains the guest's task, arguments, types, canonical
  options, memory, buffers and handle tables. A policy cannot substitute
  another memory or invent a live handle.

### Dispatch and commit

1. **Intercept.** Validate the guest operation's preconditions before any
   irreversible effect. Run `intercept` in isolation. Its async lowering
   must never allocate a subtask in the guest.
2. **Submit.** The policy calls `op.perform(how)` exactly once. This queues
   a decision until the hook returns. A missing, repeated or invalid
   submission traps before execution. A hook trap discards the submission.
3. **Execute.** Validate the decision in the original context. A legal
   `defer` queues a retry with the same serial and a fresh borrow, without
   executing the operation. If a genuine guest wait must block, end
   isolation and allow eligible guest work. Hold no policy borrow or
   global lock across that wait. Revalidate the selection on resumption.
4. **Commit.** Apply writes, handle transitions and wakeups once. Call
   `committed` with the actual outcome before returning control to the
   guest. A trap here stops execution without rolling back effects. A native
   trap propagates directly. Later completion of a pending operation is
   a separate observation associated with its live handle.

A recorder submits `native` and correlates the actual result by serial.
A replay policy checks that result before advancing its cursor. Neither
can inspect native side effects and then retry the operation.

## Operations and legal decisions

Every operation accepts `native`. Other choices constrain what the runtime
may execute. If it cannot realize the requested transition legally, it
must trap before exposing a different result.

| Boundary | Policy authority and required outcome |
| --- | --- |
| `canon lower async` | Request `immediate` or `pending` before publication or subtask allocation. Report the initial state and optional handle. |
| Stream and future copies | Identify the end, direction and requested count. For async copies allow `immediate` or `pending`. Report `blocked` or the actual status and count. |
| Creation, `waitable.join` and drops | Report identities and membership changes. Maintain logical membership across temporary filtering. |
| Wait, poll and callback WAIT | Select a live member with `select(id)`, mask ordinary readiness with `empty` on a poll or `defer` an eligible waiter. Report the actual delivery or empty poll. |
| Subtask and copy cancellation | Observe the request and actual result, including a competing return or a partial transfer. A blocked cancellation retains the operation until its later event. |
| Task return, cancellation acknowledgement and backpressure | Observe the transition before publication and delegate it under the task's authority. |
| Thread yield, suspension, callback YIELD and resumption | Observe the scheduling point. Allow deferral only where another eligible continuation may legally run. Preserve mandatory handoffs. |

### Immediate and pending calls

An immediate call must publish the real result, complete ownership and
borrow transitions and return `RETURNED` without a pending guest handle.
For a pending call or copy, withhold publication early enough to preserve
a real waitable the guest can join or cancel. Keep `STARTING` and `STARTED`
distinct. A policy requiring one of them checks the actual outcome.
The provider may need to stage data before either decision takes effect.

### Waiter and event selection

If L and R share a set and L must receive R's fetch, defer R's wait and
submit `select(R-fetch)` for L. Protect that selection from other waiters.
Retry deferred requests when progress makes them eligible. A wait may
suspend for the selected member. A poll may hide ordinary readiness or
use isolated progress, but cannot defer to another guest task. Neither
filtering nor deferral can suppress mandatory cancellation or violate
set membership.

## Isolated policy execution

**Guarantee.** Waiting for policy work must introduce no guest-visible
scheduling point. If a policy pauses a poll while preparing an answer,
the caller must see the same immediate return and a sibling must gain no
opportunity to change memory merely because the hook suspended.

- Keep the guest continuation and its caller chain in place. Only the
  policy and explicitly designated private workers may progress. Exclude
  guest re-entry and services that can publish unrelated effects.
- Stage guest-visible writes, temporary handles, notifications and changes
  to resource lifetimes until publication is legal. Validate membership
  and cancellation before committing.
- Fail if private work needs guest execution or would expose a suspension.
  Detect quiescence or bound the work. When the guest operation itself
  can block, delegate it and leave isolation before waiting.

The [current blocking rules] let eligible threads in a synchronous
callee's own instance run while its thread is suspended. The call traps
if it cannot return and no eligible thread remains. Isolated progress
across designated instances would require a new runtime guarantee.

## Limitations and open questions

- **Dispatch coverage.** The sketch groups related operations. A binary
  proposal must specify the exact hook for every explicit operation,
  implicit continuation, trap and cancellation path.
- **Cancellation timing.** The policy can observe cancellation outcomes.
  How can it request a [delayed result](p3-record-replay.md#reconcile-cancellation-and-ownership)
  when the native operation would resolve immediately?
- **Dependencies and progress.** How does a parent declare eligible
  private workers when a provider serves multiple guests? Which fairness
  rules survive deferral? How does an engine distinguish a debugger pause
  from deadlock?
- **Cost and cleanup.** An async hook per empty poll and extra payload
  copies may be expensive. Which deterministic operations can bypass
  dispatch? When can the engine batch observations or avoid copies while
  preserving visibility? Who releases staged resources on failure?

An implementation should run the [P3 fixtures](../tests/fixtures/p3-abi-thread/)
without the guest shim. Compare `native` delegation with uninstrumented
execution, including traps, cancellation and borrow lifetimes. Exercise
pending and immediate calls under synchronous and async parents, shared
waiters, callback delivery and early writes. Reject stale or foreign
targets, duplicate delegation and private work that requires guest re-entry.

## Why ordinary WIT imports are insufficient

The [Component Model explainer][waitables] gives approximate WIT signatures
for waitables. A scheduler that owns its operations could expose this
interface. Dropping the resource drops the set, `join` with `none` detaches
a member and `poll` returns `none` for an empty set.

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

`canon lift` exposes a core function as a component function. Core Wasm
calls an imported function through `canon lower`. Neither transfers the
caller's execution context. If lowering created subtask 42 in the guest,
a scheduler calling `waitable.join(42, ...)` would look up 42 in its own
table. WIT cannot pass the caller's pending subtask or writable stream end
as a general value. A pointer similarly names memory in only one instance.
An async `wait` import can create another subtask to wait for, and a
callback returning WAIT bypasses that import entirely. These are the
reasons for runtime delegation under the original guest's authority.

[waitables]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Explainer.md#-waitable-setnew
[current blocking rules]: https://github.com/WebAssembly/component-model/blob/main/design/mvp/Concurrency.md#blocking
