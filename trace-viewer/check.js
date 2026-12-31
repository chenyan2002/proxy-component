// Usage: node check.js [index.html [trace files...]]
// Prints the model of the embedded examples, and checks the viewer against the trace crate's samples. Exits with 1 if a check fails.
const fs = require('fs'), vm = require('vm'), path = require('path');
const html = fs.readFileSync(process.argv[2] || path.join(__dirname, 'index.html'), 'utf8');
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
    for (const side of ['guest', 'HostRead', 'HostWrite']) {
      // An end has at most one copy in flight. The host may hold both ends.
      const l = o.pair.states.filter(s => (s.side === 'host' ? s.copy.op : s.side) === side && !s.amb).sort((a, b) => a.from - b.from);
      l.forEach((s, i) => check(!i || (l[i - 1].to != null && l[i - 1].to <= s.from), `${name}: ${o.label} ${side} states are apart at line ${s.from + 1}`));
    }
    // Only a host line, or the line that observes the copy, ends the guest's flight.
    for (const s of o.pair.states) if (s.side === 'guest' && s.state === 'flight' && s.to != null)
      check(m.lines[s.to].side === 'host' || s.to === s.copy.seen, `${name}: ${o.label} guest flight ends at line ${s.to + 1}`);
  }
  // The host was called after the call's line, and returned before the line of its result.
  for (const s of m.subtasks) if (s.returnedAt != null) check(m.lines[s.call].at <= m.lines[s.end].calledAt && s.returnedAt <= m.lines[s.end].at, `${name}: ${s.label} is within its lines`);
  for (const s of m.subtasks) if (s.time != null) check(s.time >= 0 && s.late >= 0, `${name}: ${s.label} took ${s.time}, then ${s.late}`);
  for (const s of m.subtasks) if (s.lateWork) check(0 <= s.lateWork[0] && s.lateWork[0] <= s.lateWork[1] && s.lateWork[1] <= s.late, `${name}: the recorder worked ${s.lateWork} of the ${s.late} that ${s.label} was late`);
  const t = m.timing;
  if (!t) return;
  check(t.gaps.reduce((a, g) => a + g.ns, 0) === t.total && t.idle + t.host + t.run + t.recorder === t.total, `${name}: the gaps add up`);
  for (const g of t.gaps) {
    check(g.overhead >= 0 && g.overhead <= g.ns, `${name}: the recorder worked ${g.overhead} of the ${g.ns} before line ${g.line + 1}`);
    const w = t.pos[g.line] - t.pos[g.line - 1];
    check(w >= 1 - 1e-9 && (w < 1 + 1e-9 || Math.abs(w - g.own * t.scale) < 1e-6), `${name}: the gap before line ${g.line + 1} is a column, or to scale`);
  }
  check(t.pos[m.lines.length - 1] < 2 * m.lines.length, `${name}: the time view is at most twice as wide`);
}
for (const id of ['ex-wait', 'ex-handler', 'ex-lend']) {
  const { lines, skipped } = M.parse(ex(id));
  const m = M.build(lines);
  invariants(id, m);
  console.log('==', id, 'lines', lines.length, 'skipped', skipped);
  for (const k of ['recorded', 'earliest', 'latest']) {
    const perm = new Set(m.col[k]).size === lines.length;
    console.log('  ', k, 'topological:', topo(m, m.col[k]), 'permutation:', perm,
      'order:', m.col[k].map((c, i) => [c, i + 1]).sort((a, b) => a[0] - b[0]).map(x => x[1]).join(' '));
  }
  console.log('   turns:', m.turns.map(t => `${t.who}[${t.lines.map(i => i + 1)}]${t.idle ? 'idle' : ''}`).join(' '));
  for (const r of m.runs) console.log('   run', r.obj, 'lines', r.lines.map(i => i + 1).join(','),
    'after', r.lo < 0 ? 'start' : m.spine[r.lo] + 1, 'before', r.hi === Infinity ? 'end' : m.spine[r.hi] + 1,
    'pickfree after', r.pf < 0 ? 'start' : m.spine[r.pf] + 1, 'delivery', r.delivery);
  console.log('   subtasks', m.subtasks.map(s => `${s.label}:${s.call + 1}-${s.end == null ? '?' : s.end + 1}`).join(' '));
  console.log('   objects', m.objects.map(o => `${o.label} owner=${o.owner} birth=${o.birth == null ? '-' : o.birth + 1}`).join(' | '));
  for (const o of m.objects) console.log('   states', o.label, show(o).join(' '));
}

// The pair states, against ones derived by hand. A lane that is not listed must have none.
const g = (kind, data, ...pairs) => {
  const op = Object.keys(data?.event ?? {})[0] ?? kind;
  const end = /Write(Start)?$|WritableDrop$/.test(op) ? 'Readable' : 'Writable';
  return { side: { Guest: '#task-1' }, effects: pairs.map(label => ({ [end]: label })), [kind]: data };
};
const h = (obj, kind, data = null) => ({ side: { Host: obj }, [kind]: data });
const copy = (end, len, result) => ({ end, len, result });
const copied = (count, result = 'Completed') => ({ Copied: { count, result } });
const event = (source, kind, count, result = 'Completed') => ({ source, event: { [kind]: count == null ? result : { count, result } } });
const done = (count, items = null) => ({ count, items, result: 'Completed' });
const readDone = count => done(count, JSON.stringify(Array(count).fill(1)));
const text = lines => lines.map(l => JSON.stringify(l)).join('\n');
const exact = M.parse(text([
  g('Read', copy('#p', 1, 'Blocked'), '#stale'),
  g('Callback', event('#p', 'StreamRead', 1)),
  g('CancelRead', { end: '@0:1', result: 'Blocked' }, '#p', '@0:2'),
  g('Callback', { source: '#subtask-1', event: { Subtask: { ret: null } } }),
])).lines;
check(exact.map(l => l.pairs.join()).join('|') === '#p|#p|#p|', 'logical pairs, raw handles and subtask deliveries');
function states(name, trace, want) {
  const m = M.build(M.parse(trace).lines);
  invariants(name, m);
  for (const label of new Set([...Object.keys(want), ...m.objects.map(o => o.label)])) {
    const o = m.objects.find(o => o.label === label), got = o ? show(o).join(' ') : 'no lane';
    check(got === (want[label] || ''), `${name}: ${label}\n  want ${want[label] || ''}\n  got  ${got}`);
  }
  return m;
}
states('guest reader closes before host collection', text([
  h('#future-1', 'HostWrite', { items: '[ok]' }),
  g('GuestReadableDrop', '@0:5', '#future-1'),
  h('#future-1', 'HostDone', { count: 0, items: null, result: 'Dropped' }),
]), { '#future-1': 'host:flight 1-2 host:done 2-3' });
const response = states('ex-wait', ex('ex-wait'), {
  // The second read finds the write used up, and is in flight until the guest's drop.
  '#stream-1': 'guest:flight 4-8 guest:done 8-19 host:done 8-9 host:flight 10-21',
  '#future-1': 'guest:flight 5-11 guest:done 11-23 host:done 11-12',
  '#future-2': 'host:flight 14-15',
});
const collected = response.lines.find(l => l.kind === 'ExportRet').i;
const resolved = response.lines.find(l => l.kind === 'TaskReturn').i;
check(response.preds[collected].includes(resolved) && !response.soft[collected].includes(collected - 1),
  'export collection follows task.return independently of later guest work');
states('ex-handler', ex('ex-handler'), { '#stream-1': 'host:flight 8-9' });
states('ex-lend', ex('ex-lend'), {});
// A whole request, recorded: the guest slept 253.1 ms by its own clock, which it read around the wait.
const wait = M.build(M.parse(ex('ex-timed')).lines), slept = wait.subtasks.find(s => s.label === '#subtask-4');
invariants('ex-timed', wait);
check(slept.time === 252507875 && slept.late === 120584, `ex-timed: the host took ${slept.time}, the guest was ${slept.late} late`);
check(wait.subtasks.every(s => (s.returnedAt == null) === (s.end === s.call + 1)), 'ex-timed: only the result the guest got late has times');
check(wait.timing.gaps.find(g => g.line === slept.end).by === 'idle', 'ex-timed: the guest is idle in the wait');
check(M.parse(text([h('#stream-1', 'HostDrop')])).skipped === 1, 'a resource drop needs a handle');
states('host reader closes during a host write', text([
  h('#stream-1', 'HostWrite', { items: '[1]' }),
  h('#stream-1', 'HostReadableDrop'),
  h('#stream-1', 'HostDone', { count: 0, items: null, result: 'Dropped' }),
  h('#stream-1', 'HostWritableDrop'),
]), { '#stream-1': 'host:flight 1-3' });
states('both ends held by host', text([
  h('#stream-1', 'HostRead', { capacity: 1 }),
  h('#stream-1', 'HostWrite', { items: '[1]' }),
  h('#stream-1', 'HostDone', done(1)),
  h('#stream-1', 'HostDone', readDone(1)),
]), { '#stream-1': 'host:flight 1-4 host:flight 2-3' });
const sync = states('synchronous read', text([
  g('ReadStart', { end: '@0:1', len: 1 }, '#p'),
  h('#p', 'HostWrite', { items: '[1]' }),
  h('#p', 'HostDone', done(1)),
  g('Read', copy('@0:1', 1, copied(1)), '#p'),
].map((line, at) => ({ ...line, at }))), { '#p': 'guest:flight 1-2 guest:done 2-4 host:done 2-3' });
check(sync.turns.length === 2 && sync.timing.idle === 3, 'a synchronous copy spans two turns');
check(sync.copyAt[0] === sync.copyAt[3] && !sync.copyAt[0].blocked.length, 'one synchronous copy');
states('host first', text([
  h('#stream-1', 'HostRead', { capacity: 8 }),
  g('Write', copy('@0:1', 0, copied(0)), '#stream-1'), // copies nothing, so completes nothing
  g('Write', copy('@0:1', 4, copied(4)), '#stream-1'),
  h('#stream-1', 'HostDone', readDone(4)),
]), { '#stream-1': 'host:flight 1-3 host:done 3-4' });
states('one guest write, two host reads', text([
  g('Write', copy('@0:1', 88, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostRead', { capacity: 64 }), h('#stream-1', 'HostDone', readDone(64)),
  h('#stream-1', 'HostRead', { capacity: 64 }), h('#stream-1', 'HostDone', readDone(24)),
  g('WaitableSetWaitRet', event('@0:1', 'StreamWrite', 88), '#stream-1'),
]), { '#stream-1': 'guest:flight 1-2 guest:done 2-6 host:done 2-3 host:done 4-5' });
states('cancels', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('CancelRead', { end: '@0:1', result: copied(0, 'Cancelled') }, '#stream-1'), // in time
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-1', 'HostDone', done(1)),
  g('CancelRead', { end: '@0:1', result: copied(1) }, '#stream-1'), // too late
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('CancelRead', { end: '@0:1', result: 'Blocked' }, '#stream-1'), // told by the event
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 0, 'Cancelled'), '#stream-1'),
]), { '#stream-1': 'guest:flight 1-2 guest:flight 3-4 guest:done 4-6 guest:flight 7-9 host:done 4-5' });
states('host drop, and copies the trace never ends', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  h('#stream-1', 'HostWritableDrop'),
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 0, 'Dropped'), '#stream-1'),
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
  h('#future-1', 'HostRead', { capacity: 1 }), h('#future-1', 'HostDone', readDone(1)),
  g('WaitableSetWaitRet', event('@0:7', 'FutureWrite'), '#future-1'),
  g('Write', copy('@0:7', null, 'Blocked'), '#future-1'),
  g('Call', { subtask: '#subtask-2', method: 'm.f', args: ['#future-2'] }),
  h('#future-2', 'HostRead', { capacity: 1 }), h('#future-2', 'HostDone', readDone(1)),
  g('WaitableSetWaitRet', event('@0:7', 'FutureWrite'), '#future-1', '#future-2'),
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
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 1), ...w), g('WaitableSetWaitRet', event('@0:2', 'StreamRead', 1), ...both),
]);
const amb = states('two ends, ambiguous', pairOf(...both), {
  '#stream-1': 'guest:flight 1-3? guest:done 3-5? guest:flight 2-3? guest:done 3-6? host:done 3-end?',
  '#stream-2': 'guest:flight 1-4? guest:done 4-5? guest:flight 2-4? guest:done 4-6? host:done 4-end?',
});
check(amb.findings.ambiguous.length === 4, 'four lines stay ambiguous');
// The host wrote one end only before the first wait, so that is the end it was on.
const one = states('two ends, one written', text([
  g('Read', copy('@0:1', 8, 'Blocked'), ...both), g('Read', copy('@0:2', 8, 'Blocked'), ...both),
  h('#stream-2', 'HostWritableDrop'), h('#stream-1', 'HostWrite', { items: '[1]' }),
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 1), ...both), g('WaitableSetWaitRet', event('@0:2', 'StreamRead', 0, 'Dropped'), ...both),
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
  g('Read', copy('@0:3', 8, 'Blocked'), ...both), g('WaitableSetWaitRet', event('@0:3', 'StreamRead', 1), ...both),
])).lines);
check(inner.lines.every(l => l.meets.length === 2), 'a copy no host line explains keeps its ends');
// The host's write comes after the guest saw its read end, so it did not complete that read.
states('no line completed it', text([
  g('Read', copy('@0:1', 8, 'Blocked'), '#stream-1'),
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 1), '#stream-1'),
  h('#stream-1', 'HostWrite', { items: '[1]' }),
]), { '#stream-1': 'guest:flight 1-2 host:flight 3-end' });
states('starts after the copy did', text([
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-1', 'HostDone', done(1)),
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 1), '#stream-1'),
]), { '#stream-1': 'guest:done 1-3 host:done 1-2' });

// Times: a result at the call site, one a wait gave the guest late, and one a cancel did.
const T = (at, l, called_at, returned_at) => ({ ...l, at, ...(returned_at == null ? {} : { called_at, returned_at }) });
const paused = M.build(M.parse(text([
  T(0, g('Call', { subtask: '#s', method: 'm.f', args: [] })),
  T(2, g('SubtaskCancelStart', '#s')),
  T(4, h('#stream-1', 'HostReadableDrop')),
  T(7, g('SubtaskCancel', { subtask: '#s', result: 'Blocked' })),
  T(8, g('ThreadYieldStart', null)),
  T(13, g('ThreadYield', null)),
  T(14, g('WaitableSetPoll', { source: '#s', event: 'SubtaskCancelled' })),
])).lines);
check(paused.turns.length === 3 && paused.timing.idle === 10, 'only the yield and cancellation intervals are idle');
check(paused.subtasks[0].end === 6 && paused.subtasks[0].how === 'Cancelled', 'blocked cancellation ends at delivery');
const timedLines = [
  T(100, g('Export', { method: 'm.run', args: [] })),
  T(110, g('Call', { subtask: '#subtask-1', method: 'm.f', args: [] })), { ...T(150, g('Ret', { subtask: '#subtask-1', ret: '1' })), overhead: 15 },
  { ...T(160, g('Call', { subtask: '#subtask-2', method: 'm.f', args: [] })), overhead: 4 }, T(170, g('Call', { subtask: '#subtask-3', method: 'm.f', args: [] })),
  T(180, g('CallbackCode', 'Wait')), T(1000, h('#stream-1', 'HostWritableDrop')),
  { ...T(1100, g('Callback', { source: '#subtask-2', event: { Subtask: { ret: '2' } } }), 165, 960), overhead: 50 },
  T(1130, g('SubtaskCancel', { subtask: '#subtask-3', result: { Returned: { ret: '3' } } }), 175, 470),
  T(1140, g('CallbackCode', 'Exit')), T(1150, h('#task-1', 'ExportRet', { ret: null })),
];
const timed = M.build(M.parse(text(timedLines)).lines);
invariants('times', timed);
const same = (got, want, what) => check(JSON.stringify(got) === JSON.stringify(want), `${what}\n  want ${JSON.stringify(want)}\n  got  ${JSON.stringify(got)}`);
same(timed.subtasks.map(s => [s.time, s.late]), [[25, 0], [795, 140], [295, 660]], 'times: the host took, and the guest was late by');
same(timed.timing.gaps.filter(x => x.by === 'idle').map(x => [x.line + 1, x.own]), [[7, 820], [8, 50], [11, 10]], 'times: the guest is idle');
// The recorder's 15 of the call's 40, 4 of the guest's 10 and 50 of the idle 100 are left out.
same(timed.timing.gaps.map(x => [x.by, x.own]).filter((x, i) => [1, 2, 6].includes(i)), [['host', 25], ['run', 6], ['idle', 50]], 'times: without the recorder');
// The 50 is all after #subtask-2 and #subtask-3 returned, since the line before it is.
same(timed.subtasks.map(s => s.lateWork), [null, [50, 50], [50, 50]], 'times: the recorder made them late by');
// The host returned at 30, 20 after the line before: at least 20 of the 40 came after, if the work fits, and at most all.
const late = (returned, overhead) => M.build(M.parse(text([
  T(0, g('Call', { subtask: '#subtask-1', method: 'm.f', args: [] })), T(10, g('CallbackCode', 'Wait')),
  { ...T(100, g('Callback', { source: '#subtask-1', event: { Subtask: { ret: '1' } } }), 5, returned), overhead },
])).lines);
const lateBy = (...a) => late(...a).subtasks[0].lateWork;
same([lateBy(30, 40), lateBy(30, 15), lateBy(80, 40)], [[20, 40], [0, 15], [0, 20]], 'times: the recorder worked, before the return or after');
// Of the 70 after 30, 30 without the recorder: 3/5 of the gap's own 50, which is 2.5 columns wide.
same([late(30, 40).timing.place(30), late(80, 40).timing.place(80), timed.timing.place(1000), +timed.timing.place(960).toFixed(2)], [2, 3.5, timed.timing.pos[6], 13.75], 'times: where the host returned, in columns');
same([timed.timing.total, timed.timing.idle, timed.timing.host, timed.timing.run, timed.timing.recorder], [1050, 880, 25, 76, 69], 'times: in all');
same(timed.findings.slow.map(t => [t.label, t.time]), [['#task-1', 981], ['#subtask-2', 795], ['#subtask-3', 295], ['#subtask-1', 25]], 'times: slowest first');
same(timed.findings.late, [], 'times: a result late by less than the runtime takes is not worth a look');
// The same in µs. Less the recorder's 50, they were late by 660 - 50 and 140 - 50.
const scaled = M.build(M.parse(text(timedLines.map(l => {
  const o = { ...l };
  for (const k of ['at', 'overhead', 'called_at', 'returned_at']) if (k in o) o[k] *= 1000;
  return o;
}))).lines);
same(scaled.findings.late.map(x => [x.label, x.line + 1, x.time]), [['#subtask-3', 9, 610e3], ['#subtask-2', 8, 90e3]], 'times: latest first');
same(timed.findings.unfinished, [], 'all finished');
same(timed.findings.races, [], 'no two events at once');

// Two blocked copies: the host completes both, and the guest gets the second's event first. Each
// line but the first has 10 of overhead. A third copy and a call never end, nor does the export.
const strips = M.build(M.parse(text([
  g('Export', { method: 'm.run', args: ['#stream-1', '#stream-2'] }),
  g('Read', { end: '@0:1', len: 4, result: 'Blocked' }, '#stream-1'),
  g('Read', { end: '@0:2', len: 4, result: 'Blocked' }, '#stream-2'),
  h('#stream-1', 'HostWrite', { items: '[1]' }), h('#stream-1', 'HostDone', { count: 1, items: null, result: 'Completed' }),
  h('#stream-2', 'HostWrite', { items: '[1]' }), h('#stream-2', 'HostDone', { count: 1, items: null, result: 'Completed' }),
  g('WaitableSetWaitRet', event('@0:2', 'StreamRead', 1), '#stream-2'),
  g('WaitableSetWaitRet', event('@0:1', 'StreamRead', 1), '#stream-1'),
  g('Read', { end: '@0:1', len: 4, result: 'Blocked' }, '#stream-1'),
  g('Call', { subtask: '#subtask-1', method: 'm.f', args: [] }),
].map((l, i) => ({ ...l, at: i * 100, overhead: i ? 10 : 0 })))).lines);
invariants('strips', strips);
const times = l => strips.objects.find(o => o.label === l).pair.states.map(s => `${s.side}:${s.state} ${s.from + 1}-${s.to == null ? 'end' : s.to + 1} ${s.time}`);
same(times('#stream-1'), ['guest:flight 2-4 180', 'guest:done 4-9 450', 'guest:flight 10-end null', 'host:done 4-5 null'], 'strips: first stream');
same(times('#stream-2'), ['guest:flight 3-6 270', 'guest:done 6-8 180', 'host:done 6-7 null'], 'strips: second stream');
same(strips.findings.races, [{ line: 7, got: '#stream-2', others: ['#stream-1'] }], 'strips: the other event was ready too');
same(strips.findings.unfinished.map(x => [x.line + 1, x.what, x.label]), [[1, 'export', '#task-1'], [10, 'read', '#stream-1'], [11, 'call', '#subtask-1']], 'strips: never finished');
// 11 lines in 981: a column is 89.2 of time, so the gap of 820 alone is wider.
same(timed.timing.pos.map(x => +x.toFixed(2)), [0, 1, 2, 3, 4, 5, 14.19, 15.19, 16.19, 17.19, 18.19], 'times: columns');
check(timed.lines.every(l => l.kind !== 'at') && !M.build(M.parse(text([...timedLines, g('ThreadYield', null)])).lines).timing, 'no time view if a line has no time');
check(!M.build(M.parse(text([timedLines[1], timedLines[0]])).lines).timing, 'no time view if the times go back');

// The viewer keeps the lines the trace crate keeps, orders them the same and prints them the same.
// The .txt files are the crate's (crates/trace/src/samples.rs): `<line> [<predecessors>] <text>`.
const samples = path.join(__dirname, '../crates/trace/samples'), names = fs.readdirSync(samples).filter(f => f.endsWith('.trace'));
check(names.length > 0, `no samples in ${samples}`);
for (const f of names) {
  const p = M.parse(fs.readFileSync(path.join(samples, f), 'utf8')), m = M.build(p.lines);
  invariants(f, m);
  const got = m.lines.map(l => `${l.i + 1} [${[...m.preds[l.i]].sort((a, b) => a - b).map(j => j + 1).join(' ')}] ${M.display(l)}`);
  const want = fs.readFileSync(path.join(samples, f.replace(/trace$/, 'txt')), 'utf8').split('\n').slice(0, -1);
  check(got.length === want.length, `${f}: the viewer keeps ${got.length} lines, the crate ${want.length}`);
  const i = got.findIndex((l, i) => l !== want[i]);
  check(i < 0 || i >= want.length, `${f}: the viewer and the crate differ\n  crate   ${want[i]}\n  viewer  ${got[i]}`);
  console.log('== sample', f, 'lines', got.length, 'skipped', p.skipped);
}

for (const f of process.argv.slice(3)) {
  const p = M.parse(fs.readFileSync(f, 'utf8')), m = M.build(p.lines);
  invariants(f, m);
  console.log('==', f, 'lines', p.lines.length, 'skipped', p.skipped, 'ambiguous', m.findings.ambiguous.length, 'narrowed', m.findings.narrowed.length, 'races', m.findings.races.length, 'unfinished', m.findings.unfinished.length,
    ...(m.timing ? ['ns', m.timing.total, 'idle', m.timing.idle, 'host', m.timing.host, 'run', m.timing.run, 'recorder', m.timing.recorder, 'late', m.findings.late.length] : ['no times']));
  for (const o of m.objects) console.log('   states', o.label, show(o).join(' '));
}
console.log(failed ? `${failed} checks failed` : 'all checks passed');
process.exitCode = failed ? 1 : 0;
