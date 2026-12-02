# Labels as linear bindings

## Motivation

A trace names each resource by a label, e.g. `#session-2` or `#borrow-counter-1`. It is
tempting to make the label the resource's handle number, as seen by the generated components
that record the trace. But those numbers don't describe the resource from the guest's point of
view:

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

What a label has to do is name one resource for as long as it crosses the boundary: from the
moment its owner hands it to the other side until it comes back or is dropped. That is a
binding, not a number.

So a label is a variable in a linear type system. It is bound when a resource first crosses the
boundary, and a move back to the owner or a drop consumes it. Between those two points, every
use of the label refers to the same resource. After it is consumed, the label can be bound
again. Labels are opaque: nothing is read from their text.

Conceptually, the label store simulates a global resource table for the whole component,
instead of the private resource table from the component model ABI spec for each subcomponent.
The benefit is that we have a global view of how handles are transferred across subcomponents.

## Terminology

All terms are relative to the **guest**, the main component. The **host** is everything else.
Replay, fuzz and dialog play the host. Record sits between the real host and the guest.

| Term | Meaning |
|---|---|
| τ | A resource type of the guest's world: its owner and its qualified WIT name. |
| owner(τ) | `Host` if τ is in an interface the guest imports, `Guest` if in one it exports. The owner creates and destroys the resources of τ. |
| handle value | A value of handle type in the trace: `#L` (own) or `#borrow-L` (borrow). |
| label L | The variable a handle value refers to. `#c` and `#borrow-c` both refer to `c`. |
| sender S | The side that sends a trace entry's values: the guest for `ImportArgs`, `ExportRet` and `ImportDrop`, the host for `ImportRet`, `ExportArgs` and `ExportDrop`. |
| identity ι | What names a resource in the run, the same for both sides. Among live resources of the same owner, identities are distinct, so `(τ, ι)` names a resource. |
| occurrence | A resource crossing the boundary inside a value: its type, own or borrow, its label (how the trace names it) and its identity (the resource in the run). Written `(#L, ι) : τ` or `(#borrow-L, ι) : borrow<τ>`. |

Both parts of τ matter. Its name tells apart resources of the same owner, including two with
the same short name, e.g. `counter` in two interfaces. Its owner tells apart the imported and
exported copies of one interface, which have the same name.

## The context Γ

```
Γ ::= ·
    | Γ, L : τ = ι       bound: held by the side that is not owner(τ)
    | Γ, L : &τ = ι      lent: owner(τ) = Host lent it to the guest for the current export call
```

- Labels in Γ are distinct. A binding requires `L ∉ dom(Γ)`, so a live label can't be bound
  again, whatever the owners: an imported and an exported resource never share a live label.
- Γ is **affine**: bindings may remain when the run ends, because resources don't have to be
  dropped.
- There is one Γ per run, shared by everything that plays the host.

## Judgments

```
Occurrence   Γ ⊢_S o ⊣ Γ′     S sent a value containing the occurrence o
Trace        Γ ⊢ t ⊣ Γ′       the trace entries t run from Γ to Γ′
```

Γ goes in on the left and Γ′ comes out on the right.

### Values and occurrences

A value crosses the boundary unchanged. The trace writes each resource in it as a handle value
`#L`, while the run has the resource itself, named by its identity ι. Pairing the two by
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

```
         owner(τ) = S    L ∉ dom(Γ)
Bind   ──────────────────────────────────────
         Γ ⊢_S (#L, ι) : τ ⊣ Γ, L : τ = ι

         owner(τ) = S = Host    L ∉ dom(Γ)
Lend   ────────────────────────────────────────────────────
         Γ ⊢_S (#borrow-L, ι) : borrow<τ> ⊣ Γ, L : &τ = ι

         owner(τ) ≠ S    Γ = Γ₀, L : τ = ι
Move   ────────────────────────────────────
         Γ ⊢_S (#L, ι) : τ ⊣ Γ₀

         owner(τ) ≠ S    (L : τ = ι ∈ Γ  or  L : &τ = ι ∈ Γ)
Borrow ─────────────────────────────────────────────────────────
         Γ ⊢_S (#borrow-L, ι) : borrow<τ> ⊣ Γ
```

**Owner invariant.** A label is bound only by its owner (`S = owner(τ)`) and used only by the
other side (`S ≠ owner(τ)`). The sender and τ select the rule for each occurrence, so Γ doesn't
need to store owners.

The remaining cases have no rule, so they are errors:

- the guest lending its own resource, which WIT can't express: host interfaces can't name the
  guest's resources;
- the host lending a resource of its own that the guest holds (`#borrow-L` with `L : τ ∈ Γ`);
- a move of a lent label.

### Modes

Every tool applies the same four rules, in one of three directions. In each, each half of an
occurrence is an input (⁺, known when a rule is applied) or an output (⁻, produced by it):

| Mode | L | ι | Answers |
|---|---|---|---|
| **Check** | ⁺ from the trace | ⁺ from the run | At most one: every premise is a test, and no answer is a divergence |
| **Synth** | ⁻ from Γ | ⁺ from the run | Move, Borrow: exactly one. Bind, Lend: any free label |
| **Elab** | ⁺ from the trace, or chosen | ⁻ from Γ(L), or a new resource | At most one, once L is known |

Each tool runs one mode for the values the guest sends (import arguments, export results,
`ImportDrop`) and one for the values the host sends (import results, export arguments,
`ExportDrop`):

| Tool | Guest sends | Host sends |
|---|---|---|
| **record** | Synth | Synth |
| **replay** | Check | Elab, L from the trace |
| **fuzz, dialog** | Synth | Elab, L chosen |

Record observes both sides and chooses nothing, so every identity comes from the run and every
label from Γ. Replay is record's inverse for the host's values: the trace gives the labels, and
Elab produces the identities. Fuzz and dialog choose the host's labels themselves: a free label
for a resource of the host's, and, for one of the guest's, a label bound at its type that the
call doesn't already use. With none, the call isn't made.

Three consequences:

- **Synth's Move and Borrow have exactly one answer** because identities are distinct per
  owner: finding L with `L : τ = ι ∈ Γ` is a reverse lookup with one result. So a trace that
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

```
           Γ ⊢_Host occ(args) ⊣ Γ₁     Γ₁ ⊢ t ⊣ Γ₂     Γ₂ ⊢_Guest occ(ret) ⊣ Γ₃
T-Export  ─────────────────────────────────────────────────────────────────────
           Γ ⊢ ExportArgs(f, args) · t · ExportRet(f, ret) ⊣ Γ₃ ∖ lent(Γ₃)
```

The host calls the guest's `f`. `t` is the entries of the imports the guest calls while `f`
runs. When the call returns, the bindings it lent are removed. A method's `self` is its first
argument, a borrow.

```
           Γ ⊢_Guest occ(args) ⊣ Γ₁      Γ₁ ⊢_Host occ(ret) ⊣ Γ₂
T-Import  ────────────────────────────────────────────────────
           Γ ⊢ ImportArgs(m, args) · ImportRet(m, ret) ⊣ Γ₂
```

The guest calls import `m`. The arguments are applied before the result, so the host may
return a new resource under the label of one that was just moved to it: in
`merge: static func(a: borrow<counter>, b: counter) -> counter`, the result can reuse b's
label.

```
          Γ ⊢_S (#L, ι) : τ ⊣ Γ₁  by Move     Γ₁ ⊢ t ⊣ Γ₂
T-Drop   ─────────────────────────────────────────────────
          Γ ⊢ Drop_S(#L) · t ⊣ Γ₂
```

A drop is a move to the owner, who destroys the resource. In `ImportDrop`, the guest drops a
resource of the host's, and `t` is empty: the host can't call back into the guest during the
drop. In `ExportDrop`, the host drops a resource of the guest's, and `t` is the entries of the
imports the guest's destructor calls. A drop is its own entry, with no return, and names an own
handle value.

```
          Γ ⊢_Guest occ(args) ⊣ Γ₁
T-Exit   ─────────────────────────────────────────   the run ends with the code recorded in args
          Γ ⊢ ImportArgs(wasi:cli/exit, args) ⊣ Γ₁

          · ⊢ t ⊣ Γ
T-Trace  ──────────   for any Γ (affine)
          ⊢ t
```

## Streams and futures

P3 streams and futures are labeled like resources (see
[Record and replay of WASI p3 components](p3-record-replay.md#labels)), at the type `stream` or
`future` of the side that made it, which keeps its writable end. WIT passes only readable ends,
so each crossing is an own occurrence, which Bind applies to: the owner sends it. Unlike a
resource, a stream has two ends, which are dropped apart, by either side, and the host's end
is a job's in the generated components, which applies the rules to the values it copies, and
consumes the label once it is done, as both ends are gone then. The jobs keep the label they
are given, rather than look it up, so Move and Borrow don't apply: an end handed back to the
side that made it isn't recognized as its own, and gets a new label.

## Future work

- **Concurrent export calls.** T-Export removes the lent bindings of one call at a time. With
  overlapping calls, each call needs its own scope of lent bindings.
