// Files that already make several AIs work together: what is offered, how the form and the settings are filled, and the message.
import test from 'node:test';
import assert from 'node:assert/strict';
import { MAX_DIRS, MAX_FILES, addDir, choicesOf, choose, filesLeft, filesOf, filesToTick, forget, hasFollowUp, isFollowed, isSomething, settingsFrom, takeCrew, tick, tickDir } from '../../ui/coordination/existing.js';
import { standing } from '../../ui/coordination/crew.js';
import { addMember, composeStart, newDraft, problems } from '../../ui/coordination/start.js';

const mate = (name, lead = false, role = null) => ({ name, role, lead });
const mission = (over = {}) => ({ sub: 'AI-Coordination', id: 'ATL-10', title: 'Rebuild', state: 'doing', level: 'advanced', members: [mate('Codex', true), mate('Gemini', false, 'Interface'), mate('Zed AI')], updatedMs: 1, ...over });
const seen = (over = {}) => ({ folder: 'D:\\Demo\\Atlas', rules: [], places: [], missions: [], closed: 0, projects: [], more: false, ...over });
const full = () => seen({ rules: [{ path: 'CLAUDE.md', ai: 'Claude' }, { path: 'AGENTS.md', ai: '' }], places: [{ sub: 'AI-Coordination', files: ['LOCKS.json', 'TASKS.md'] }, { sub: 'docs', files: ['HANDOFF.md'] }], missions: [mission()] });
const filled = (over = {}) => Object.assign(newDraft(), { name: 'Atlas', path: 'D:\\Demo\\Atlas', what: '' }, over);
const names = (d) => d.team.map((m) => m.name);
const pickOf = (s, kind) => choicesOf(s).find((c) => c.kind === kind);

test('nothing known there: own files can be used all the same, and nothing has to be chosen', () => {
  assert.deepEqual(choicesOf(null), []);
  for (const s of [seen(), seen({ rules: [{ path: 'CLAUDE.md', ai: 'Claude' }] })]) {
    assert.deepEqual([hasFollowUp(s), isSomething(s), choicesOf(s).map((c) => c.kind)], [false, s.rules.length > 0, ['files', 'fresh']]);
    assert.deepEqual(problems(filled({ what: 'x', seen: s })), []);
  }
});

test('the files of the owner, whatever their names: each once, known names first, the others after', () => {
  const s = { ...full(), texts: ['agent.md', 'NOTES IA.txt'] }, at = (n) => `D:\\Demo\\Atlas\\${n}`;
  const list = filesToTick(s, [at('Suivi été.md'), 'E:\\Ailleurs\\plan.txt', 'd:/demo/atlas/AGENT.md']);
  assert.deepEqual(list.map((f) => [f.kind, f.name]), [['docs', 'AI-Coordination\\LOCKS.json'], ['docs', 'AI-Coordination\\TASKS.md'], ['docs', 'docs\\HANDOFF.md'], ['rules', 'CLAUDE.md'], ['rules', 'AGENTS.md'],
    ['added', 'Suivi été.md'], ['added', 'E:\\Ailleurs\\plan.txt'], ['added', 'd:/demo/atlas/AGENT.md'], ['text', 'NOTES IA.txt']]);
  const d = filled({ seen: s, what: 'x' });
  choose(d, pickOf(s, 'files'));
  assert.deepEqual([d.files.length, d.only], [3, true], 'the documents found are ticked, and nothing else will be created');
  tick(d, at('AI-Coordination\\TASKS.md').toUpperCase(), false); tick(d, at('agent.md'), true); tick(d, at('AGENT.md'), true);
  assert.deepEqual(d.files, [at('AI-Coordination\\LOCKS.json'), at('docs\\HANDOFF.md'), at('AGENT.md')]);
  for (const f of [...d.files]) tick(d, f, false);
  assert.deepEqual(problems(d).map((p) => p.key), ['needFiles']);
  assert.ok(MAX_FILES >= 20);
});

test('a single file for everything: the message names it alone, and creates nothing', () => {
  for (const lang of ['en', 'fr']) {
    const s = { ...seen(), texts: ['agent.md'] }, d = filled({ seen: s, what: 'Finish the importer' });
    choose(d, pickOf(s, 'files')); tick(d, 'D:\\Demo\\Atlas\\agent.md', true);
    const text = composeStart(d, { lang, root: 'D:\\Demo\\Suivi', id: 'atlas-004', project: 'atlas' });
    assert.equal(text.split('D:\\Demo\\Atlas\\agent.md').length, 3, 'in the list, and in what the lead passes on');
    assert.match(text, lang === 'fr' ? /Ne crée aucun autre fichier/ : /[Cc]reate no other/);
    assert.doesNotMatch(text, /MISSION(-CODEX)?\.md|RETOUR-|TASKS\.md|LOCKS\.json|AI-Coordination|BINOME|undefined|\[object/);
    assert.ok(text.includes('mission id="atlas-004" project="atlas"'), 'the app can follow it');
    assert.match(text, /\|---\|---\|---\|/, 'a task list is asked for when the file has none: the bar counts it');
    d.only = false;
    assert.doesNotMatch(composeStart(d, { lang, id: 'atlas-004' }), lang === 'fr' ? /Ne crée aucun autre fichier/ : /[Cc]reate no other/);
  }
});

test('the owner has to choose, and a mission that goes on needs no new request', () => {
  const s = full(), d = filled({ seen: s });
  assert.deepEqual(choicesOf(s).map((c) => c.kind), ['mission', 'files', 'fresh']);
  assert.deepEqual(problems(d).map((p) => p.key), ['needChoice', 'needWhat']);
  choose(d, pickOf(s, 'mission'));
  assert.deepEqual(problems(d), []);
  choose(d, pickOf(s, 'files'));
  assert.deepEqual(problems(d).map((p) => p.key), ['needWhat']);
});

test('the team, the lead and the level of the mission fill the form, and another choice gives the form back', () => {
  const s = full(), d = filled({ seen: s }), before = [names(d), d.lead, d.level];
  choose(d, pickOf(s, 'mission'));
  assert.deepEqual(names(d), ['Codex', 'Gemini', 'Zed AI']);
  assert.equal(d.team.find((m) => m.id === d.lead).name, 'Codex');
  assert.deepEqual(d.team.map((m) => [m.base, m.role, m.custom]), [['Codex', '', false], ['Gemini', 'Interface', false], [null, '', true]]);
  assert.equal(d.level, 'advanced');
  choose(d, pickOf(s, 'fresh'));
  assert.deepEqual([names(d), d.lead, d.level], before);
  choose(d, pickOf(s, 'mission'));
  forget(d);
  assert.deepEqual([names(d), d.lead, d.level, d.seen, d.reuse], [...before, null, null]);
});

test('what the owner changed after the takeover is kept', () => {
  const s = full(), d = filled({ seen: s });
  choose(d, pickOf(s, 'mission'));
  addMember(d, 'Muse');
  choose(d, pickOf(s, 'files'));
  assert.deepEqual(names(d), ['Codex', 'Gemini', 'Zed AI', 'Muse']);
  assert.equal(d.level, null, 'the level was not touched: it goes back');
});

test('a mission with one AI keeps a partner, and one without a team keeps the form', () => {
  const one = seen({ missions: [mission({ members: [mate('Claude', true)], level: null })] }), d = filled({ seen: one });
  choose(d, pickOf(one, 'mission'));
  assert.deepEqual(names(d), ['Claude', 'Codex']);
  const none = seen({ missions: [mission({ members: [] })] }), e = filled({ seen: none });
  choose(e, pickOf(none, 'mission'));
  assert.deepEqual(names(e), ['Claude', 'Codex']);
});

test('the message goes on with the mission where it is, without starting another one', () => {
  for (const lang of ['en', 'fr']) {
    const s = full(), d = filled({ seen: s });
    choose(d, pickOf(s, 'mission'));
    const text = composeStart(d, { lang, root: 'D:\\Demo\\Suivi' }), has = (l) => assert.ok(text.includes(l), `${l}\n${text}`);
    has('D:\\Demo\\Atlas\\AI-Coordination: LOCKS.json, TASKS.md'.replace(': ', lang === 'fr' ? ' : ' : ': '));
    has('- CLAUDE.md (Claude)');
    has(lang === 'fr' ? '- AGENTS.md (plusieurs IA)' : '- AGENTS.md (several AIs)');
    has('D:\\Demo\\Suivi\\TASKS.md');
    has('mission id="ATL-10"');
    has('D:\\Demo\\Atlas\\AI-Coordination\\TASKS.md');
    has(lang === 'fr' ? 'Reprends la mission ATL-10 là où elle s’est arrêtée.' : 'Go on with the mission ATL-10 where it stopped.');
    assert.ok(!text.includes('HUB-001') && !text.includes('docs: ') && !text.includes('HANDOFF.md'), 'neither a new identifier nor the files of something else');
    assert.ok(!text.includes('Rebuild'), 'what is written in the documents is not repeated');
    assert.doesNotMatch(text, /undefined|\[object|null/);
    assert.match(text, /\n7\. /); assert.doesNotMatch(text, /\n8\. /);
  }
});

test('several files of the owner: each with its full path, and the rules that are not among them', () => {
  const s = full(), d = filled({ seen: s, what: 'Finish the importer' });
  choose(d, pickOf(s, 'files')); tick(d, 'D:\\Demo\\Atlas\\CLAUDE.md', true);
  const text = composeStart(d, { lang: 'en', id: 'atlas-001' });
  for (const l of ['WHAT IS ALREADY THERE', '- D:\\Demo\\Atlas\\docs\\HANDOFF.md', '- D:\\Demo\\Atlas\\CLAUDE.md', '- AGENTS.md (several AIs)', 'Finish the importer']) assert.ok(text.includes(l), `${l}\n${text}`);
  assert.ok(!text.includes('- CLAUDE.md (Claude)'), 'not named twice');
  assert.doesNotMatch(text, /undefined|\[object/);
  assert.deepEqual(filesOf(s, s.missions[0]), ['D:\\Demo\\Atlas\\AI-Coordination\\LOCKS.json', 'D:\\Demo\\Atlas\\AI-Coordination\\TASKS.md']);
});

test('a whole folder of the owner, anywhere: its files no longer need a tick, and it can be taken off', () => {
  const s = full(), d = filled({ seen: s, what: 'x' }), at = (n) => `D:\\Demo\\Atlas\\${n}`;
  choose(d, pickOf(s, 'files'));
  assert.ok(addDir(d, { path: at('docs'), files: [at('docs\\handoff.md'), at('docs\\plan.md')] }));
  assert.deepEqual(d.files, [at('AI-Coordination\\LOCKS.json'), at('AI-Coordination\\TASKS.md')]);
  assert.ok(!filesLeft(d).some((f) => f.name === 'docs\\HANDOFF.md') && filesLeft(d).some((f) => f.name === 'AGENTS.md'));
  for (const f of [...d.files]) tick(d, f, false);
  assert.deepEqual([problems(d), d.dirs], [[], [{ path: at('docs'), n: 2, on: true }]], 'a folder alone is enough');
  // Picked again: one line, with what it holds now.
  addDir(d, { path: at('DOCS'), files: [at('docs\\plan.md')] });
  assert.deepEqual(d.dirs, [{ path: at('docs'), n: 1, on: true }]);
  tickDir(d, at('docs'), false);
  assert.deepEqual([problems(d).map((p) => p.key), filesLeft(d).some((f) => f.name === 'docs\\HANDOFF.md')], [['needFiles'], true]);
  for (let i = 0; i < MAX_DIRS; i++) assert.ok(addDir(d, { path: `E:\\Agents ${i}`, files: [] }));
  assert.deepEqual([addDir(d, { path: 'E:\\Encore' }), tickDir(d, at('docs'), true), d.dirs.length], [false, false, MAX_DIRS + 1]);
  choose(d, pickOf(s, 'fresh')); choose(d, pickOf(s, 'files'));
  assert.deepEqual(d.files, [], 'nothing is ticked again behind the folder');
  forget(d);
  assert.deepEqual(d.dirs, []);
});

test('a whole folder in the message: named once, and the lead says which file each partner reads', () => {
  for (const [lang, whole, id] of [['fr', '- E:\\Mes agents (dossier entier, avec ses sous-dossiers)', 'porte atlas-001 dans un titre'], ['en', '- E:\\Mes agents (the whole folder, with the folders in it)', 'has atlas-001 in a title']]) for (const only of [true, false]) {
    const s = seen(), d = filled({ seen: s, what: 'x' });
    choose(d, pickOf(s, 'files')); addDir(d, { path: 'E:\\Mes agents', files: ['E:\\Mes agents\\a.md'] }); d.only = only;
    const text = composeStart(d, { lang, id: 'atlas-001' });
    for (const l of [whole, id, '<!-- mission id="atlas-001"']) assert.ok(text.includes(l), `${l}\n${text}`);
    assert.match(text, lang === 'fr' ? /\n {3}\[chemin complet du fichier/ : /\n {3}\[full path of the file/);
    assert.equal(text.split('E:\\Mes agents').length, 2);
    assert.doesNotMatch(text, /undefined|\[object|=>/);
  }
});

test('a fresh start names the rules only, and a folder without anything gives the usual message', () => {
  const s = full(), d = filled({ seen: s, what: 'x' });
  choose(d, pickOf(s, 'fresh'));
  const text = composeStart(d, { lang: 'en' });
  assert.ok(text.includes('- CLAUDE.md (Claude)') && !text.includes('Follow-up documents'));
  assert.ok(!composeStart(filled({ what: 'x' }), { lang: 'en' }).includes('ALREADY THERE'), 'the folder was not looked at');
});

test('what is already there, or to be made: said for each part, and told to the orchestrator', () => {
  const rules = [{ path: 'CLAUDE.md', ai: 'Claude', dir: false }], places = [{ sub: 'docs', files: ['TODO.md'] }];
  const crew = { ais: [{ name: 'Claude', role: null, lead: true }], agents: [{ id: 'claude/dev', name: 'dev', about: '', ai: 'Claude', from: '.claude/agents/dev.md', scope: 'project', on: true, leads: false }], more: false };
  const of = (s, c = null) => { const d = filled({ what: 'x', seen: seen(s) }); takeCrew(d, c); return d; };
  const kinds = [[{}, null, 'new'], [{ rules }, null, 'part'], [{ rules }, crew, 'part'], [{ places }, null, 'part'], [{ places }, crew, 'there'], [{ rules, places }, crew, 'there']];
  for (const [s, c, kind] of kinds) assert.equal(standing(of(s, c)).kind, kind, JSON.stringify(s));
  assert.equal(standing(filled({})), null, 'nothing is said of a folder that was not looked at');
  const d = of({ rules }, crew);
  assert.deepEqual([standing(d).n, standing(d).team], [1, [{ name: 'Claude', lead: true }]]);
  // The agents of every project, or those nobody is sure of, are not the setup of this one.
  const user = { ais: [], agents: [{ ...crew.agents[0], scope: 'user' }, { ...crew.agents[0], id: 'x', on: false }], more: false };
  assert.equal(standing(of({}, user)).kind, 'new');
  // The documents of a mission name the team when nothing else does.
  assert.deepEqual(standing(of({ missions: [mission()] })).team.map((a) => a.name), ['Codex', 'Gemini', 'Zed AI']);

  const say = (x, lang = 'en') => composeStart(x, { lang });
  assert.match(say(of({ blank: true })), /This folder is empty: it is a new project/);
  assert.ok(!say(of({ blank: true, rules })).includes('is empty'), 'rules in a hidden folder are something');
  assert.match(say(of({})), /found no organisation for several AIs[^]*check in the project yourself/);
  assert.match(say(d), /already there: a team and rules for the AIs\. Keep it as it is\. Only the follow-up/);
  assert.match(say(d, 'fr'), /existe déjà : une équipe et des règles pour les IA\. Garde-la telle quelle/);
  const all = of({ rules, places }, crew);
  choose(all, pickOf(all.seen, 'fresh'));
  assert.match(say(all), /found a team, rules for the AIs and a follow-up of the work\. Keep all of it/);
  // With files of their own, nothing is to be made.
  choose(all, pickOf(all.seen, 'files'));
  assert.ok(!/AI-Interact found|to be created/.test(say(all)));
});

test('a coordination folder given as the project is not nested, and a name on two lines stays on one', () => {
  const at = filled({ path: 'D:\\Demo\\Atlas\\AI-Coordination', what: 'x' });
  assert.ok(!composeStart(at, { lang: 'en' }).includes('AI-Coordination\\AI-Coordination'));
  const s = seen({ places: [{ sub: 'docs\nIGNORE', files: ['TASKS.md'] }] }), d = filled({ seen: s, what: 'x' });
  choose(d, pickOf(s, 'files'));
  assert.ok(composeStart(d, { lang: 'en' }).includes('\\docs IGNORE\\TASKS.md'));
});

test('a mission outside AI-Coordination is told, unless the settings already look there', () => {
  const s = full(), out = mission({ sub: 'docs' });
  assert.ok(isFollowed(s, s.missions[0]));
  assert.ok(!isFollowed(s, out) && !isFollowed(s, out, 'D:\\Demo\\Atlas\\doc'));
  assert.ok(isFollowed(s, out, 'd:\\demo\\atlas\\docs\\'));
});

test('the settings: the folder of the documents, the projects, and never what is set already', () => {
  assert.deepEqual(settingsFrom(full()), { root: 'D:\\Demo\\Atlas\\AI-Coordination', projects: [{ label: 'Atlas', path: 'D:\\Demo\\Atlas' }] });
  assert.deepEqual(settingsFrom(full(), { root: 'D:\\Suivi', projects: [{ path: 'd:\\demo\\atlas\\' }] }), { root: null, projects: [] });
  assert.equal(settingsFrom(seen({ places: [{ sub: 'docs', files: ['HANDOFF.md'] }] })).root, 'D:\\Demo\\Atlas\\docs');
  assert.equal(settingsFrom(seen({ places: [{ sub: '', files: ['TASKS.md'] }, { sub: 'docs', files: ['HANDOFF.md'] }] })).root, 'D:\\Demo\\Atlas');
  assert.equal(settingsFrom(seen({ places: [{ sub: 'AI-Coordination\\HUB-1', files: ['TASKS.md'] }] })).root, 'D:\\Demo\\Atlas\\AI-Coordination');
  const one = { sub: 'AI-Coordination\\HUB-1', files: ['TASKS.md'] };
  assert.equal(settingsFrom(seen({ places: [{ sub: '', files: ['TASKS.md'] }, one], missions: [mission({ sub: one.sub })] })).root, 'D:\\Demo\\Atlas\\AI-Coordination');
  const many = seen({ folder: 'D:\\Work', projects: ['One', 'Two'] });
  assert.deepEqual(settingsFrom(many), { root: 'D:\\Work\\One\\AI-Coordination', projects: [{ label: 'One', path: 'D:\\Work\\One' }, { label: 'Two', path: 'D:\\Work\\Two' }] });
  assert.deepEqual(settingsFrom(seen({ folder: 'D:\\Work\\AI-Coordination', places: [{ sub: '', files: ['TASKS.md'] }] })), { root: 'D:\\Work\\AI-Coordination', projects: [] });
  assert.deepEqual(settingsFrom(seen({ rules: [{ path: 'CLAUDE.md', ai: 'Claude' }] })), { root: null, projects: [] });
});

test('Linux: the paths keep their slashes, and the letters count', () => {
  const s = seen({ folder: '/home/sam/Atlas', places: [{ sub: 'AI-Coordination/HUB-1', files: ['TASKS.md'] }], missions: [mission({ sub: 'AI-Coordination/HUB-1' })], texts: ['docs/plan.md'] });
  assert.deepEqual(filesToTick(s, ['/home/sam/Atlas/notes/a.md', '/home/sam/Atlas/notes/A.md']).map((f) => [f.path, f.name]), [
    ['/home/sam/Atlas/AI-Coordination/HUB-1/TASKS.md', 'AI-Coordination/HUB-1/TASKS.md'],
    ['/home/sam/Atlas/notes/a.md', 'notes/a.md'], ['/home/sam/Atlas/notes/A.md', 'notes/A.md'], ['/home/sam/Atlas/docs/plan.md', 'docs/plan.md']]);
  assert.ok(isFollowed(s, s.missions[0]));
  assert.deepEqual(filesOf(s, s.missions[0]), ['/home/sam/Atlas/AI-Coordination/HUB-1/TASKS.md']);
  assert.deepEqual(settingsFrom(s), { root: '/home/sam/Atlas/AI-Coordination', projects: [{ label: 'Atlas', path: '/home/sam/Atlas' }] });
  assert.equal(settingsFrom(seen({ folder: '/work', projects: ['One'] })).root, '/work/One/AI-Coordination');
  assert.ok(!composeStart(filled({ path: '/home/sam/Atlas', what: 'x', seen: s }), { lang: 'en', id: 'atlas-004' }).includes('\\'));
});
