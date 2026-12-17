# Labels as linear bindings

## Motivation

A trace names each resource by a label, e.g. `#session-2` or `#borrow-counter-1`, and each of
the guest's tasks, subtasks and threads too, e.g. `#task-1` or `#subtask-3`. It is tempting to
make the label a handle number, as seen by the generated components that record the trace. But
those numbers don't describe the resource from the guest's point of view:

- **The guest's handles aren't visible.** The generated components sit beside the guest, and
  each has its own handle table. Neither is the guest's.
- **Two tables, two numberings.** Imported and exported resources are numbered in different
  tables, so the same number, and with the same short name the same label, can name two live
  resources.
- **Numbers depend on everything else in a table**, including, in P3, subtasks, streams and
  futures. Replay runs different components, or a different build of the guest, so it can't
  reproduce them.
- **Numbers are reused.** Once a handle is freed, its number can name a new resource, so a
  number alone doesn't say which resource a use refers to, or whether it is still live.
- **Some modes have no recording.** Fuzz and dialog invent the host's values, so there are no
  numbers to copy, yet they need labels just as consistent.

The guest's tasks, subtasks and threads have the same problems, and one more: only the guest
numbers them. Its hooks see a thread index or a subtask handle in one of its instances. The
proxies have objects of their own for the same calls, in their own tables, and nothing relates
the two numberings.

What a label has to do is name one thing for as long as it crosses the boundary: a resource
from the moment its owner hands it to the other side until it comes back or is dropped, a call
from its start until its result reaches the guest. That is a binding, not a number.

So a label is a variable in a linear type system. It is bound when its thing first crosses the
boundary, and consumed when it ends: a move back to the owner or a drop for a resource, the
return of a call or the exit of a task. Between those two points, every use of the label refers
to the same thing. After it is consumed, the label can be bound again. Labels are opaque:
nothing is read from their text.

Conceptually, the label store simulates a global table for the whole component, instead of the
private tables from the component model ABI spec for each subcomponent. The benefit is that we
have a global view of how handles are transferred across subcomponents.

## Terminology

All terms are relative to the **guest**, the main component. The **host** is everything else.
Replay, fuzz and dialog play the host. Record sits between the real host and the guest.

| Term | Meaning |
|---|---|
| τ | What a label is bound to, its kind: a resource type of the guest's world (its owner and its qualified WIT name), one of the guest's objects, `task`, `subtask` or `thread`, or a `stream` or `future`. A stream's payload type is not part of τ: every site that meets an end knows it statically. |
| owner(τ) | For a resource type, `Host` if τ is in an interface the guest imports, `Guest` if in one it exports. The owner creates and destroys the resources of τ. |
| handle value | A value of handle type in the trace: `#L` (own) or `#borrow-L` (borrow). |
| label L | The variable a handle value refers to. `#c` and `#borrow-c` both refer to `c`. |
| sender S | The side that sends a trace entry's values: the guest for `Call`, `ExportRet` and `GuestDrop`, the host for `Ret`, `Deliver`, `Export` and `HostDrop`. |
| location ι | Where a bound thing is in the run, one of four. A **proxy handle**, for a resource: the proxy's number for it. A **guest handle**, for a subtask: its index in a guest instance's handle table. A **thread index**, for a task (its implicit thread) or a thread: its index in a guest instance's thread table. An **end pair**, for a stream or future: where each of its two ends is (see [Streams and futures](#streams-and-futures)). Only an end pair changes while its label is bound; the others stay put for the binding's life. A guest handle, whether a subtask's or a stream end's, or a thread index is the location of one live binding. A proxy handle names one resource of its type, which has two labels if the host sent it twice. |
| task T | The guest's side of one export call. A subtask or thread runs in one, and a lend is made to one. |
| object | A task, subtask or thread: the guest's own, numbered in its tables, and never in a value. |
| stream S | The stream or future the guest is a party to, with a **readable** and a **writable end** (the end kinds). A relay's own stream to the outside is never bound: S is the guest's stream, whether the guest made it or the proxy did, to relay one the host made. |
| occurrence | A resource crossing the boundary inside a value: its type, own or borrow, its label (how the trace names it) and its location (where the resource is in the run). Written `(#L, ι) : τ` or `(#borrow-L, ι) : borrow<τ>`. |

Both parts of a resource type matter. Its name tells apart resources of the same owner,
including two with the same short name, e.g. `counter` in two interfaces. Its owner tells apart
the imported and exported copies of one interface, which have the same name.

## The context Γ

```
Γ ::= ·
    | Γ, L : τ = ι          a resource held by the side that is not owner(τ), or a task
    | Γ, L : &τ = ι @ T     a resource that owner(τ) = Host lent to the guest's task T, until T returns
    | Γ, L : τ = ι @ T      a subtask or thread, of the task T it runs in
    | Γ, L : τ = ⟨r, w⟩     a stream or future, at the pair of where its readable and writable ends are, or – once dropped
```

Every binding has one shape: its kind τ, its location ι, and the task `@ T` it belongs to. The
location is attached where it becomes visible, so it may not be known yet, written `ι = ?`:

- Elab binds `L : τ = ?` before the resource is made, and its location is attached once it is.
- An object is bound `L : τ = ?` when the forwarding code sees its call, and its guest handle
  or thread index is attached when a hook first sees it. A subtask that returns at once never gets one.

Further:

- Labels in Γ are distinct, whatever they are bound to. A binding requires `L ∉ dom(Γ)`, so a
  live label can't be bound again: an imported and an exported resource never share a live
  label, nor does a resource with a task.
- A fresh label is τ's prefix, a resource's short name or the object's kind, and the next
  value of a counter for that prefix, which is never reused: `counter-3`, `task-1`. Binding a
  label of that form, e.g. from a trace, advances the counter past it.
- Γ is **affine**: bindings may remain when the run ends, because resources don't have to be
  dropped.
- There is one Γ per run, shared by everything that plays the host. In the P3 layer it is the
  proxy runtime's (see [p3-thin-abi.md](p3-thin-abi.md)).

## Judgments

```
Occurrence   Γ ⊢_S o ⊣ Γ′     S sent a value containing the occurrence o
Trace        Γ ⊢ t ⊣ Γ′       the trace entries t run from Γ to Γ′
```

Γ goes in on the left and Γ′ comes out on the right.

### Values and occurrences

A value crosses the boundary unchanged. The trace writes each resource in it as a handle value
`#L`, while the run has the resource itself, at its location ι. Pairing the two by
position gives the value's occurrences, `occ(value)`, in print order. The WIT type fixes where
those positions are and whether each is own or borrow. A value applies its occurrences to Γ
from left to right:

```
                     Γ ⊢_S o ⊣ Γ₁    Γ₁ ⊢_S ō ⊣ Γ₂
Γ ⊢_S · ⊣ Γ        ──────────────────────────────────
                     Γ ⊢_S o · ō ⊣ Γ₂
```

The rest of the value contains no resources, so Γ doesn't see it: it must equal the trace's.

### Resource rules

An occurrence is sent in a task T, the task of the trace entry.

```
         owner(τ) = S    L ∉ dom(Γ)
Bind   ──────────────────────────────────────
         Γ ⊢_S (#L, ι) : τ ⊣ Γ, L : τ = ι

         owner(τ) = S = Host    L ∉ dom(Γ)
Lend   ────────────────────────────────────────────────────────
         Γ ⊢_S (#borrow-L, ι) : borrow<τ> ⊣ Γ, L : &τ = ι @ T

         owner(τ) ≠ S    Γ = Γ₀, L : τ = ι
Move   ────────────────────────────────────
         Γ ⊢_S (#L, ι) : τ ⊣ Γ₀

         owner(τ) ≠ S    (L : τ = ι ∈ Γ  or  L : &τ = ι @ T′ ∈ Γ)
Borrow ───────────────────────────────────────────────────────────────
         Γ ⊢_S (#borrow-L, ι) : borrow<τ> ⊣ Γ
```

**Owner invariant.** A label is bound only by its owner (`S = owner(τ)`) and used only by the
other side (`S ≠ owner(τ)`). The sender and τ select the rule for each occurrence, so Γ doesn't
need to store owners.

The remaining cases have no rule, so they are errors:

- the guest lending its own resource, which WIT can't express: host interfaces can't name the
  guest's resources;
- the host lending a resource of its own that the guest holds (`#borrow-L` with `L : τ ∈ Γ`);
- a move of a lent label;
- a use of a label whose resource isn't made yet (`L : τ = ?`).

When Elab makes a new resource, its Bind concludes `L : τ = ?` instead, and leaves ι to Attach
below.

### Locations

A location is attached after its label is bound, whatever τ, and keeps the binding's `@ T` if
it has one:

```
         Γ = Γ₀, L : τ = ? @ T    ι fits τ    ι is the guest's ⇒ ι ∉ Γ₀
Attach ─────────────────────────────────────────────────────────
         Γ ⊢ attach L = ι ⊣ Γ₀, L : τ = ι @ T
```

ι fits τ when it is a proxy handle for a resource, a guest handle for a subtask, a thread
index for a task or thread, and an end pair for a stream or future. An end pair is not
attached: Open S binds it, and its ends are placed one at a time (below). The guest's
locations are unique because it reuses a thread index or a handle only once its object is
gone. So a hook's `(instance, thread index)` names one live task or thread, and through `@ T`
the task every entry runs in. Proxy handles are not: Bind may give one resource a second label.

### Object rules

Objects never occur in values. The trace names them in its own fields, the `task` of every
entry and the `subtask` of a call, and the proxy runtime applies these rules directly:

```
         L ∉ dom(Γ)    (τ = task, no T;  τ = subtask or thread, T : task ∈ Γ)
Open   ───────────────────────────────────────────────────────────────────────
         Γ ⊢ open L : τ @ T ⊣ Γ, L : τ = ? @ T

         Γ = Γ₀, L : τ = ι @ T    τ is an object
Close  ──────────────────────────────────────────   ι may be ?
         Γ ⊢ close L ⊣ Γ₀
```

A task is opened by its `Export` and closed at its exit, which can come after its `ExportRet`.
A subtask is opened by its `Call` and closed by its `Ret` or `Deliver`. A thread is opened at
its creation and closed at its exit. When the location is known at once, as a spawned thread's
index is, Open and Attach are one step.

### Streams and futures

A stream or future S is bound like an object, by the runtime and never by a resource rule. Its
location is an end pair `⟨r, w⟩`, where each of its ends is now, and unlike every other
location it moves: the guest's handle for an end changes whenever the end leaves the guest or
arrives, and the proxy renumbers its own whenever it moves. So its label is its only stable
name. Each end, while it exists, has a place, and is `–` once dropped:

```
place ::= guest(h)     in the guest, at its handle h, in the same table as subtasks'
        | out          out of the guest: held by a relay, an endpoint, or a value in flight
```

S is in no task: it outlives the call it crosses in, as a response body is written after
`handle` returns. Its label lasts until both ends are dropped. The proxy's handle for an end is
renumbered whenever the end moves between tables, so Γ keeps only the guest's; the relay or the
endpoint that holds the proxy's end keeps the label.

```
          L ∉ dom(Γ)    τ = stream or future
Open S  ──────────────────────────────────────
          Γ ⊢ open L : τ ⊣ Γ, L : τ = ⟨out, out⟩

          Γ = Γ₀, L : τ = ends    ends(e) = out    h ∉ Γ₀
Place   ─────────────────────────────────────────────────
          Γ ⊢ place L.e = h ⊣ Γ₀, L : τ = ends[e ↦ guest(h)]

          Γ = Γ₀, L : τ = ends    ends(e) = guest(h)
Leave   ──────────────────────────────────────────────
          Γ ⊢ leave h ⊣ Γ₀, L : τ = ends[e ↦ out]

          Γ = Γ₀, L : τ = ends    ends(e) = out    ends′ = ends[e ↦ –]    ends′ ≠ ⟨–, –⟩
Drop    ──────────────────────────────────────────────────────────────────────────────
          Γ ⊢ drop L.e ⊣ Γ₀, L : τ = ends′

          Γ = Γ₀, L : τ = ends    ends(e) = out    ends[e ↦ –] = ⟨–, –⟩
Last    ──────────────────────────────────────────────────
          Γ ⊢ drop L.e ⊣ Γ₀
```

`h ∉ Γ₀` is the guest-handle uniqueness of Attach, over subtasks' handles and the handles
ends are at now together. A wait's event on h, and a view's slot, find S through the
end at h. Where
the rules apply:

- **The proxy gives the guest an end** (an import result, an export argument): the forwarding
  code opens L, or the relay does for a stream it makes to relay the host's, and the view at
  the lowering or lift places the end at the guest's handle.
- **The guest makes a stream** (`stream.new`, `future.new`): Open, then Place of both ends.
- **The guest sends an end** (an import argument, an export result): the view finds L by the
  handle, and Leave takes the end out. The trace names L.
- **An end moves between nested guest instances:** Leave in the caller's instance at its
  lowering, Place in the callee's at its lift.
- **The guest drops an end:** Leave, then Drop, at the drop's `before` hook, so that the guest
  can reuse h in the same turn. The relay or endpoint's drop of its own end is Drop alone.
- **A wait or poll returns a stream or future event** on h: the end at h names its source,
  whatever its payload type.

A trace names S only by its label, `#stream-N` or `#future-N`. Its ends are a runtime fact:
they never appear in the trace, and replay recomputes them from the guest's own handles.

### Modes

Every tool applies the same four resource rules, in one of three directions. In each, each half
of an occurrence is an input (⁺, known when a rule is applied) or an output (⁻, produced by it):

| Mode | L | ι | Answers |
|---|---|---|---|
| **Check** | ⁺ from the trace | ⁺ from the run | At most one: every premise is a test, and no answer is a divergence |
| **Synth** | ⁻ from Γ | ⁺ from the run | Move, Borrow: exactly one. Bind, Lend: any free label |
| **Elab** | ⁺ from the trace, or chosen | ⁻ from Γ(L), or a new resource, attached to L | At most one, once L is known |

Each tool runs one mode for the values the guest sends (import arguments, export results,
`GuestDrop`) and one for the values the host sends (import results, export arguments,
`HostDrop`):

| Tool | Guest sends | Host sends |
|---|---|---|
| **record** | Synth | Synth |
| **replay** | Check | Elab, L from the trace |
| **fuzz, dialog** | Synth | Elab, L chosen |

Record observes both sides and chooses nothing, so every location comes from the run and every
label from Γ. Replay is record's inverse for the host's values: the trace gives the labels, and
Elab produces the locations. Fuzz and dialog choose the host's labels themselves: a free label
for a resource of the host's, and, for one of the guest's, a label bound and made at its type
that the call doesn't already use. With none, the call isn't made.

Objects follow the same split: record opens them under fresh labels, replay under the trace's.

Three consequences:

- **Synth's Move and Borrow have exactly one answer** because locations are distinct per
  type: finding L with `L : τ = ι ∈ Γ` is a reverse lookup with one result. So a trace that
  record writes never has two live resources under one label.
- **Labels are chosen before the rules apply.** Fuzz and dialog first build a call's values in
  trace form, choosing labels without changing Γ, and only then apply the rules, as replay
  does. A call that can't be built changes nothing, and what they write is exactly the trace.
- **Check exists so that nothing has to be unified.** Synthesizing the guest's result and then
  comparing it with the trace would need a placeholder for each label not bound yet, i.e. a
  unification variable. Checking against the trace supplies those labels as inputs instead.

### Trace rules

The trace rules are a grammar over trace entries. Record produces a trace from a real run.
Replay parses a given trace, with the guest's behavior as the oracle. Fuzz and dialog run the
grammar as a generator. So the traces all three write are valid by construction.

Every entry names its task, `@ T`. The rules below are a task's own entries, in order. Entries
of tasks that run at the same time interleave, in the order the guest observed them, and each
applies to the one Γ.

```
           Γ ⊢ open T : task ⊣ Γ₀    Γ₀ ⊢_Host occ(args) ⊣ Γ₁    Γ₁ ⊢ t ⊣ Γ₂    Γ₂ ⊢_Guest occ(ret) ⊣ Γ₃
T-Export  ─────────────────────────────────────────────────────────────────────────────────────────────
           Γ ⊢ Export(f, args) @ T · t · ExportRet(ret) @ T ⊣ Γ₃ ∖ lent(T)
```

The host calls the guest's `f`, in a new task T. `t` is the entries of T while `f` runs. When it
returns, the bindings lent to T are removed. T itself is closed at its exit, which may come
later. A method's `self` is its first argument, a borrow.

```
           Γ ⊢ open L : subtask @ T ⊣ Γ₀    Γ₀ ⊢_Guest occ(args) ⊣ Γ₁    Γ₁ ⊢ t ⊣ Γ₂
           Γ₂ ⊢_Host occ(ret) ⊣ Γ₃    Γ₃ ⊢ close L ⊣ Γ₄
T-Import  ──────────────────────────────────────────────────────────────────────────────
           Γ ⊢ Call(L, m, args) @ T · t · R(L, ret) @ T ⊣ Γ₄
```

The guest calls import `m` from task T, under the subtask label L. `R` is `Ret` when the result
reached the guest at the call site, and `Deliver` when it got it from a wait, a poll or a
callback; `t` is T's entries in between, empty for a `Ret`. The arguments are applied before
the result, so the host may return a new resource under the label of one that was just moved to
it: in `merge: static func(a: borrow<counter>, b: counter) -> counter`, the result can reuse
b's label.

```
          Γ ⊢_S (#L, ι) : τ ⊣ Γ₁  by Move     Γ₁ ⊢ t ⊣ Γ₂
T-Drop   ─────────────────────────────────────────────────
          Γ ⊢ Drop_S(#L) · t ⊣ Γ₂
```

A drop is a move to the owner, who destroys the resource. In `GuestDrop`, the guest drops a
resource of the host's in its task, and `t` is empty: the host can't call back into the guest
during the drop. In `HostDrop`, the host drops a resource of the guest's outside of any task,
and `t` is the entries of the imports the guest's destructor calls. A drop is its own entry,
with no return, and names an own handle value.

```
          Γ ⊢_Guest occ(args) ⊣ Γ₁
T-Exit   ──────────────────────────────────────────   the run ends with the code recorded in args
          Γ ⊢ Call(L, wasi:cli/exit, args) @ T ⊣ Γ₁

          · ⊢ t ⊣ Γ
T-Trace  ──────────   for any Γ (affine)
          ⊢ t
```

## Future work

- **P3 futures and streams** have Γ's bindings and rules ([above](#streams-and-futures)), but
  no tool uses them yet: the views, the relays and the trace lines come with step 3 of
  [p3-thin-abi.md](p3-thin-abi.md).
- **Fuzz and dialog** reach Γ through `proxy:util/gamma` with no task, so their lends fail
  until they run on the runtime. Record and replay lend to the export call's task, which the
  exports proxy names while it takes the call's arguments; the runtime ends the task's lends at
  its `ExportRet`. Γ rejects a lend to a label that is not a live task.
- **Task, subtask and thread labels** cross the WIT boundary as strings. Inside the runtime they
  have one type per kind, which only Γ's answers make, and the labels the proxies name are
  looked up among those the runtime holds: an export is of a task `open-export` opened, and an
  `export-ret` of an export call that has not returned.
