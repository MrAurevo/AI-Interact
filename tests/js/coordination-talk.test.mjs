// The conversation behind a card: which one is shown, and what goes back to the app. Made-up data only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { cardsOf } from '../../ui/coordination/board-model.js';
import { hasTalk, talkFor } from '../../ui/coordination/live-model.js';
import { createCoordinationApi } from '../../ui/coordination/api.js';

const mate = (key, name = key, over = {}) => ({ key, ai: 'claude', name, state: 'rest', done: null, total: null, lastMs: 5, sub: false, ...over });
const folder = (key, project = 'p1') => ({ key, project, base: 'project', sub: 'AI-Coordination\\AB-1', id: key, title: 'T', level: 'standard', state: 'doing', toClose: false, updatedMs: 1000, members: [], lots: [], progress: null, toCheck: 0, files: [] });
const team = { key: 't1', how: 'family', project: null, projectName: 'Garden', private: false, folder: 'D:\\Demo\\Garden', title: 'Calendar', lead: mate('m1', 'Lead'), agents: [mate('m2', 'Window')], others: [], state: 'doing', followed: true, updatedMs: 1 };
const snap = (talks, over = {}) => ({ config: { root: 'D:\\C', projects: [{ id: 'p1', label: 'Orchard', path: 'D:\\P', private: false }, { id: 'p2', label: 'Hidden', path: 'D:\\S', private: true }] }, folders: [folder('k1'), folder('k2', 'p2')], missions: [], made: [], teams: [team], talks, ...over });
const of = (s, key) => talkFor(cardsOf(s).find((c) => c.key === key), s);

test('the one of the card, and the others in the order of the engine', () => {
  const s = snap([{ card: 'f:k9', talk: mate('x'), others: [] }, { card: 'f:k1', talk: mate('a', 'Lead', { archived: true }), others: [mate('c'), mate('b')], chosen: true }]), got = of(s, 'f:k1');
  assert.deepEqual([got.card, got.talk.key, got.talk.name, got.talk.ai, got.talk.archived, got.others.map((m) => m.key), got.others[0].archived, got.chosen], ['f:k1', 'a', 'Lead', 'Claude', true, ['c', 'b'], false, true]);
  assert.equal(hasTalk(cardsOf(s).find((c) => c.key === 'f:k1'), s), true);
});

test('not sure, nothing found, and nothing said are three things', () => {
  const s = snap([{ card: 'f:k1', talk: null, others: [mate('a')] }]), none = snap([{ card: 'f:k1', talk: null, others: [] }]), card = (x) => cardsOf(x).find((c) => c.key === 'f:k1');
  assert.deepEqual([of(s, 'f:k1').talk, hasTalk(card(s), s)], [null, true]);
  assert.deepEqual([of(none, 'f:k1').others, hasTalk(card(none), none)], [[], false]);
  for (const talks of [undefined, null, []]) assert.deepEqual([of(snap(talks), 'f:k1'), hasTalk(card(snap(talks)), snap(talks))], [null, false]);
});

test('the first of the others is the likely one only when the engine says so', () => {
  const likely = (over) => of(snap([{ card: 'f:k1', talk: null, others: [mate('a'), mate('b')], ...over }]), 'f:k1').likely;
  assert.deepEqual([likely({ likely: true }), likely({ likely: false }), likely({})], [true, false, false]);
});

test('a private project: no title, even if one was sent', () => {
  const got = of(snap([{ card: 'f:k2', talk: mate('a', 'A title'), others: [mate('b', 'Another', { ai: 'codex' })] }]), 'f:k2');
  assert.deepEqual([got.talk.name, got.others[0].name, got.talk.key], ['Claude', 'Codex', 'a']);
  assert.ok(!JSON.stringify(got).includes('A title') && !JSON.stringify(got).includes('Another'));
});

test('a team has no entry: its conversation is the one who leads, and no other is proposed', () => {
  const got = of(snap([]), 't:t1');
  assert.deepEqual([got.talk.key, got.others, got.chosen], ['m1', [], false]);
});

test('a card made here is found by its own key when the engine gives that one', () => {
  const made = { key: 'z1', id: 'k1', project: 'p1', folder: 'D:\\P', title: 'T', level: 'standard', members: [], files: [], dirs: [], createdMs: 1 };
  const s = snap([{ card: 'c:z1', talk: mate('a'), others: [] }], { made: [made] }), card = cardsOf(s).find((c) => c.made?.key === 'z1');
  assert.equal(talkFor(card, s).card, 'c:z1');
});

test('only keys go back to the app, in the words a Rust test looks for', async () => {
  const calls = [], api = createCoordinationApi(async (...a) => { calls.push(a); });
  await api.showTalk('a'); await api.pickTalk('f:k1', 'a'); await api.pickTalk('f:k1', null);
  assert.deepEqual(calls, [['open_talk', { key: 'a' }], ['choose_talk', { card: 'f:k1', key: 'a' }], ['choose_talk', { card: 'f:k1', key: null }]]);
  const src = readFileSync(new URL('../../ui/coordination/api.js', import.meta.url), 'utf8');
  for (const c of ['open_talk', 'choose_talk']) assert.ok(src.includes(`invoke('${c}'`), c);
});
