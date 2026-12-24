# P3 trace viewer: handoff for Claude Code

Read this file first, then `index.html`. It carries the context from the chat session where
the viewer was designed and built, so that work can continue in a terminal session.

## What this is

A single-page viewer for the JSON Lines traces that `chenyan2002/proxy-component` records for
WebAssembly Component Model P3 guests. It draws the trace as lanes on a logical (order, not
time) axis and shows how far each host line on a stream or future can move without the guest
seeing anything different.

- Trace format and DAG rules: `docs/p3-thin-abi.md` on branch `p3-v2`, sections "Trace
  format" and "The trace as a DAG". Read at commit `7333696`.
- Line types: `crates/trace/wit/recorder.wit` (`proxy:recorder/types`), serialized by
  `crates/trace/src/lib.rs` (`Line` has `side`, optional `with`, one event key, and in a record `at`, `overhead`, `called_at` and `returned_at`).
- Ordering rules the viewer copies: `crates/trace/src/cursor.rs` (`Cursor::new`).

## Files

| File | What it is |
| --- | --- |
| `index.html` | The whole viewer: CSS, markup, four embedded example traces, the model script (`<script id="model">`) and the UI script. No build step, no dependencies except Google Fonts. |
| `check.js` | Node script that extracts the model script from `index.html` and runs it on the embedded examples. Prints orders, turns, windows, pending counts and pair states, and exits with 1 if a check fails: the invariants of any trace, and pair states derived by hand for the examples and for small inline traces. |
| `ex-wait.jsonl` | End of the `/wait?ms=250` trace from the doc's DAG section (22 lines, has `with`). |
| `ex-handler.jsonl` | Handler example from the doc's "Trace format" section (15 lines, no `with`). |
| (`ex-timed`) | Embedded only: a recorded `/wait?ms=250` request to `tests/wasi_http_p3.wasm`, the one example with times. |
| `ex-lend.jsonl` | Copy of `tests/fixtures/p3/lend.trace` (three overlapping exports). |

Run the check:

```sh
node check.js index.html                       # embedded examples only
node check.js index.html path/to/crates/trace/src/lib.rs   # also the crate's round-trip text
node check.js index.html ../tests/trace.out ../target/http/trace.out   # also any trace files
```

Open `index.html` directly in a browser to use the viewer. A reasonable home in the repo is
`tools/trace-viewer/`.

## How the model works (`TraceModel` in `index.html`)

`parse(text)` keeps a line only if it is JSON with a `side` of `Host` or `Guest` and exactly
one event key beside `with` and the times, as `trace::parse` does. `build(lines)` then derives:

1. **`preds`**: as `Cursor::new`. Chains are `G` (all guest lines) and `O:<label>` for a
   host line's object and for each label in `with`. A guest-side `HostDrop` of a resource
   also follows every earlier `ExportRet`. Lanes and joins use `meets` instead, `with` narrowed
   to the ends the host did something to that fits the copy's outcome. It is a stopgap:
   `TODO(pair-id)` marks what goes once a guest's line can name its one end. The crate does
   not narrow: extra edges are sound, and every trace so far replays with them.
2. **`threads`** (guest lanes, including the task of each `ExportRet`) and **`objects`**
   (stream and future lanes, each with its chain of host lines and join lines).
3. **`soft`**: `preds` plus the viewer's two extra bounds (see Assumptions).
4. **`spine`**: the lines that keep file order in every layout, i.e. guest lines and
   `ExportRet`. `anc[i]` and `des[i]` are the nearest spine ancestor and descendant of a line.
5. **`col`**: three linearizations. `recorded` is file order. `latest` emits each host line
   just before the first spine line that depends on it (the replay's on-demand rule), with
   leftovers at the end. `earliest` emits each host line as soon as its predecessors are out.
6. **`turns`**: a new turn starts on a thread change, on `Export`, `Callback`,
   `WaitableSetWait`, `ThreadYield`, a guest-side `HostDrop`, or after a `CallbackCode`. A
   turn is `idle` if it holds only control lines.
7. **`subtasks`**: `Call` to the `Ret`, the `Subtask`/`SubtaskCancelled` event, or the
   terminal `SubtaskCancel` that consumes the label. With times, `time` is how long the host took
   and `late` how long the guest then took to get the result. A result the guest got after it left
   the call, or from a synchronous call that may block, has `called_at` and `returned_at`. For any other, `time` is the time
   between the two lines less the overhead, and `late` is 0.
   `lateWork` is how much of `late` was the recorder's work, at least and at most: the overhead of
   the first line after the host returned may be from before that.
8. **`runs`**: maximal groups of an object's own host lines between two joins. Each has
   `lo`/`hi` (spine indices bounding its window), `closing` (the join that ends it),
   `delivery` (closing line delivers a stream or future event), `producer` (first
   `HostRead`/`HostWrite`/`HostDrop`), `pf` (pick-free lower bound), `needsPick`, `lag`.
9. **`pair`** of each object: `guest` and `host`, the copies of each side, and `states`, each
   `{side, state, from, to, amb}` with `state` `flight` or `done` (completed, not yet observed
   by its own side) and line indices for bounds (`to` is null if the trace ends first). A side
   with no state is idle. `guestCopies` pairs a guest's `Read` or `Write` with its outcome by
   handle and finds the ends it can be on; `pairStates` finds what completed each copy.
   `copyAt[i]` is the guest copy of a line.
10. **`pending`**: per layout, the number of delivery runs whose producer is placed before a
   wait point and whose delivery is at or after it.
11. **`timing`**: null unless every line has an `at` and they never go back. `gaps` is the time
   before each line, how much of it was the recorder's `overhead`, and what the guest did (`by`):
   `idle` (the host ran, or nothing did), `host` (in a call from start to end) or `run`. `own` is
   the gap without the overhead, and all that is drawn. An idle one can so be a little short: what
   the guest waits for goes on while the recorder works. `place` gives the column of a time
   between two lines. `clock` adds them up, for how long an export took. `pos`
   places the lines for the "By time" view: file order, at least a column each, and a gap wider
   than that to scale, in at most twice the width.
12. **`stats`** for the tiles, and **`findings`** for the "Worth checking" list, which shows only what
   the reader of a trace can act on, and an item only if it has something: `unfinished` (exports,
   calls and copies the trace ends before), `races` (a stream's or future's event was ready when
   another event was delivered), `slow` and `late` (at least 1% of the trace's time, and `late` at
   least 50 µs, below which it may be the runtime and the relays), `idleTurns`, and `ambiguous`.
   `needsPick` only picks the line the page opens on.
13. **The time of a pair's state**, `states[].time`: from line to line by `clock`, so without the recorder's
   work. `flight` is how long that side waited for the other, the guest's `done` how long its
   outcome was ready before it looked. The host's `done` has none: it is only how soon the relay
   ran again. The strips show it in "As recorded" and "By time" alone.

The UI script renders two SVGs (fixed label column, scrolling lanes) from the model and
`state`. A pair lane is two halves, since both sides can have a copy at once: the guest's on
top, the host's below. A state's color changes at the mark of the line that changes it.
The selected line has a filled ring in `--sel`, the lines directly before and after it a dashed one in `--near`.
Two ticks under a selected host line show the columns it can have (`reach()`). Join lines are drawn before
the lanes, so they pass behind them. `state` has `layout`, `zoom`, `win`, `joins`, `spans`
and `sel`.

## Assumptions that are the viewer's, not the format's

Keep these visible in the page's notes if you change them.

- **Hand-over bound.** A host line never precedes the first line whose payload names its
  stream or future label (token match on `#label` in the event data). Drawn as a dotted link.
- **`ExportRet` is pinned.** It keeps its recorded place among guest lines and follows the
  last earlier guest line of its task. The cursor leaves it unordered; `task.return` is not
  hooked, so the true bound is unknown.
- **Producer.** The first action line in a run is taken as the one that makes the guest's
  event pending.
- **What completes a copy.** A guest's copy: the first host action after it blocked. A host's:
  itself, if a guest's copy was waiting, else the guest's next copy that copied something. A
  copy that ends `Cancelled`, or a host's that ends `Dropped` with no items, has no such line.
- **Which end a guest's copy is on.** The narrowed `with` of its last line, not its first: a guest can
  write an end before it hands it over, and the first line then names no end or only wrong
  ones (`target/http/trace.out`, line 54).
- **Pick-free window is conservative.** Any earlier `WaitableSetWait`, `WaitableSetPoll` or
  `Callback` with an event, between the run's lower bound and its delivery, is treated as a
  point where a pending event could have been picked, even if it is another task's set.
  `waitable.join` is not hooked, so set membership is unknown.
- **Host slots.** Columns are one line each. The viewer does not restrict host lines to the
  gaps between turns, though a record's relays only run there.

- **Idle time.** No line says when the guest stopped running, so a gap that ends with a result, a
  delivery or an entry counts as idle whole, with what the guest computed before it.

## Checked so far

- All three layouts are valid topological orders of `soft` on the three examples and on the
  round-trip text in `crates/trace/src/lib.rs` (24 lines, every event shape).
- `ex-wait.jsonl` gives the hand-derived result: `#stream-1` reads can fall after line 3 and
  before line 18; `#future-1` reads after line 4 and before line 22, pick-free only after
  line 18, recorded in the part that needed the pick; two events pending at line 18 as
  recorded, one with the latest placement; turn 2 (lines 16, 17) is idle.
- Pair states of the examples, by hand, and the invariants on `tests/trace.out` and the
  `make test-http`, `make test-p3` and `make test-p3-stream` traces. No line of theirs
  stays ambiguous.
- `preds` equals `Cursor::new`'s on those traces and on about 2,000 random valid ones (a one-off
  comparison, not in `check.js`).
- Headless-Chrome screenshots of the pair lanes: default view, latest placement in the dark
  theme, the stream trace, and ambiguous states. A click on a mark of the guest's
  edge selects its line. The guest, host and warning hues pass the `dataviz` skill's palette
  check in both themes.
- One headless-Chrome screenshot of the default view, before the last three layout edits
  (span rows moved below labels, SVG stretched to container width, default selection).

- Times: a hand-derived inline trace, the recorded example against the guest's own clock, and the
  invariants on all the `make test` traces. Lines written back to back are 5 to 8 µs apart there, so
  gaps of that size are the recorder. A headless-Chrome run of every example in every layout.

Not checked: large traces (rendering is one SVG element per line, no virtualization),
traces with `#thread-N` lines.

## Not built yet

1. **Dragging.** Drag a host line within its window; neighbours in the run get pushed; the
   pending strip updates live. This needs a fourth, user-edited `col`.
2. **Actions versus observations.** `HostDone` is something the host saw, so its lower bound
   is set by the guest (sometimes by an unrecorded guest drop). Draw that edge as uncertain.
3. **Per-instance guest chains**, once a line says which instance it belongs to, and
   binding `#thread-N` to its task once `thread.new-indirect` is hooked.
4. **Scale.** Virtualize or aggregate turns for traces beyond a few thousand lines.
5. **Read real traces from the repo's test targets** and add them to `check.js` as fixtures.

## Constraints to keep

- One HTML file, plain scripts, no bundler or minifier. The model script must stay free of
  DOM access so `check.js` can run it in Node.
- Light and dark themes come from the CSS tokens in `:root`; style SVG through those classes.
- Every form control keeps a stable `id`.

## Suggested first prompt

> Read trace-viewer/HANDOFF.md and index.html. Run `node check.js index.html` to
> confirm the model still passes, then implement item 1 of "Not built yet"
> (dragging), keeping the model script DOM-free and extending check.js to cover the
> user-edited order.
