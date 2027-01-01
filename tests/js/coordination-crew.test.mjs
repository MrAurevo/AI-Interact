// The team already there: the agents described in the files go under their AI, by themselves, whoever the AI is.
import test from 'node:test';
import assert from 'node:assert/strict';
import { MAX_AGENTS, absent, agentsOf, chosenOf, foldersOf, isOn, keyOf, ownerOf, pickAgents, placesOf } from '../../ui/coordination/crew.js';
import { choicesOf, choose, forget, isFound, takeCrew } from '../../ui/coordination/existing.js';
import { addMember, composeStart, newDraft, problems, removeMember } from '../../ui/coordination/start.js';
import { askOf, fromKept, kept, promptOf } from '../../ui/coordination/create.js';
import { STRINGS } from '../../ui/i18n.js';

const agent = (ai, name, over = {}) => ({ id: `${ai.toLowerCase()}/${keyOf(name)}`, name, about: '', ai, from: `.claude\\agents\\${name}.md`, scope: 'project', on: true, leads: false, ...over });
const ai = (name, lead = false, role = null) => ({ name, role, lead });
const crew = (ais, agents) => ({ ais, agents, more: false });
const TWELVE = ['orchestrator', 'architect', 'designer', 'dev', 'backend', 'frontend', 'tester', 'reviewer', 'security', 'writer', 'translator', 'release'];
const twelve = () => crew([ai('Claude', true)], TWELVE.map((n) => agent('Claude', n, { leads: n === 'orchestrator', about: n === 'dev' ? 'Writes the code' : '' })));
const filled = (over = {}) => Object.assign(newDraft(), { name: 'Atlas', path: 'D:\\Demo\\Atlas', what: 'Redo the home page' }, over);
const names = (d) => d.team.map((m) => m.name), on = (d, i = 0) => chosenOf(d, d.team[i]).map((a) => a.name);
const withCrew = (c, over) => { const d = filled(over); takeCrew(d, c); return d; };

test('twelve agents described for one AI: one row, its twelve agents under it, and nothing to add', () => {
  const d = withCrew(twelve());
  assert.deepEqual([names(d), on(d), problems(d), isFound(d)], [['Claude'], TWELVE, [], true]);
  const s = composeStart(d, { lang: 'fr' });
  for (const n of TWELVE) assert.ok(s.includes(`  - ${n}${n === 'dev' ? ' : Writes the code' : ''} (.claude\\agents\\${n}.md)`), n);
  assert.match(s, /^Tu es Claude, orchestrateur de cette mission\.\n/);
  assert.match(s, /TRAVAIL AVEC LES AGENTS\n/); assert.match(s, /orchestrator : c’est ton propre rôle d’orchestrateur/);
  assert.match(s, /sous cette forme : Claude \(architect\)/, 'the example is one that works, not the one that leads');
  assert.match(s, /Tu travailles avec tes agents : architect, designer, dev, backend, frontend, tester, reviewer, security et 3 autres\./);
  assert.doesNotMatch(s, /\b(?:undefined|null)\b|\[object|RETOUR-|en collaboration avec/);
  const en = composeStart(d, { lang: 'en' });
  assert.match(en, /^You are Claude, the orchestrator of this mission\.\n/); assert.match(en, /Claude \(architect\)/);
  assert.doesNotMatch(en, /[àâçèéêëîïôùûœ«»]| : |undefined|\b(?:orchestrateur|aucun|les|une)\b/i);
});

test('any AI can be the one that has agents, and each agent goes under its own', () => {
  const d = withCrew(crew([ai('Gemini', true), ai('Codex', false, 'Engine')], [agent('Gemini', 'ui', { from: '.gemini\\agents\\ui.md' }), agent('Codex', 'explorer', { from: '.codex\\agents\\explorer.toml' }), agent('Zed AI', 'helper')]));
  assert.deepEqual([names(d), d.team.map((m) => m.role), d.team.find((m) => m.id === d.lead).name], [['Gemini', 'Codex'], ['', 'Engine'], 'Gemini']);
  assert.deepEqual([on(d, 0), on(d, 1), absent(d)], [['ui'], ['explorer'], [['Zed AI', 1]]]);
  addMember(d, 'Zed AI');
  assert.deepEqual([on(d, 2), absent(d)], [['helper'], []]);
});

test('an agent without an AI belongs to the one that leads, and follows when another one leads', () => {
  const d = withCrew(crew([], [agent('', 'Architecte', { from: 'AGENTS.md' }), agent('', 'Testeur', { from: 'AGENTS.md' })]));
  assert.deepEqual([on(d), placesOf(agentsOf(d, d.team[0]))], [['Architecte', 'Testeur'], ['AGENTS.md']]);
  addMember(d, 'Codex'); d.lead = d.team.at(-1).id;
  assert.equal(ownerOf(d, d.crew.agents[0]).name, 'Codex');
});

test('two sessions of one AI: its agents go to the one that leads, once', () => {
  const d = withCrew(twelve());
  addMember(d, 'Claude');
  assert.deepEqual(names(d), ['Claude 1', 'Claude 2']);
  assert.deepEqual(d.team.map((m) => agentsOf(d, m).length), [12, 0]);
  d.lead = d.team[1].id;
  assert.deepEqual(d.team.map((m) => agentsOf(d, m).length), [0, 12]);
});

test('the agents of every project are shown, and take part only when they are ticked', () => {
  const mine = agent('Claude', 'blogger', { scope: 'user', on: false, from: 'C:\\Users\\sam\\.claude\\agents\\blogger.md' });
  const d = withCrew(crew([], [mine]));
  assert.deepEqual([names(d), isFound(d), on(d), agentsOf(d, d.team[0]).length], [['Claude', 'Codex'], false, [], 1], 'the usual form');
  pickAgents(d, [mine], true);
  assert.deepEqual(on(d), ['blogger']);
  removeMember(d, d.team[1].id);
  assert.deepEqual(problems(d), []);
  pickAgents(d, [mine], false);
  assert.deepEqual(problems(d).map((p) => p.key), ['needAgent']);
});

test('one AI alone needs another one, or an agent that works', () => {
  const d = withCrew(crew([ai('Claude', true)], [agent('Claude', 'orchestrator', { leads: true })]));
  while (d.team.length > 1) removeMember(d, d.team[1].id);
  assert.deepEqual(problems(d).map((p) => p.key), ['needTeam'], 'its own part is not one more at work');
  const e = withCrew(twelve());
  pickAgents(e, e.crew.agents, false);
  assert.deepEqual(problems(e).map((p) => p.key), ['needAgent']);
  for (const lang of ['en', 'fr']) for (const k of ['needAgent', 'needTeam', 'crewFound', 'agents', 'agentsIn', 'agentsOf', 'agentLeads', 'personal', 'personalHint', 'allOn', 'allOff', 'tooManyAgents', 'withAgents', 'addAgents', 'agentsGot', 'agentsNone']) assert.ok(STRINGS[lang][`coord.new.${k}`], `${lang} ${k}`);
});

test('what the owner changed is never undone by what the files say', () => {
  const d = filled(); addMember(d, 'Muse');
  takeCrew(d, twelve());
  assert.deepEqual([names(d), isFound(d), on(d).length], [['Claude', 'Codex', 'Muse'], false, 12], 'the team stays, and its agents are there all the same');
  pickAgents(d, [d.crew.agents[3]], false);
  takeCrew(d, twelve());
  assert.equal(on(d).includes('dev'), false, 'a tick taken off stays off when the files are read again');
});

test('the same team read again keeps its rows, and another folder forgets it', () => {
  const d = withCrew(twelve()), id = d.team[0].id;
  takeCrew(d, twelve());
  assert.equal(d.team[0].id, id);
  forget(d);
  assert.deepEqual([names(d), d.crew, d.picked], [['Claude', 'Codex'], null, {}]);
});

test('no more agents for one AI than the app takes', () => {
  const many = Array.from({ length: MAX_AGENTS + 5 }, (_, i) => agent('Claude', `a${i}`, { on: i < 3 }));
  const d = withCrew(crew([ai('Claude', true)], many));
  assert.equal(pickAgents(d, many, true), false);
  assert.equal(chosenOf(d, d.team[0]).length, MAX_AGENTS);
  assert.equal(many.filter((a) => isOn(d, a)).length, MAX_AGENTS);
  assert.equal(askOf(d).members[0].agents.length, MAX_AGENTS);
});

test('a mission under way whose table names agents: they stay agents of their AI, not AIs of their own', () => {
  const mission = { sub: 'AI-Coordination', id: 'ATL-9', title: 'Rebuild', state: 'doing', level: 'standard', members: [ai('Claude', true), ai('dev'), ai('Tester'), ai('Codex', false, 'Review')], updatedMs: 1 };
  const d = filled({ seen: { folder: 'D:\\Demo\\Atlas', rules: [], places: [{ sub: 'AI-Coordination', files: ['TASKS.md'] }], missions: [mission], closed: 0, projects: [], more: false } });
  takeCrew(d, crew([ai('Claude', true)], ['dev', 'tester', 'writer'].map((n) => agent('Claude', n, { on: n !== 'tester' }))));
  choose(d, choicesOf(d.seen).find((c) => c.kind === 'mission'));
  assert.deepEqual([names(d), on(d)], [['Claude', 'Codex'], ['dev', 'tester', 'writer']]);
});

test('what is kept for the tile gives the same message back, without the agents left out', () => {
  const d = withCrew(twelve());
  pickAgents(d, d.crew.agents.slice(6), false);
  d.agentDirs = ['E:\\Agents'];
  const a = JSON.parse(JSON.stringify(askOf(d))), back = fromKept(JSON.parse(JSON.stringify(kept(d))));
  assert.deepEqual(a.members[0].agents.map((x) => x.name), TWELVE.slice(0, 6));
  assert.deepEqual([on(back), back.agentDirs, back.mine], [TWELVE.slice(0, 6), ['E:\\Agents'], true]);
  const made = { key: 'k', id: 'atlas-001', project: 'atlas', folder: a.path, title: a.title, level: a.level, members: a.members, files: [], dirs: [], draft: a.draft, createdMs: 1, found: false };
  assert.equal(promptOf(made, { lang: 'fr' }), composeStart(d, { lang: 'fr', id: 'atlas-001', project: 'atlas' }));
  for (const bad of [{ agents: 3 }, { agents: [null, {}, { name: 5 }] }, { picked: [] }, { agentDirs: [1, null] }]) assert.doesNotThrow(() => composeStart(fromKept({ ...kept(d), ...bad }), { lang: 'en' }));
});

test('a name is the same however it is typed, and outside folders are told apart', () => {
  for (const n of ['Code Reviewer', 'code-reviewer', 'agent code_reviewer', 'CODE REVIEWER']) assert.equal(keyOf(n), 'code-reviewer');
  assert.equal(keyOf('Développeur'), 'developpeur');
  assert.deepEqual(foldersOf([agent('Claude', 'dev'), agent('Claude', 'x', { from: 'C:\\Users\\sam\\.claude\\agents\\x.md' }), agent('Claude', 'y', { from: '/home/sam/agents/y.md' })]), ['C:\\Users\\sam\\.claude\\agents', '/home/sam/agents']);
});
