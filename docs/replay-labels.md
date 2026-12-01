# Labels as linear bindings

Status: implemented.

## Motivation

A trace names each resource by a label, e.g. `#session-2` or `#borrow-counter-1`. It is
tempting to make the label the resource's handle number, as seen by the generated components
that record the trace. But those numbers don't describe the resource from the guest's point of
view:

- **The guest's handles aren't visible.** The generated imports and exports components sit
  beside the guest, and each has its own handle table. Neither is the guest's, so the number
  either one sees isn't the guest's handle for that resource.
- **Two tables, two numberings.** Imported resources are numbered in the imports component's
  table, and exported ones in the exports component's. Numbers are unique within a table but
  not across the two. An imported and an exported resource can get the same number, and with
  the same short name, the same label for two live resources.
- **Numbers depend on everything else in a table.** A handle's number depends on what else that
  table has allocated and freed, including, in P3, subtasks, streams and futures. Replay runs
  different components, whose tables fill differently, so it can't reproduce the numbers. Nor
  can it when it replays a trace against a different build of the guest.
- **Numbers are reused.** Once a handle is freed, its number can name a new resource. A
  number by itself doesn't say which resource a later use refers to, or whether that resource
  is still live.
- **Some modes have no recording.** Fuzz and dialog invent the host's values, so there are no
  handle numbers to copy, yet they need labels that refer to resources just as consistently.

What a label has to do is name one resource for as long as it crosses the boundary: from the
moment its owner hands it to the other side until it comes back or is dropped. That is a
binding, not a number.

This design treats a label like a variable in a linear type system. A label is bound when a
resource first crosses the boundary. A move back to the owner or a drop consumes it. Between
those two points, every use of the same label refers to the same resource. After it is
consumed, the label can be bound again.

Labels are opaque names: no mode reads anything from their text, and only Γ knows them. Record, replay, fuzz and
dialog share Γ and its rules. They differ only in where labels come from: record and fuzz and
dialog take them from Γ, and replay reads them from the trace. Replay, fuzz and dialog also
share the mocks and the conversion functions.

## Terminology

All terms are relative to the **guest**, the main component. The **host** is everything else.
Replay, fuzz and dialog play the host. Record sits between the real host and the guest.

| Term | Meaning |
|---|---|
| τ | A resource type of the guest's world, identified by owner(τ) and its qualified WIT name (see [Resource types](#resource-types)). |
| owner(τ) | `Host` if τ is in an interface the guest imports, `Guest` if in one it exports. The owner creates and destroys the resources of τ. |
| handle value | A WAVE value of handle type: `#L` (own) or `#borrow-L` (borrow). |
| label L | The variable a handle value refers to: the handle value without `#` and `borrow-`. `#c` and `#borrow-c` both refer to `c`. |
| sender S | The side that sends a trace entry's values: the guest for `ImportArgs`, `ExportRet` and `ImportDrop`, the host for `ImportRet`, `ExportArgs` and `ExportDrop`. |
| identity ι | A `u32` that names a resource. Both sides refer to a resource by the same identity. Γ maps each label to an identity, and nothing else stores the label. |
| occurrence | A resource crossing the boundary inside a value: its type τ, own or borrow, its label L (how the trace names it), and its identity ι (the resource in the run). Written `(#L, ι) : τ` or `(#borrow-L, ι) : borrow<τ>`. |

**Identities** have one requirement: among live resources with the same owner, identities are
distinct. Imported and exported resources are separate identity spaces, so `(τ, ι)` names a
resource, but ι alone doesn't. How identities are assigned is covered under
[Code generation](#identities).

### Resource types

In WIT, τ is a `resource-type`: its owner, and its qualified WIT name.

```wit
enum owner { host, guest }
record resource-type { owner: owner, name: string }   // e.g. { guest, "test:guest/api@0.1.0.session" }
```

Γ needs both parts.

**The owner alone is enough for:**

- `label-of`: identities are distinct per owner, so the owner and ι name a resource.
- Check of an imported τ: a resource of another imported type has a different identity, so
  the identity comparison already fails. The name only improves the error message.

**The name is also needed for exported types:**

- **The host's `drop #L`.** The trace gives only a label, so Γ is what says which type's
  destructor to run.
- **`live(τ)` in fuzz and dialog.** A `session` argument needs the live `session` labels, not
  every live guest resource.
- **Elab's type check.** If the trace uses a label bound at `session` where a `widget` is
  expected, the host would pass a session to the guest as a widget. The runtime would
  trap, with no label in the message. With the name, Γ reports
  `#L is bound at session, used at widget`. When the short names are the same, the message
  gives the qualified names and owners.

`fresh(τ)` uses only the short name, the last part of `name`, to make readable labels, e.g.
`counter-3` for `test:host/types@0.1.0.counter`. So labels stay short however long the
qualified name is.

**The name alone is ambiguous.** A guest can import and export the same interface, as a
middleware component that virtualizes it does. A resource `r` in that interface is then two
types with one name. Without the owner, `label-of` could confuse the two identity spaces, and a
label bound at the imported `r` would pass the type check where the exported `r` is expected.

Γ compares both fields.

## The context Γ

```
Γ ::= ·
    | Γ, L : τ = ι       bound: held by the side that is not owner(τ)
    | Γ, L : &τ = ι      lent: owner(τ) = Host lent it to the guest for the current export call
```

- Labels in Γ are distinct. A binding requires `L ∉ dom(Γ)`, so a live label can't be bound
  again (no shadowing). This holds across owners: an imported and an exported resource never
  share a live label. Two bindings may have the same ι if their owners differ.
- Γ is **affine**: bindings may remain when the run ends, because resources don't have to be
  dropped.
- **There is one Γ per run.** It is a `Gamma` value from the `crates/gamma` library, held by a
  single component that both generated components call through `proxy:util/gamma`:
  - in record and replay with the bundled recorder, the recorder component, inline;
  - in fuzz and dialog, and in record and replay with `--use-host-recorder`, the gamma
    component (`components/gamma`).

  Only the generated code applies the rules. No recorder uses Γ itself, which is why a host
  recorder never has to implement it.
- **Γ is instance state.** The providing component keeps it in a `thread_local`, the way the
  recorder keeps the trace today. A component instance runs on one thread and lives for one
  run, so there is never more than one Γ to tell apart. `Gamma` itself is a plain struct, so
  unit tests can make as many as they need.
- **Fresh labels come from one counter.** `fresh(τ)` returns `{short name}-{n}`, where n is a
  counter in Γ that increases on every call and is never reused, e.g. `request-1`,
  `pollable-2`, `input-stream-3`. In the modes that call `fresh` (record, fuzz, dialog), every
  label comes from it, so the number alone makes a fresh label free, even for two types with
  the same short name. The labels also show creation order, and the same run always gets the
  same labels, so two recordings can be diffed. `fresh` only returns a name; the `bind` that
  follows claims it, and a number nobody binds is skipped.

## Judgments

```
Occurrence   Γ ⊢_S o ⊣ Γ′     S sent a value containing the occurrence o
Trace        Γ ⊢ t ⊣ Γ′       the trace entries t run from Γ to Γ′
```

Γ goes in on the left and Γ′ comes out on the right.

### Values and occurrences

A value crosses the boundary unchanged. The trace writes each resource in it as a handle value
`#L`, while the run has the resource itself, named by its identity ι. Pairing the two by
position gives the value's occurrences, `occ(value)`: one per resource the value contains, in
the order WAVE prints them. The WIT type fixes where those positions are and whether each is
own or borrow. For example, a `list<session>` of three has three occurrences, and an
`err` of `result<session, error-code>` has none.

A value applies its occurrences to Γ from left to right:

```
                     Γ ⊢_S o ⊣ Γ₁    Γ₁ ⊢_S ō ⊣ Γ₂
Γ ⊢_S · ⊣ Γ        ──────────────────────────────────
                     Γ ⊢_S o · ō ⊣ Γ₂
```

The rest of the value contains no resources, so Γ doesn't see it. Check requires it to equal
the trace, by WAVE text like every other value, floats included. Synth prints it. Elab builds
it from the trace (replay) or a generator (fuzz, dialog).

### Modes

Check, Synth and Elab are the same four resource rules below, applied in different directions.
In each mode, each half of an occurrence is either an input (⁺, known when a rule is applied)
or an output (⁻, produced by it). The table also says how many answers a mode can have, which
decides whether the tool has to choose one.

| Mode | L | ι | Answers |
|---|---|---|---|
| **Check** | ⁺ from the trace | ⁺ from the run | At most one: every premise is a test, and no answer is a divergence |
| **Synth** | ⁻ from Γ | ⁺ from the run | Move, Borrow: exactly one. Bind, Lend: any free label |
| **Elab**, from the trace | ⁺ from the trace | ⁻ from Γ(L), or fresh | At most one |
| **Elab**, chosen | ⁻ chosen, before Elab | ⁻ from Γ(L), or fresh | Bind, Lend: any free label. Move, Borrow: any label in `live(τ)`, possibly none |

In fuzz and dialog, L is chosen into a value in trace form before Elab runs, and Elab then
takes it as an input, as in replay. The table lists it as an output of the tool as a whole.

Each tool runs one mode for the values the guest sends (import arguments, export results,
`ImportDrop`) and one for the values the host sends (import results, export arguments,
`ExportDrop`):

| Tool | Guest sends | Host sends |
|---|---|---|
| **record** | Synth | Synth |
| **replay** | Check | Elab, from the trace |
| **fuzz, dialog** | Synth | Elab, chosen |

Record observes both sides and chooses nothing, so it only synthesizes: every identity comes
from the run, and every label from Γ. Replay is record's inverse for the host's values: the
trace gives the labels, and Elab produces the identities.

Where a mode has more than one answer, one is chosen:

| Rule | Answers | Choice |
|---|---|---|
| Bind and Lend in Synth, and in Elab, chosen | any free label | `fresh(τ)` |
| Move and Borrow in Elab, chosen | the labels in `live(τ)` that the call hasn't used | fuzz picks one at random; dialog lets the user pick. With none, the call is skipped. |

Consequences for the design:

- **The identity requirement gives Synth's Move and Borrow exactly one answer.** Finding the L
  with `L : τ = ι ∈ Γ` is a reverse lookup, which has one answer because live identities are
  distinct per owner. `label-of` is the reverse index this mode needs.
- **Record's labels are unique by construction.** Every label record writes comes from
  `fresh` or `label-of`, so two live resources never share one, whatever their owners, names or
  handle numbers.
- **Labels are chosen before the rules apply.** Fuzz and dialog choose L into a value in trace
  form, report that value, and only then apply the rules to it with replay's Elab (see
  [Values the host sends](#values-the-host-sends-elab-replay-fuzz-dialog)). Nothing has to be
  read back from Γ after it changed, and a call that can't be built changes nothing.
- **Check exists so that nothing has to be unified.** Synthesizing the guest's result and then
  comparing it with the trace would need a placeholder for each label not bound yet, i.e. a
  unification variable. Checking against the trace supplies those labels as inputs instead.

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
other side (`S ≠ owner(τ)`). The judgment fixes S and τ fixes the owner, so the generated code
picks the rule for each occurrence from τ, own or borrow, and the sender, and Γ doesn't store
owners.

What each rule means in each mode. The owner condition fixes τ's kind: in a value the guest
sends, Bind applies to exported types and Move and Borrow to imported ones; in a value the host
sends, the reverse.

| Rule | Check (replay) | Synth (record; fuzz, dialog) | Elab (replay, fuzz, dialog) |
|---|---|---|---|
| Bind | Guest sent. L from the trace; ι is the resource the guest sent. | Either sender. ι is the resource sent; L = `fresh(τ)`. | Host sent. ι is fresh: the host creates the resource. |
| Lend | (no rule: S ≠ Host) | Host sent (record only). ι is the lent resource; L = `fresh(τ)`. | Host sent. ι is fresh, for a resource that exists only during the export call. Its end is not a drop. |
| Move | Guest sent. L from the trace; requires Γ(L) = ι. | Either sender. L = `label-of(τ, ι)`. | Host sent. ι = Γ(L). |
| Borrow | Guest sent, bound or lent. L from the trace; requires Γ(L) = ι. | Either sender. L = `label-of(τ, ι)`. | Host sent. ι = Γ(L), and the host keeps holding the resource after the call. |

There are no rules for the remaining cases, so they are errors:

- A borrow of an exported τ sent by the guest. WIT can't express it: host interfaces can't
  name the guest's resources.
- The host lending an imported τ that the guest holds (`#borrow-L` with `L : τ ∈ Γ` in Elab).
- A move of a lent label.

### Trace rules

The trace rules are a grammar over trace entries. Record produces a trace from a real run,
with both sides observed. Replay parses a given trace, with the guest's behavior as the oracle.
Fuzz and dialog run the same grammar as a generator, choosing each entry and printing it. So
the traces record writes, and the sessions fuzz and dialog print, are valid by construction.

```
           Γ ⊢_Host occ(args) ⊣ Γ₁     Γ₁ ⊢ t ⊣ Γ₂     Γ₂ ⊢_Guest occ(ret) ⊣ Γ₃
T-Export  ─────────────────────────────────────────────────────────────────────
           Γ ⊢ ExportArgs(f, args) · t · ExportRet(f, ret) ⊣ Γ₃ ∖ lent(Γ₃)
```

The host calls the guest's `f`. `t` is the entries consumed by imports the guest calls while
`f` runs. When the call returns, the bindings it lent are removed.

```
           Γ ⊢_Guest occ(args) ⊣ Γ₁      Γ₁ ⊢_Host occ(ret) ⊣ Γ₂
T-Import  ────────────────────────────────────────────────────
           Γ ⊢ ImportArgs(m, args) · ImportRet(m, ret) ⊣ Γ₂
```

The guest calls import `m`. The arguments are applied before the result, so the host may
return a fresh resource under the label of one that was just moved to it. For example, in
`merge: static func(a: borrow<counter>, b: counter) -> counter`, the result can reuse b's
label.

```
          Γ ⊢_S (#L, ι) : τ ⊣ Γ₁  by Move     Γ₁ ⊢ t ⊣ Γ₂
T-Drop   ─────────────────────────────────────────────────
          Γ ⊢ Drop_S(#L) · t ⊣ Γ₂
```

A drop is a move to the owner, who destroys the resource:

- `ImportDrop` (S = Guest): the guest drops ι, and the host, its owner, destroys it. `t` is
  empty, because the host can't call back into the guest during the drop.
- `ExportDrop` (S = Host): the host drops ι = Γ(L), and the guest, its owner, runs τ's
  destructor. `t` is the entries consumed by imports the destructor calls; the fixture's
  session, for example, logs and then drops its counter.

The label of a drop comes from:

- **replay:** the trace;
- **fuzz and dialog**, guest's drop: `label-of(τ, ι)`;
- **fuzz and dialog**, host's drop: a choice from `live(τ)` over the exported types. Fuzz picks
  one; dialog has a "drop a resource" menu entry.

```
          Γ ⊢_Guest occ(args) ⊣ Γ₁
T-Exit   ─────────────────────────────────────────────   replay exits with the code recorded in args
          Γ ⊢ ImportArgs(wasi:cli/exit, args) ⊣ Γ₁

          · ⊢ t ⊣ Γ
T-Trace  ──────────   for any Γ (affine)
          ⊢ t
```

## Trace format

`FuncCall` replaces the `drop` method with dedicated nodes:

```rust
pub enum FuncCall {
    ExportArgs { method: String, args: Vec<String> },
    ExportRet  { method: Option<String>, ret: Option<String> },
    ImportArgs { method: Option<String>, args: Vec<String> },
    ImportRet  { method: Option<String>, ret: Option<String> },
    /// The host drops a guest resource it holds.
    ExportDrop { handle: String },
    /// The guest drops a host resource it holds.
    ImportDrop { handle: String },
}
```

```json
{"ExportDrop":{"handle":"#session-2"}}
{"ImportDrop":{"handle":"#counter-1"}}
```

- `handle` is a WAVE own-handle value, like every other value in the trace. A borrowed handle
  value there is an error.
- Drops have no return node. `trace::DROP` and its special case in `Display` are removed;
  `Display` still prints `drop #session-2`.
- **Live labels are unique, whatever the owner.** A trace that binds a live label a second
  time is invalid, and replay rejects it with `#L is already bound`.
- Record takes its labels from Γ, so it meets this by construction. `fresh(τ)` makes labels
  such as `counter-3`, but no mode depends on their form, and traces written by hand or by
  older recorders replay as long as their live labels are unique.
- Trade-off: `ExportDrop` has no end marker. Replay still detects nested imports that don't
  match, at the next entry, but a viewer has to infer where the nesting ends.

## WIT interfaces

Interfaces pass WAVE values (`#L`, `#borrow-L`) as strings. Γ functions take labels and
identities.

### `proxy:util/gamma`

This is Γ. The bundled recorder component exports it for record and replay, and the gamma
component exports it otherwise (see [Which component provides what](#which-component-provides-what)).
Both are built from `crates/gamma`, so its behavior is the same in every mode.

```wit
package proxy:util;

/// Each function fails if its premises don't hold.
interface gamma {
  /// Whose resource it is: `host` for a type in an interface the guest imports, `guest` for
  /// one in an interface it exports.
  enum owner { host, guest }
  /// τ: a resource type of the guest's world, e.g. { host, "test:host/types@0.1.0.counter" }.
  /// Both fields matter: a guest that imports and exports the same interface has two types
  /// with each name.
  record resource-type { owner: owner, name: string }

  /// Bind (scoped = false) or Lend (scoped = true): Γ, L : τ = id or Γ, L : &τ = id.
  bind: func(label: string, ty: resource-type, id: u32, scoped: bool);
  /// Move: removes L : τ = id and returns id.
  consume: func(label: string, ty: resource-type) -> u32;
  /// Borrow: requires L : τ = id or L : &τ = id, and returns id.
  lookup: func(label: string, ty: resource-type) -> u32;
  /// Move, for the host's `drop #L`, whose type is known only from Γ: removes L : τ = id and
  /// returns τ and id. Replay only.
  take: func(label: string) -> tuple<resource-type, u32>;
  /// Ends the current export call: removes its lent bindings, Γ ∖ lent(Γ).
  end-scope: func();
  /// Γ⁻¹: the label bound to (τ, id), for Synth, drops in record, fuzz and dialog, and
  /// replay's error messages.
  label-of: func(ty: resource-type, id: u32) -> option<string>;
  /// A label not in dom(Γ): τ's short name and the next value of a counter that is never
  /// reused, e.g. "counter-3". Record, fuzz and dialog only.
  fresh: func(ty: resource-type) -> string;
  /// The labels bound (not lent) at τ. Fuzz and dialog only.
  live: func(ty: resource-type) -> list<string>;
  /// Traps with `message`: the run diverged from the trace. The generated components report
  /// divergences through this, because their own panics have no message.
  fail: func(message: string);
}

world crate-gamma {
  export gamma;
}
```

Notes:

- `id` is the identity ι. `consume` and `lookup` return it in every mode: Check compares it
  with the guest's ι, and Elab uses it as the occurrence's ι. They can't be `move` and
  `borrow`, because those are WIT keywords.
- `ty` is required everywhere. Imported and exported resources are separate identity spaces,
  so an identity alone doesn't name a resource; `(τ, id)` does. In
  Elab, τ also stops the trace from using a label at the wrong type. See
  [Resource types](#resource-types) for what each field is needed for.

### `proxy:recorder`

```wit
package proxy:recorder@0.1.0;

interface %record {
  record-args: func(method: option<string>, args: list<string>, is-export: bool);
  record-ret: func(method: option<string>, ret: option<string>, is-export: bool);
  /// Records ExportDrop (is-export) or ImportDrop before the drop happens.
  /// `handle` is the dropped own-handle value, e.g. "#session-2".
  record-drop: func(handle: string, is-export: bool);
}

/// The trace cursor for replay. It hands out the values the trace expects, for the generated
/// components to Check or Elab through `proxy:util/gamma`. It applies no rules itself.
interface replay {
  record export-call { method: string, args: list<string> }
  variant export-event {
    /// ExportArgs: the export to call and its arguments, for Elab.
    call(export-call),
    /// ExportDrop: the dropped handle value, e.g. "#session-2". The exports component applies
    /// T-Drop with `take`.
    drop(string),
  }

  /// Takes the next export entry; `none` at the end of the trace.
  replay-export: func() -> option<export-event>;
  /// Takes the ExportRet of `method`, for Check; `none` if the export returns nothing.
  /// A missing ExportRet is an error.
  export-ret: func(method: string) -> option<string>;
  /// Takes the ImportArgs of `method`, for Check.
  import-args: func(method: string) -> list<string>;
  /// Takes the ImportRet of the last import-args, for Elab; `none` if the import returns
  /// nothing. After `wasi:cli/exit` it doesn't return: the recorder exits (T-Exit).
  import-ret: func() -> option<string>;
  /// Takes the next ImportDrop and returns its handle value, e.g. "#counter-1". The mock's
  /// destructor applies T-Drop: `consume` of its label must equal the mock's identity.
  import-drop: func() -> string;
}

/// What a host recorder implements, with --use-host-recorder. Γ is not part of it.
world host {
  import %record;
  import replay;
}

world guest {
  export %record;
  export replay;
  export proxy:util/gamma;
}
```

`assert-export-ret` and the comparing `replay-import` are removed.

### `proxy:conversion`, per imported resource type `x`, in replay, fuzz and dialog

The imports component implements these, and the exports component calls them. They don't
touch Γ.

```wit
/// A fresh mock.
get-mock-x: func() -> x;
/// The mock's identity ι (its id; see Code generation).
get-id-x: func(x: borrow<x>) -> u32;
```

These replace `get-mock-x: func(handle: u32) -> x`.

### `proxy:conversion`, per imported resource type `x`, in record

In record, the imports component wraps each host resource, and the exports component calls
these. They don't touch Γ.

```wit
get-wrapped-x: func(x: host-x) -> wrapped-x;                 // unchanged
get-host-x: func(x: wrapped-x) -> host-x;                    // unchanged
/// The wrapped resource's identity ι: the host handle the imports component holds.
get-id-wrapped-x: func(x: borrow<wrapped-x>) -> u32;
```

`get-id-wrapped-x` replaces `get-handle-wrapped-x`. It returns the same number, but as an
identity for Γ rather than as part of a label. Both generated components then name a host
resource by the same identity, and Γ gives it the same label everywhere.

### Which component provides what

| Setup | Trace interfaces | Γ (`proxy:util/gamma`) | Other interfaces |
|---|---|---|---|
| record, replay | the recorder | the recorder, inline | — |
| record, replay with `--use-host-recorder` | the host | the gamma component | — |
| fuzz | the recorder: fuzz writes its session as a trace | the recorder, inline | `proxy:util/debug`: the debug component |
| dialog | — | the gamma component | `proxy:util/dialog`: the host |

No recorder applies the rules, so a host recorder implements only the trace interfaces, as
today, whether it records or replays. Third-party record hosts and `src/run.rs` don't change
for Γ.

## Code generation

In generated code, a resource is a Rust value r of type τ, and ⌊r⌋ is its identity ι.

### Identities

| Kind of τ | Component | r | ⌊r⌋ |
|---|---|---|---|
| imported | imports (replay, fuzz, dialog) | an owned or borrowed `MockedResource` resource | `r.get::<MockedResource>().id` |
| imported | exports (replay, fuzz, dialog) | a handle to the imports component's mock | `get-id-x(&r)` |
| imported | imports (record) | the wrapper of a host resource | the host handle it wraps |
| imported | exports (record) | a handle to the imports component's wrapper | `get-id-wrapped-x(&r)` |
| exported | exports (all) | a handle to the guest's resource | `r.handle()`, its index in the exports component's table |
| exported | imports | never happens: imports can't name the guest's resources | — |

In replay, fuzz and dialog, the generated components play the host, which creates imported
resources, so they number them. A mock's id comes from one counter in the imports component
when the mock is created, and is never reused. It is not a handle number: the guest and the
exports component each hold the mock under a different handle number, but its id is the same
everywhere.

In record, the real host creates imported resources, and the imports component holds a handle
to each one. That handle is the identity. Host handles are distinct among the live handles in
the imports component's table, and a number is only reused after its handle is gone: moved
back to the host (Move) or dropped (Drop), both of which remove its binding first.

An exported resource is opaque to the host, so its identity is the handle the exports
component holds. Within each kind, the identities of live resources are distinct, as
[Terminology](#terminology) requires:

- **Mock ids** come from a counter that never repeats.
- **Handles** are distinct among the live handles in the exports component's table, across all
  types. A handle number is only reused after its handle is gone: moved into the guest (Move)
  or dropped (Drop), both of which remove its binding first. Handles that stay alive keep their
  numbers: forgotten results, and guest resources the host only lends.

### Which rule each resource position applies

The rule is picked when the code is generated, from owner(τ), own or borrow, and the mode.
Labels come from the sources in the tables above.

| Position | Imported τ, own | Imported τ, borrow | Exported τ, own | Exported τ, borrow |
|---|---|---|---|---|
| Check, Synth; guest sends (import args, export result) | Move: `consume(L, τ)`, which must equal ⌊r⌋ | Borrow: `lookup(L, τ)`, which must equal ⌊r⌋ | Bind: `bind(L, τ, ⌊r⌋, false)` | (no rule) |
| Synth; host sends (record: import result, export args) | Bind: `bind(fresh(τ), τ, ⌊r⌋, false)` | (not supported by record, see [Not in scope](#not-in-scope)) | Move: `consume(label-of(τ, ⌊r⌋), τ)` | Borrow: `label-of(τ, ⌊r⌋)` |
| Elab; host sends (import result, export args) | Bind: r = a fresh mock; `bind(L, τ, ⌊r⌋, false)` | Lend: r = a fresh mock; `bind(L, τ, ⌊r⌋, true)` | Move: r = `from_handle(consume(L, τ))` | Borrow: r = a borrow of `from_handle(lookup(L, τ))` that is never dropped |
| Drop | T-Drop. Replay: `consume(L, τ)` with L from `import-drop()`, which must equal ⌊r⌋. Record, fuzz, dialog: `consume(label-of(τ, ⌊r⌋), τ)` | — | T-Drop. Replay: `(τ, ι) = take(L)` with L from `replay-export`'s `drop`, then `drop(<τ>::from_handle(ι))`. Record: `consume(label-of(τ, ⌊r⌋), τ)`. Fuzz, dialog: `from_handle(consume(L, τ))`, then drop it | — |

In Synth, a guest-sent Move or Borrow takes L = `label-of(τ, ⌊r⌋)`, and a Bind takes
L = `fresh(τ)`. Record writes each L it gets into the trace.

A fresh mock is `X::new(MockedResource::new())` in the imports component, and `get-mock-x()`
in the exports component.

### `MockedResource`, in replay, fuzz and dialog

```rust
struct MockedResource {
    /// ι, from a counter in the imports component: never reused, so ids of live mocks are
    /// distinct.
    id: u32,
}
```

The mock doesn't carry its label or its type name. A resource's trace form always comes from
Γ's rules, through `Relate` or `ToRust`; its `ToValue` impl exists only for trait bounds, and is
never called.

**A mock's drop is a drop only if Γ still binds it.** The host side drops mocks that the guest
doesn't, and those are already unbound:

| Mock | Dropped | Γ then |
|---|---|---|
| moved to the host by an import | when the import returns, which has nowhere to keep it | consumed by Move |
| lent for an export call | when `SCOPED_ALLOC` clears, after `end-scope` | its lent binding removed |
| dropped by the guest | any time | still bound: a drop |

So the destructor applies T-Drop only when `label-of(τ, ⌊r⌋)` finds a label. The start loop
calls `end-scope` before clearing `SCOPED_ALLOC` for this.

### Values the guest sends: Check and Synth (`src/traits/check.rs`)

One trait, `Relate`, serves both modes, because they differ only in where labels come from:

```rust
trait Relate: ToValue {
    /// Whether a value of the type can contain a resource. Without one, the value is a leaf.
    const HAS: bool = false;
    /// Applies Γ ⊢_S occ(self) ⊣ Γ′. With `e`, the trace's value, labels come from it and the
    /// rest of `self` must equal it (Check); without, labels come from Γ (Synth). Returns
    /// self's trace form.
    fn relate(&self, s: Sender, e: Option<&Value>) -> Value;
    /// Check (replay): the guest sent `self`, and the trace has `expected`.
    fn check(&self, expected: &Value) { self.relate(Sender::Guest, Some(expected)); }
    /// Synth (record, fuzz, dialog): `s` sent `self`; returns its trace form, which record
    /// writes and fuzz and dialog print.
    fn synth(&self, s: Sender) -> Value { self.relate(s, None) }
}
```

- **The sender is a parameter** because the same resource type gets a different rule from each
  side. In record's exports component, a guest resource in an export result is a Bind, and the
  same resource passed back in an export argument is a Move.
- **Leaves** are compared or printed as a whole, by WAVE text. A type without resources is a
  leaf, so `list<u8>`, for example, keeps WAVE's own printing.
- **Generated impls** cover records (by WIT field name), variants and enums, flags, and
  resources. Generic impls in `trait_defs` cover primitives and strings, `Vec<T>`,
  `Option<T>`, the four shapes of `Result` that `wasm-wave` distinguishes, and tuples.
- **Resources** call one generated function, `__relate_resource(τ, ι, borrow, sender, e)`,
  which applies the rule the owner condition selects (see
  [Resource rules](#resource-rules)), and fails with a message through Γ's `fail`.
- **A method's `self`** in the imports component is the mock itself, whose type doesn't say τ,
  so the import function relates it with its τ inline.

### Values the host sends: Elab (replay, fuzz, dialog)

Elab is `ToRust` in every mode: it builds a Rust value from a value in trace form, applying the
rules with the labels it has (the Elab row of the table above). The modes differ only in where
that value comes from:

- **replay** parses it from the trace;
- **fuzz** generates it, with the `Generate` trait (`src/traits/fuzz.rs`), from random data;
- **dialog** reads it from the user, with the `Dialog` trait (`src/traits/dialog.rs`).

`Generate` and `Dialog` produce a `Value`, and choose labels without touching Γ:

- a host resource gets `fresh(τ)`, which only names it: Elab's `bind` claims the label;
- a guest resource gets a label from `live(τ)` that the call hasn't used yet: picked at random
  in fuzz, by the user in dialog. The labels a call already uses are an argument, so a call
  doesn't pass the same guest resource twice.

So a call is generated in full before anything changes. Fuzz and dialog then report the values
they generated, which are exactly the call's trace form, and only then elaborate them, where a
Move consumes a binding. A call that can't be generated, because a guest resource it needs
isn't live, is skipped and changes nothing.

A borrowed resource argument of an export keeps its reference type, `&R`, so that it is
elaborated as a Lend (host resource) or Borrow (guest resource), not as an own handle.

Generating the arguments is how fuzz and dialog find out whether a call can be made: there is
no check beforehand. Fuzz's `Generate` fails, and dialog's `Dialog` returns `None` after telling
the user, when a guest resource has no live label the call hasn't used.

### Exports the start loop calls

The start loop calls the functions of the interfaces the guest exports: functions,
constructors, static functions, and methods of its resources. A method's `self` is its first
argument, a borrow of the guest resource (Borrow), as in the trace. The exports component also
imports the host's interfaces that the guest's exports use types from; their functions are the
host's, so the start loop skips them. Those are the interfaces the `imports` world exports.

### Call sites

- **Import function** (imports component):
  1. Replay: `w̄ = import-args(m)`, then `rᵢ.check(&parse(wᵢ))` for each argument.
     Fuzz and dialog: `rᵢ.synth()` for each argument, then report the call.
  2. Get the result in trace form, `w`. Replay: `import-ret()`. Fuzz: `Generate`, seeded by
     the call. Dialog: `Dialog`. A constructor's result is a fresh label. Fuzz and dialog
     report `w`.
  3. Build the result with Elab: `w.to_rust()`, or a mock under the label for a constructor.
  4. The owned arguments drop when the function returns. Move already consumed them, so their
     drops aren't drops (see `MockedResource`).
- **Mock destructor** (imports component): if Γ still binds the mock, apply T-Drop. Replay:
  `L = import-drop()`, then `consume(L, τ)`, which must equal ⌊r⌋. Fuzz and dialog: consume
  `label-of(τ, ⌊r⌋)` and report `drop #L`.
- **Start loop** (exports component), per export call:
  1. Get the arguments in trace form, `w̄`. Replay: from `replay-export`. Fuzz: `Generate`.
     Dialog: `Dialog`. Fuzz and dialog skip the call if they can't, and report it otherwise.
  2. Elaborate the arguments: `wᵢ.to_rust()`.
  3. `r = f(r̄)`.
  4. Relate the result. Replay: if `export-ret(f)` returns `w`, run `r.check(&parse(w))`;
     otherwise assert that `f` returns nothing. Fuzz and dialog: report `r.synth()`.
  5. `forget(r)`.
  6. `end-scope()`.
  7. Clear `SCOPED_ALLOC`. Borrowed guest resources must not be dropped.
- **Host's drop** (exports component): `drop(<τ>::from_handle(ι))`.
  - Replay gets L from `replay-export`'s `drop` event, then `(τ, ι) = take(L)`, and
    dispatches on τ. τ must be exported; otherwise the trace is wrong.
  - Fuzz and dialog choose L from `live(τ)`, report `drop #L`, then `(τ, ι) = take(L)` and
    drop it as replay does.
- **Record, import function** (imports component): `rᵢ.synth(Guest)` for each argument,
  then `record-args`. Call the host. Then `r.synth(Host)` for the result, then `record-ret`.
- **Record, export function** (exports component): convert each argument with `to_proxy`, then
  `rᵢ.synth(Host)`, then `record-args`. Call the guest. Then `r.synth(Guest)` for the result,
  then `record-ret`. Arguments are synthesized after conversion, because a host resource's
  identity is the handle the imports component holds once it has wrapped it.
- **Record, destructor override**, for the guest dropping a host resource (imports component)
  or the host dropping a guest resource (exports component): `L = label-of(τ, ⌊r⌋)`,
  `consume(L, τ)`, then `record-drop(#L, is-export)` before the actual drop. This replaces
  `record-args("drop")` and `record-ret("drop")`.

`r` is forgotten because the handles it gives the host must stay alive for Γ. Imported
resources inside it were consumed by Move, and their mocks are leaked, never dropped.

Fuzz reports through `proxy:recorder/record` (`record-args`, `record-ret`, `record-drop`), so
its output is a trace that replay checks. Dialog prints to the user.

### Changes to record behavior

- Labels come from Γ, so live labels are unique whatever the owners, names and handle numbers.
- The trace keeps its shape. Only drops change, to `ExportDrop` and `ImportDrop`.
- The `get-handle-wrapped-x` conversion functions become `get-id-wrapped-x`, and the
  `wrapped_labels` option of `WaveTrait` goes away.

### Changes to fuzz and dialog behavior

- An export's result is kept: its guest resources are bound in Γ instead of dropped.
- Exports that take guest resources become callable, with arguments from `live(τ)`.
- Drops are explicit events.
- Every label is unique among live resources.
- Fuzz writes its session as a trace, through the bundled recorder, and the session replays.

### Removed

- Parsing `name-N` in `wave.rs` and `replay.rs`
- `cannot_mock`
- `replay_export_drop`'s handle parsing
- The `handle` and `name` fields of `MockedResource`, and the `HANDLE_ID` counters
- Record's labels from handle numbers: `wrapped_labels`. Resources' `ToValue` impls no longer
  make labels in any mode
- String comparison of arguments and results in `Logger`
- `trace::DROP`
- `assert-export-ret` and `replay-import`

### Implementations to update

- `crates/gamma` (new): `Gamma` and its rules, `take`, `fresh` (with its counter), `live` and
  `label_of`.
- `components/gamma` (new): exports `proxy:util/gamma` from `crates/gamma`. Built like
  `debug` and `recorder`, embedded as `assets/gamma.wasm` and `assets/gamma.one_byte_page.wasm`
  (`Makefile` `build-components`).
- `crates/trace` (`Logger`): the new nodes and the cursor functions.
- `components/recorder`: holds a `Gamma` in a `thread_local` and exports it as
  `proxy:util/gamma`, for record and replay. Exports the new `replay`, which uses only the
  trace.
- `src/run.rs`: the host side of `proxy-component run`: the new `replay`, including its
  `exit_called` path. It doesn't implement Γ.
- `src/ast.rs`:
  - the conversion WIT, for record (`get-id-wrapped-x`) and for the other modes;
  - `import proxy:util/gamma` in every mode;
  - a gamma instance in the composition for fuzz, dialog, and record and replay with
    `--use-host-recorder`; the recorder's export otherwise.
- `src/codegen/{replay,fuzz,dialog,record}.rs`, `src/codegen/mod.rs` (`generate_conversion_func`),
  `src/traits/{wave,fuzz,dialog,check}.rs`.
- The snapshots in `tests/snapshots` (`BLESS=1 cargo test`).

## Errors

Each error names the trace entry and the position in the value, e.g. `ret.ok[1]`:

- `#L is not bound`: used before it was bound, or after a move or drop.
- `#L is already bound`: bound again while live.
- `#L is bound at counter, used at session`.
- `#L is lent; it can't be moved or dropped`.
- `the trace has #b, the guest passed #a`: Move or Borrow in Check found ι ≠ Γ(L). `#a` is
  `label-of(τ, ι)`.
- `expected <value>, the guest sent <value>`, for leaves.
- `the trace has <entry>, the guest called <import>`, and the other mismatches between the trace
  and the guest's calls.

## Example

The fixture's `begin`, replayed, then dropping the session. ι₁ is the counter the host
creates, and ι₂ is the session the guest returns.

```
Γ = ·
ExportArgs  begin(#counter-1)   Bind (Elab)    ⊣ counter-1 : counter = ι₁
ExportRet   #session-2          Bind (Check)   ⊣ counter-1 : counter = ι₁, session-2 : session = ι₂
ExportDrop  #session-2          T-Drop         ⊣ counter-1 : counter = ι₁    (the guest destroys ι₂)
  ImportArgs  log(…)            T-Import       ⊣ counter-1 : counter = ι₁    (the session's destructor)
  ImportRet   ()
  ImportDrop  #counter-1        T-Drop         ⊣ ·                           (the guest drops ι₁)
```

Fuzz runs the same steps with `counter-1` and `session-2` from `fresh`, and prints each entry.
Both labels are free at the end and could be bound again.

## Not in scope

- **P3 futures and streams**, which the wit-bindgen fork labels like resources. They follow the
  same linear rules; this is a follow-up.
- **Concurrent export calls (P3).** `end-scope` removes the lent bindings of "the current"
  export call, which assumes one call at a time. With overlapping calls, each needs its own
  scope. The natural shape is a small resource for one call's scope: created when the call
  starts, with lends attached to it, and dropping it ends the scope in place of `end-scope`. Γ
  itself stays one context per run, because labels belong to the whole run.
- **Record mode for borrowed host resources in exports.** It is still `unreachable!()` in
  `ToProxy`, so only hand-written traces have them.
- **Dialog sessions as traces.** Dialog builds its values the way fuzz does, so they are trace
  values, but it prints them for the user. Writing them through `proxy:recorder/record` too
  would make a session replayable.
- **Bit-for-bit compatibility with existing traces.** Record now names resources by `fresh(τ)`,
  so a new recording of the same run can number its labels differently from an old one. Both
  replay, since replay doesn't depend on the numbers.

## Tests

`make test` runs these.

- **Unit tests:** `crates/gamma` tests each rule and error, and `crates/trace` tests the cursor
  and the drop nodes (`make test-cargo`).
- **Snapshots** of the generated sources for each mode (`cargo test`).
- **The `proxy-run` fixture** (`make test-fixture`). Its guest's `end` takes a session the
  host moves back, and `peek` one the host lends; the driver also calls `session.name`.
  - **Record, then replay** the trace, with the bundled recorder and with
    `--use-host-recorder`. The trace has `peek(#borrow-session-…)` and `end(#session-…)`:
    guest resources passed back in, the old `cannot_mock` case. It also has the host calling a
    method of a session, `session.name(#borrow-session-…)`.
  - **Renamed labels:** every label renamed to a letter, reusing `a`, `b` and `d` after their
    bindings end. Replay passes, so handle numbers don't matter.
  - **Lend:** `lend.trace`, written by hand because record can't produce it, lends a counter
    to `run` in two calls. Replay passes: each lent binding ends with its call, and the lent
    mock's drop isn't checked against the trace.
  - **Same short name:** the guest's `tally` interface has a `counter` of its own, which the
    host uses while the guest holds a host `counter`. Record gives them distinct labels, the
    renaming above reuses a host counter's label for the guest's, and the guest's label used
    where the host's is expected fails with `#counter-5 is bound at
    test:host/types@0.1.0.counter (the host's), used at test:guest/tally@0.1.0.counter (the
    guest's)`.
  - **Errors:** the host dropping a session it moved back (`#session-10 is not bound`), and the
    host returning a counter under a label it lends (`#c is already bound`).
  - **Fuzz** on the guest: it passes live sessions to `end` and `peek`, and drops them. Its
    session is a trace, which replays.
- **Record and replay of the Go, Python and Rust test guests** under Viceroy, and replay of the
  Rust trace against a debug build (`make test-record`).
- **Fuzz** of the calculator and `wasi_http` guests, whose sessions replay, and **dialog**
  builds (`make test-fuzz`,
  `make test-dialog`).

Not covered by a test: a guest that imports and exports the same interface, whose resources
have the same qualified name. The generated components can't link such a guest yet: the exports
component would import the interface twice, from the host side and from the guest.

## Open questions

- Does `examples/trace-viewer` rely on the `ExportRet` of a drop for nesting?
