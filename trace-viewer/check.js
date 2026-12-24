// Usage: node check.js index.html [path/to/crates/trace/src/lib.rs] [trace files...]
// Prints the model of the embedded examples. Exits with 1 if a check fails.
const fs = require('fs'), vm = require('vm');
const html = fs.readFileSync((process.argv[2] || 'index.html'), 'utf8');
const src = html.match(/<script id="model">([\s\S]*?)<\/script>/)[1];
const ctx = { module: { exports: {} } }; vm.createContext(ctx); vm.runInContext(src, ctx);
const M = ctx.module.exports;
const ex = id => html.match(new RegExp('<script type="text/plain" id="' + id + '">([\\s\\S]*?)</script>'))[1];
let failed = 0;
const check = (ok, what) => { if (!ok) { failed++; console.log('FAILED:', what); } };
// A lane's states: side, state and the lines that bound it, `?` if the copy's end is ambiguous.
const show = o => o.pair.states.map(s => `${s.side}:${s.state} ${s.from + 1}-${s.to == null ? 'end' : s.to + 1}${s.amb ? '?' : ''}`);
const topo = (m, col) => m.soft.every((p, i) => p.every(j => col[j] < col[i]));
// What must hold for any trace.
function invariants(name, m) {
  for (const k of ['recorded', 'earliest', 'latest']) {
    const col = m.col[k];
    check(topo(m, col), `${name}: ${k} is a topological order`);
    check(new Set(col).size === m.lines.length, `${name}: ${k} is a permutation`);
    for (const o of m.objects) for (const s of o.pair.states)
      check(s.to == null || col[s.from] < col[s.to], `${name}: ${o.label} ${s.side}:${s.state} ${s.from + 1}-${s.to + 1} runs forward in ${k}`);
  }
  for (const o of m.objects) {
    for (const side of ['guest', 'host']) {
      // An end has at most one copy in flight, so a side's states don't overlap.
      const l = o.pair.states.filter(s => s.side === side && !s.amb).sort((a, b) => a.from - b.from);
      l.forEach((s, i) => check(!i || (l[i - 1].to != null && l[i - 1].to <= s.from), `${name}: ${o.label} ${side} states are apart at line ${s.from + 1}`));
    }
    // Only a host line, or the line that observes the copy, ends the guest's flight.
    for (const s of o.pair.states) if (s.side === 'guest' && s.state === 'flight' && s.to != null)
      check(m.lines[s.to].side === 'host' || s.to === s.copy.seen, `${name}: ${o.label} guest flight ends at line ${s.to + 1}`);
  }
}
for (const id of ['ex-wait', 'ex-handler', 'ex-lend']) {
  const { lines, skipped } = M.parse(ex(id));
  const m = M.build(lines);
  invariants(id, m);
  console.log('==', id, 'lines', lines.length, 'skipped', skipped, JSON.stringify(m.stats));
  for (const k of ['recorded', 'earliest', 'latest']) {
    const perm = new Set(m.col[k]).size === lines.length;
    console.log('  ', k, 'topological:', topo(m, m.col[k]), 'permutation:', perm,
      'order:', m.col[k].map((c, i) => [c, i + 1]).sort((a, b) => a[0] - b[0]).map(x => x[1]).join(' '));
  }
  console.log('   turns:', m.turns.map(t => `${t.who}[${t.lines.map(i => i + 1)}]${t.idle ? 'idle' : ''}`).join(' '));
  for (const r of m.runs) console.log('   run', r.obj, 'lines', r.lines.map(i => i + 1).join(','),
    'after', r.lo < 0 ? 'start' : m.spine[r.lo] + 1, 'before', r.hi === Infinity ? 'end' : m.spine[r.hi] + 1,
    'pickfree after', r.pf < 0 ? 'start' : m.spine[r.pf] + 1, 'delivery', r.delivery, 'needsPick', r.needsPick, 'lag', r.lag);
  for (const k of ['recorded', 'latest']) console.log('   pending', k, [...m.pending[k]].map(([w, c]) => `${w + 1}:${c}`).join(' '));
  console.log('   subtasks', m.subtasks.map(s => `${s.label}:${s.call + 1}-${s.end == null ? '?' : s.end + 1}`).join(' '));
  console.log('   objects', m.objects.map(o => `${o.label} owner=${o.owner} birth=${o.birth == null ? '-' : o.birth + 1}`).join(' | '));
  for (const o of m.objects) console.log('   states', o.label, show(o).join(' '));
}

// The pair states, against ones derived by hand. A lane that is not listed must have none.
const g = (kind, data, ...w) => ({ side: { Guest: '#task-1' }, with: w, [kind]: data });
const h = (obj, kind, data = null) => ({ side: { Host: obj }, [kind]: data });
const copy = (end, len, result) => ({ end, len, result });
const copied = (count, result = 'Completed') => ({ Copied: { count, result } });
const event = (source, kind, count, result = 'Completed') => ({ source, event: { [kind]: count == null ? result : { count, result } } });
const done = (count, result = 'Completed') => ({ count, items: null, result });
const text = lines => lines.map(l => JSON.stringify(l)).join('\n');
function states(name, trace, want) {
  const m = M.build(M.parse(trace).lines);
  invariants(name, m);
  for (const label of new Set([...Object.keys(want), ...m.objects.map(o => o.label)])) {
    const o = m.objects.find(o => o.label === label), got = o ? show(o).join(' ') : 'no lane';
    check(got === (want[label] || ''), `${name}: ${label}\n  want ${want[label] || ''}\n  got  ${got}`);
  }
  return m;
}
states('ex-wait', ex('ex-wait'), {
  // The second read finds the write used up, and is in flight until the guest's drop.
  '#stream-1': 'guest:flight 3-7 guest:done 7-18 host:done 7-8 host:flight 9-20',
  '#future-1': 'guest:flight 4-10 guest:done 10-22 host:done 10-11',
  '#future-2': 'host:flight 13-14',
});
states('ex-handler', ex('ex-handler'), { '#stream-1': 'host:flight 8-9' });
states('ex-lend', ex('ex-lend'), {});
states('host first', text([
  h('#stream-1', 'HostRead', { capacity: 8 }),
  g('Write', copy('@0:1', 0, copied(0)), '#stream-1'), // copies nothing, so completes nothing
  g('Write', copy('@0:1', 4, copied(4)), '#stream-1'),
  h('#stream-1', 'HostDone', done(4)),
]), { '#stream-1': 'host:flight 1-3 host:done 3-4' });
states('one guest write, two host reads', text([
  g('Write', copy('@0:1', 88, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostRead', { capacity: 64 }), h('#stream-1', 'HostDone', done(64)),
  h('#stream-1', 'HostRead', { capacity: 64 }), h('#stream-1', 'HostDone', done(24)),
  g('WaitableSetWait', event('@0:1', 'StreamWrite', 88), '#stream-1'),
]), { '#stream-1': 'guest:flight 1-2 guest:done 2-6 host:done 2-3 host:done 4-5' });
states('cancels', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('CancelRead', { end: '@0:1', result: copied(0, 'Cancelled') }, '#stream-1'), // in time
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-1', 'HostDone', done(1)),
  g('CancelRead', { end: '@0:1', result: copied(1) }, '#stream-1'), // too late
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('CancelRead', { end: '@0:1', result: 'Blocked' }, '#stream-1'), // told by the event
  g('WaitableSetWait', event('@0:1', 'StreamRead', 0, 'Cancelled'), '#stream-1'),
]), { '#stream-1': 'guest:flight 1-2 guest:flight 3-4 guest:done 4-6 guest:flight 7-9 host:done 4-5' });
states('host drop, and copies the trace never ends', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostDrop'),
  g('WaitableSetWait', event('@0:1', 'StreamRead', 0, 'Dropped'), '#stream-1'),
  g('Read', copy('@0:2', null, 'Blocked'), '#future-1'),
  g('Write', copy('@0:3', 1, 'Blocked'), '#stream-2'),
  h('#stream-2', 'HostRead', { capacity: 64 }),
  h('#stream-3', 'HostWrite', { items: '[1]' }),
]), {
  '#stream-1': 'guest:flight 1-2 guest:done 2-3', '#future-1': 'guest:flight 4-end',
  '#stream-2': 'guest:flight 5-6 guest:done 6-end host:done 6-end', '#stream-3': 'host:flight 7-end',
});
// As tests/trace.out: the guest writes a future before it hands it over. The second write even
// names only an earlier future, which the guest has seen finish.
const early = states('written before the hand-over', text([
  g('Write', copy('@0:7', null, 'Blocked')),
  g('Call', { subtask: '#subtask-1', method: 'm.f', args: ['#future-1'] }),
  h('#future-1', 'HostRead', { capacity: 1 }), h('#future-1', 'HostDone', done(1)),
  g('WaitableSetWait', event('@0:7', 'FutureWrite'), '#future-1'),
  g('Write', copy('@0:7', null, 'Blocked'), '#future-1'),
  g('Call', { subtask: '#subtask-2', method: 'm.f', args: ['#future-2'] }),
  h('#future-2', 'HostRead', { capacity: 1 }), h('#future-2', 'HostDone', done(1)),
  g('WaitableSetWait', event('@0:7', 'FutureWrite'), '#future-1', '#future-2'),
]), {
  '#future-1': 'guest:flight 1-3 guest:done 3-5 host:done 3-4',
  '#future-2': 'guest:flight 6-8 guest:done 8-10 host:done 8-9',
});
check(early.lines[5].meets.length === 0 && early.lines[9].meets.join() === '#future-2', 'the later write is on #future-2 alone');
// Two reads at once: neither line says which end is whose, unless one of them does.
const both = ['#stream-1', '#stream-2'];
const pairOf = (...w) => text([
  g('Read', copy('@0:1', 8, 'Blocked'), ...w), g('Read', copy('@0:2', 8, 'Blocked'), ...both),
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-2', 'HostWrite', { items: '[1]' }),
  g('WaitableSetWait', event('@0:1', 'StreamRead', 1), ...w), g('WaitableSetWait', event('@0:2', 'StreamRead', 1), ...both),
]);
const amb = states('two ends, ambiguous', pairOf(...both), {
  '#stream-1': 'guest:flight 1-3? guest:done 3-5? guest:flight 2-3? guest:done 3-6? host:done 3-end?',
  '#stream-2': 'guest:flight 1-4? guest:done 4-5? guest:flight 2-4? guest:done 4-6? host:done 4-end?',
});
check(amb.findings.ambiguous.length === 4, 'four lines stay ambiguous');
// The host wrote one end only before the first wait, so that is the end it was on.
const one = states('two ends, one written', text([
  g('Read', copy('@0:1', 8, 'Blocked'), ...both), g('Read', copy('@0:2', 8, 'Blocked'), ...both),
  h('#stream-2', 'HostDrop'), h('#stream-1', 'HostWrite', { items: '[1]' }),
  g('WaitableSetWait', event('@0:1', 'StreamRead', 1), ...both), g('WaitableSetWait', event('@0:2', 'StreamRead', 0, 'Dropped'), ...both),
]), {
  '#stream-1': 'guest:flight 1-4 guest:done 4-5 host:done 4-end',
  '#stream-2': 'guest:flight 2-3 guest:done 3-6',
});
check(one.lines[4].meets.join() === '#stream-1' && one.preds[4].includes(2), 'the first wait is on #stream-1, and still follows the drop of #stream-2, as in the cursor');
// A future read at once has count 0, and is on the one the host wrote.
const atOnce = M.build(M.parse(text([
  h('#future-2', 'HostWrite', { items: '[1]' }), g('Read', copy('@0:1', null, copied(0)), '#future-1', '#future-2'),
])).lines);
check(atOnce.lines[1].meets.join() === '#future-2', 'a future read at once is narrowed');
// A stream inside the guest: no end fits, so all stay.
const inner = M.build(M.parse(text([
  g('Read', copy('@0:3', 8, 'Blocked'), ...both), g('WaitableSetWait', event('@0:3', 'StreamRead', 1), ...both),
])).lines);
check(inner.lines.every(l => l.meets.length === 2), 'a copy no host line explains keeps its ends');
// The host's write comes after the guest saw its read end, so it did not complete that read.
states('no line completed it', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('WaitableSetWait', event('@0:1', 'StreamRead', 1), '#stream-1'),
  h('#stream-1', 'HostWrite', { items: '[1]' }),
]), { '#stream-1': 'guest:flight 1-2 host:flight 3-end' });
states('starts after the copy did', text([
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-1', 'HostDone', done(1)),
  g('WaitableSetWait', event('@0:1', 'StreamRead', 1), '#stream-1'),
]), { '#stream-1': 'guest:done 1-3 host:done 1-2' });

// the trace crate's own round-trip text, to check every event shape parses
const extra = process.argv.slice(3), rs = extra.find(f => f.endsWith('.rs'));
if (rs) {
  const rt = fs.readFileSync(rs, 'utf8').match(/let text = r##"([\s\S]*?)"##;/)[1];
  const p = M.parse(rt), m = M.build(p.lines);
  invariants('crate test text', m);
  console.log('== crate test text', p.lines.length, 'skipped', p.skipped, 'topo', topo(m, m.col.earliest), topo(m, m.col.latest), 'open subtasks', m.findings.openSubtasks.length, 'timed', m.findings.timed.length);
}
for (const f of extra.filter(f => f !== rs)) {
  const p = M.parse(fs.readFileSync(f, 'utf8')), m = M.build(p.lines);
  invariants(f, m);
  console.log('==', f, 'lines', p.lines.length, 'skipped', p.skipped, 'ambiguous', m.findings.ambiguous.length, 'narrowed', m.findings.narrowed.length);
  for (const o of m.objects) console.log('   states', o.label, show(o).join(' '));
}
console.log(M.parse('export call: m.run(1)\n{"ThreadYield":null}\n{"side":{"Guest":"#task-1"},"ThreadYield":null}').lines.length, 'of 3 kept');
console.log(failed ? `${failed} checks failed` : 'all checks passed');
process.exitCode = failed ? 1 : 0;
