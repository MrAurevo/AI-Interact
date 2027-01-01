// The cards of finished missions: asked, waiting for the next one, filed, and the one that follows. Made-up data only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { asSaid, cardsOf, figures, heirOf, isDue, messagesOf, pick } from '../../ui/coordination/board-model.js';

const mate = (name, state, over = {}) => ({ key: name.toUpperCase(), name, role: null, lead: false, state, ...over });
const folder = (id, over = {}) => ({ key: `k-${id}`, project: 'p1', base: 'project', sub: `AI-Coordination\\${id}`, id, title: 'T', level: 'standard', state: 'doing', toClose: true, updatedMs: 1000, members: [mate('Claude', 'validated', { lead: true })], lots: [], files: [{ name: 'MISSION.md', state: 'ok' }], progress: { done: 2, total: 2, percent: 100 }, ...over });
const kept = (id, choice, over = {}) => ({ key: `f:k-${id}`, choice, id, next: 'AB-2', project: 'p1', private: false, title: 'T', level: 'standard', members: [{ name: 'Claude', role: 'Plan', lead: true, agents: [{ name: 'dev', about: 'x' }] }], sinceMs: 5, ...over });
const snap = (over) => ({ config: { root: 'D:\\C', projects: [{ id: 'p1', label: 'P', path: 'D:\\P', private: false }] }, folders: [folder('AB-1')], missions: [], made: [], ...over });
const one = (over) => cardsOf(snap(over))[0];

test('asked: open, not "to check"', () => {
  for (const state of ['doing', 'validated', 'closed']) { const c = one({ folders: [folder('AB-1', { state })], settled: [kept('AB-1', 'ask')] }); assert.deepEqual([c.closed, c.odd, c.waits, c.state], [false, false, false, state === 'doing' ? 'delivered' : state]); }
  assert.equal(figures(cardsOf(snap({ settled: [kept('AB-1', 'ask')] }))).check, 0);
});

test('no line, or a cancelled mission: nothing changes', () => {
  assert.deepEqual([one({}).odd, one({}).settled], [true, undefined]);
  for (const choice of ['ask', 'wait', 'close']) { const c = one({ folders: [folder('AB-1', { state: 'cancelled' })], settled: [kept('AB-1', choice)] }); assert.deepEqual([c.closed, c.settled], [true, undefined]); }
  assert.equal(one({ settled: [kept('AB-1', 'later')] }).settled, undefined);
});

test('waiting: open, same team, no percentage, and its documents still tell the rest', () => {
  const c = one({ settled: [kept('AB-1', 'wait')] });
  assert.deepEqual([c.state, c.closed, c.progress, c.next, c.members[0].agents[0].name, isDue(c), messagesOf(c)], ['next', false, null, 'AB-2', 'dev', false, []]);
  assert.deepEqual([asSaid(c).state, asSaid(c).progress.percent, asSaid(c).members[0].state], ['doing', 100, 'validated']);
  assert.equal(pick([c], { state: 'open' }).length, 1);
});

test('waiting without its documents: still there; asked or closed: not', () => {
  const c = one({ folders: [], settled: [kept('AB-1', 'wait')] }); assert.deepEqual([c.id, c.state, c.docs, c.title, c.projectName], ['AB-1', 'next', null, 'T', 'P']);
  for (const choice of ['ask', 'close']) assert.equal(cardsOf(snap({ folders: [], settled: [kept('AB-1', choice)] })).length, 0);
  const p = one({ folders: [], settled: [kept('AB-1', 'wait', { project: 'left', private: true, title: 'Name' })] }); assert.deepEqual([p.private, p.title, p.projectName], [true, null, null]);
});

test('closed: filed, and the one that follows is found in the same project only', () => {
  const all = cardsOf(snap({ folders: [folder('AB-1'), folder('AB-2', { after: 'AB-1', toClose: false })], settled: [kept('AB-1', 'close')] })), old = all.find((c) => c.id === 'AB-1');
  assert.deepEqual([old.closed, old.state, asSaid(old).closed, heirOf(old, all).id, heirOf({ ...old, project: 'p2' }, all)], [true, 'delivered', false, 'AB-2', null]);
});

test('one file for everything: the next mission keeps the key of the last one, and is not filed with it', () => {
  const own = (id) => folder(id, { key: 'own', base: 'files', after: 'AB-1', toClose: false }), line = { ...kept('AB-1', 'close'), key: 'f:own' };
  const c = one({ folders: [own('AB-2')], settled: [line] }); assert.deepEqual([c.closed, c.settled, c.state, c.after], [false, undefined, 'doing', 'AB-1']);
  assert.equal(one({ folders: [own('ab-1')], settled: [line] }).closed, true);
});

test('`after` is read on the entry of `made` too', () => {
  const made = { key: 'm1', id: 'AB-2', project: 'p1', folder: 'D:\\P', title: 'T', members: [], createdMs: 1, found: false, after: 'AB-1' };
  assert.equal(one({ folders: [], made: [made] }).after, 'AB-1');
  assert.equal(one({ folders: [folder('AB-2', { toClose: false })], made: [{ ...made, found: true }] }).after, 'AB-1');
});

test('a mission of the register shows the level and the team it has from the one before', () => {
  const f = (value) => ({ value, origin: 'declared', source: 'TASKS.md:3' }), m = { id: 'AB-2', title: f('T'), owner: f('claude'), project: f('p1'), status: f('IN_PROGRESS'), disagreements: [], after: 'AB-1', level: 'advanced', members: kept('AB-1', 'close').members.concat({ name: 'Codex', role: 'Tests', lead: false, agents: [] }) };
  const c = one({ folders: [], missions: [m] }), { level, members, ...bare } = m, old = one({ folders: [], missions: [bare] });
  assert.deepEqual([c.level, c.members.map((x) => [x.name, x.role, x.lead, x.agents.length]), c.members[0].state === old.members[0].state], ['advanced', [['Claude', 'Plan', true, 1], ['Codex', 'Tests', false, 0]], true]);
  assert.deepEqual([old.level, old.members.length], [null, 1]);
});

test('a tile without a form has no starting message', () => {
  const made = { key: 'own', id: 'AB-2', project: 'p1', folder: 'D:\\P', title: 'T', members: [], createdMs: 9e12, found: true, draft: null, inherited: true };
  assert.equal(isDue(one({ folders: [folder('AB-2', { key: 'own', base: 'files', toClose: false })], made: [made] })), false);
  assert.equal(one({ folders: [], made: [{ ...made, found: false }] }).state, 'waiting');
  assert.equal(one({ folders: [folder('AB-2', { key: 'own', base: 'files', state: 'ready', toClose: false })], made: [made] }).state, 'waiting');
});
