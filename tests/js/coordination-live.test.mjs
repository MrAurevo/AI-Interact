// A team found at work: what its line and its card say, and what they never suppose. Made-up data only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { aisOf, cardsOf, everyCard, figures, heirOf, isDue, messagesOf, pick } from '../../ui/coordination/board-model.js';
import { MATES, liveCards, ofTeam, proposed, shownMates, sizeOf } from '../../ui/coordination/live-model.js';
import { teamPrompts } from '../../ui/coordination/team-prompts.js';

const mate = (key, name, state = 'doing', done = 0, total = 0, ai = 'Claude') => ({ key, ai, name, state, done, total, lastMs: 5 });
const team = (over = {}) => ({ key: 't1', how: 'family', project: null, projectName: 'Garden', private: false, folder: 'D:\\Demo\\Garden', title: 'Calendar', lead: mate('m1', 'Orchestrator', 'doing', 3, 5), agents: [mate('m2', 'Window', 'rest', 4, 4, 'Codex')], others: [mate('m9', 'Old one', 'rest')], state: 'doing', followed: true, updatedMs: 1000, ...over });
const snap = (teams, over = {}) => ({ config: { root: 'D:\\C', projects: [{ id: 'p1', label: 'Orchard', path: 'D:\\P', private: false }, { id: 'p2', label: 'Secret', path: 'D:\\S', private: true }] }, folders: [], missions: [], made: [], teams, ...over });
const folder = { key: 'k1', project: 'p1', base: 'project', sub: 'AI-Coordination\\AB-1', id: 'AB-1', title: 'T', level: 'standard', state: 'doing', toClose: false, updatedMs: 1000, members: [], lots: [], progress: null, toCheck: 0, files: [] };

test('only a team that is followed has a card; the others have a line', () => {
  const s = snap([team({ followed: false }), team({ key: 't2' })]);
  assert.deepEqual([proposed(s).map((x) => x.key), cardsOf(s).map((c) => c.key), sizeOf(s.teams[0])], [['t1'], ['t:t2'], 2]);
  for (const none of [null, {}, snap(undefined)]) assert.deepEqual([proposed(none), liveCards(none)], [[], []]);
});

test('the bar is the steps of the one who leads, full only once they are all done', () => {
  const percent = (done, total) => ofTeam(team({ lead: mate('m1', 'A', 'doing', done, total) }), snap([])).progress?.percent ?? null;
  assert.deepEqual([percent(3, 5), percent(199, 200), percent(5, 5), percent(0, 4), percent(9, 4)], [60, 99, 100, 0, 100]);
  // No list: no bar and no percentage, whatever the others have.
  assert.deepEqual([percent(0, 0), percent(null, null), percent(2, undefined), percent(-1, -3)], [null, null, null, null]);
  assert.deepEqual(ofTeam(team(), snap([])).members.map((m) => [m.name, m.lead, m.done, m.total]), [['Orchestrator', true, 3, 5], ['Window', false, 4, 4]]);
});

test('the states in the words of the board, at rest apart, an unknown one said so', () => {
  const states = ofTeam(team({ state: 'rest', agents: ['decision', 'done', 'rest', 'toString', null].map((s, i) => mate(`a${i}`, 'x', s)) }), snap([]));
  assert.deepEqual([states.state, states.members.map((m) => m.state)], ['rest', ['doing', 'decision', 'delivered', 'rest', 'unknown', 'unknown']]);
});

test('counted and filtered with the other cards, by its AIs and not by the names of its trades', () => {
  const s = snap([team({ agents: [mate('m2', 'Window', 'decision', 0, 0, 'Codex')] }), team({ key: 't2', state: 'rest' })], { folders: [folder] }), cards = cardsOf(s);
  assert.deepEqual(cards.map((c) => c.key), ['t:t1', 'f:k1', 't:t2']);
  assert.deepEqual([figures(cards).decision, figures(cards).open, figures(cards).check, figures(cards).blocked], [1, 3, 0, 0]);
  assert.deepEqual([aisOf(cards), pick(cards, { ai: 'codex' }).length, pick(cards, { ai: 'window' }).length], [[['claude', 'Claude'], ['codex', 'Codex']], 2, 0]);
});

test('nothing of the documents is said of it', () => {
  const [c] = cardsOf(snap([team()], { alerts: [{ id: 'a', kind: 'report', card: 'k1', who: [] }] }));
  assert.deepEqual([messagesOf(c), isDue(c), c.files, c.lots, c.toCheck, c.odd, c.closed, heirOf(c, [c])], [[], false, [], [], 0, false, false, null]);
});

test('a card of documents is the same with a team and without', () => {
  const has = cardsOf(snap([team()], { folders: [folder] })).find((c) => c.key === 'f:k1'), [alone] = cardsOf(snap(undefined, { folders: [folder] }));
  assert.deepEqual(has, alone);
});

test('the name of the settings comes first; a private project shows neither name, title nor names', () => {
  assert.equal(ofTeam(team({ project: 'p1' }), snap([])).projectName, 'Orchard');
  const c = ofTeam(team({ project: 'p2' }), snap([]));
  assert.deepEqual([c.private, c.projectName, c.title, c.members.map((m) => m.name), c.live.others.map((m) => m.name)], [true, null, null, ['Claude', 'Codex'], ['Claude']]);
  assert.doesNotMatch(JSON.stringify(teamPrompts(c.live.team, 'en')), /Garden|Secret|Orchestrator|Window|D:/);
});

test('a name on one line, and its AI when there is none', () => {
  assert.deepEqual(ofTeam(team({ lead: mate('m1', ' Two\nlines\u202e '), agents: [mate('m2', null, 'rest', 0, 0, 'Codex'), mate('m3', '', 'rest', 0, 0, '')] }), snap([])).members.map((m) => m.name), ['Two lines', 'Codex', '?']);
});

test('a large team: the lead, then those at work or that wait', () => {
  const agents = Array.from({ length: 20 }, (_, i) => mate(`a${i}`, `n${i}`, i === 18 ? 'decision' : i === 19 ? 'doing' : 'rest')), all = ofTeam(team({ agents }), snap([])).members, shown = shownMates(all);
  assert.deepEqual([shown.length, shown.slice(0, 4).map((m) => m.name)], [MATES, ['Orchestrator', 'n18', 'n19', 'n0']]);
  assert.equal(shownMates(all.slice(0, MATES)).length, MATES);
});

test('the key of an AI is shown by its name, in the filter too', () => {
  const s = snap([team({ lead: mate('m1', null, 'doing', 0, 0, 'claude'), agents: [mate('m2', 'Window', 'rest', 0, 0, 'codex'), mate('m3', '', 'rest', 0, 0, 'toString')] })]), [c] = cardsOf(s);
  assert.deepEqual([c.members.map((m) => m.ai), c.members.map((m) => m.name)], [['Claude', 'Codex', 'toString'], ['Claude', 'Window', 'toString']]);
  assert.deepEqual(aisOf([c]).slice(0, 2), [['claude', 'Claude'], ['codex', 'Codex']]);
  assert.match(teamPrompts(c.live.team, 'en')[0].text, /^Claude, /);
});

test('the shape of the engine: null without a list, null without a name, a sub-agent that cannot lead', () => {
  const m = (key, over) => ({ key, ai: 'Claude', name: null, state: 'rest', done: null, total: null, lastMs: 5, sub: false, ...over });
  const c = ofTeam(team({ how: 'agents', lead: m('m1'), agents: [m('m2', { sub: true, name: 'Explore' }), m('m3', { ai: 'Codex' })] }), snap([]));
  assert.deepEqual([c.progress, c.members.map((x) => [x.name, x.given, x.sub])], [null, [['Claude', '', false], ['Explore', 'Explore', true], ['Codex', '', false]]]);
  // Without the field, every member of such a team is taken for a sub-agent, never the one who leads.
  assert.deepEqual(ofTeam(team({ how: 'agents', agents: [{ key: 'm2', ai: 'Claude' }] }), snap([])).members.map((x) => x.sub), [false, true]);
});

test('a private project: the engine only has the names the owner gave, they are shown; one made private since keeps none', () => {
  const blank = { private: true, projectName: null, folder: null, title: null, lead: mate('m1', null), agents: [mate('m2', 'Given', 'rest')] };
  assert.deepEqual(ofTeam(team(blank), snap([])).members.map((m) => m.name), ['Claude', 'Given']);
  const c = ofTeam(team({ project: 'p2', agents: [mate('m2', 'Real name', 'rest')] }), snap([]));
  assert.deepEqual([c.private, c.projectName, c.title, c.members.map((m) => m.name)], [true, null, null, ['Claude', 'Claude']]);
});

const at = (n, over = {}) => ({ ...folder, key: `k${n}`, id: `AB-${n}`, sub: `AI-Coordination\\AB-${n}`, updatedMs: n, ...over });
const goes = (folders, ...pairs) => cardsOf(snap([], { folders, continues: pairs.map(([key, by]) => ({ key: `f:k${key}`, by: `f:k${by}` })) })), tree = (cards) => cards.map((c) => [c.id, (c.before ?? []).map((x) => x.id)]);

test('a mission that goes on is one card, the one before is a line in it', () => {
  const two = [at(1), at(2)];
  assert.deepEqual(tree(goes(two, [1, 2])), [['AB-2', ['AB-1']]]);
  // Three in a row, or two before the same one: one card and two lines.
  for (const pairs of [[[1, 2], [2, 3]], [[1, 3], [2, 3]]]) { const [c, ...more] = goes([...two, at(3)], ...pairs); assert.deepEqual([c.id, c.before.map((x) => x.id).sort(), more], ['AB-3', ['AB-1', 'AB-2'], []]); }
  // The key of the folder alone is understood too.
  assert.deepEqual(tree(cardsOf(snap([], { folders: two, continues: [{ key: 'k1', by: 'k2' }] }))), [['AB-2', ['AB-1']]]);
});

test('both stay cards when it cannot be said for sure', () => {
  const both = (cards) => cards.map((c) => c.id).sort().join(' ');
  assert.equal(both(goes([at(1), at(2)], [1, 9])), 'AB-1 AB-2');
  assert.equal(both(goes([at(1), at(2)], [9, 2])), 'AB-1 AB-2');
  assert.equal(both(goes([at(1, { state: 'closed' }), at(2)], [1, 2])), 'AB-1 AB-2');
  assert.equal(both(goes([at(1), at(2, { state: 'closed' })], [1, 2])), 'AB-1 AB-2');
  assert.equal(both(goes([at(1), at(2)], [1, 2], [2, 1])), 'AB-1 AB-2');
  assert.equal(both(goes([at(1), at(2)], [1, 1])), 'AB-1 AB-2');
  // Without `continues`, the cards are the same as before.
  const none = cardsOf(snap([], { folders: [at(1), at(2)] }));
  assert.deepEqual([none, none.some((c) => 'before' in c)], [cardsOf(snap([], { folders: [at(1), at(2)], continues: [] })), false]);
});

test('what the one before waits for counts for its card, in the figures and in the filters', () => {
  for (const state of ['decision', 'blocked']) {
    const cards = goes([at(1, { state, toCheck: 2 }), at(2), at(3)], [1, 2]), f = figures(cards);
    assert.deepEqual([f.open, f[state], f.reports, pick(cards, { state }).map((c) => c.id), pick(cards, { state: 'reports' }).map((c) => c.id)], [2, 1, 2, ['AB-2'], ['AB-2']], state);
    assert.deepEqual([cards[0].id, everyCard(cards).length], ['AB-2', 3]);
  }
});

test('a filter also looks at the missions that are ending in a card, and one mission has to match them all', () => {
  const who = (name) => ({ name, role: '', lead: true, state: 'doing', agents: [] });
  const cards = goes([at(1, { level: 'advanced', state: 'blocked', members: [who('Gemini')] }), at(2, { members: [who('Claude')] }), at(3, { members: [who('Codex')] })], [1, 2]), ids = (f) => pick(cards, f).map((c) => c.id).sort().join(' ');
  assert.deepEqual([ids({ level: 'advanced' }), ids({ level: 'standard' }), ids({ level: 'simple' })], ['AB-2', 'AB-2 AB-3', '']);
  assert.deepEqual([ids({ ai: 'gemini' }), ids({ ai: 'claude' }), ids({ ai: 'muse' }), aisOf(cards).map(([k]) => k)], ['AB-2', 'AB-2', '', ['claude', 'codex', 'gemini']]);
  assert.deepEqual([ids({ project: 'p1' }), ids({ project: 'p2' }), ids({ project: '?' })], ['AB-2 AB-3', '', '']);
  // Advanced with Gemini, and blocked: that is AB-1. No mission here is advanced with Claude, nor standard and blocked.
  assert.deepEqual([ids({ level: 'advanced', ai: 'gemini', state: 'blocked' }), ids({ level: 'advanced', ai: 'claude' }), ids({ level: 'standard', state: 'blocked' })], ['AB-2', '', '']);
});

test('every kind of card goes on: of a folder, only declared, made here', () => {
  const declared = { id: 'AB-1', project: { value: 'p1' }, status: { value: 'active' } }, made = (n) => ({ key: `z${n}`, id: `AB-${n}`, project: 'p1', folder: 'D:\\P', title: 'T', level: 'simple', members: [], files: [], dirs: [], draft: null });
  const of = (over, key, by) => tree(cardsOf(snap([], { ...over, continues: [{ key, by }] })));
  assert.deepEqual(of({ folders: [at(1)], made: [made(2)] }, 'f:k1', 'c:z2'), [['AB-2', ['AB-1']]]);
  // Its documents are on the board already, under the key of their folder.
  assert.deepEqual(of({ folders: [at(1), at(2)], made: [made(2)] }, 'f:k1', 'c:z2'), [['AB-2', ['AB-1']]]);
  const keys = cardsOf(snap([], { folders: [at(2)], missions: [declared] })).map((c) => c.key);
  assert.ok(keys.includes('m:AB-1'), String(keys));
  assert.deepEqual(of({ folders: [at(2)], missions: [declared] }, 'm:AB-1', 'f:k2'), [['AB-2', ['AB-1']]]);
});

test('the one before is finished while the next is open: no question, it is closed and the next one follows it', () => {
  const settled = [{ key: 'f:k1', choice: 'close', id: 'AB-1', next: 'AB-2', project: 'p1', private: false, title: 'T', level: 'standard', members: [], sinceMs: 1 }];
  const cards = cardsOf(snap([], { folders: [at(1), at(2, { after: 'AB-1' })], settled, continues: [] })), old = cards.find((c) => c.id === 'AB-1');
  assert.deepEqual([tree(pick(cards, {})), old.closed, old.settled, pick(cards, { state: 'closed' }).map((c) => c.id), heirOf(old, cards).id], [[['AB-2', []]], true, 'close', ['AB-1'], 'AB-2']);
});
