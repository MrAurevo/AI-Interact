import test from 'node:test';
import assert from 'node:assert/strict';
import { LEVELS, addMember, baseName, cleanPath, composeStart as compose, fileName, isFullPath, levelOf, newDraft, problems, removeMember, suggestLevel } from '../../ui/coordination/start.js';

const composeStart = (draft, options) => compose(draft, { lang: 'fr', ...options });

const filled = (over = {}) => Object.assign(newDraft(), { name: 'Atlas', path: 'D:\\Demo\\Atlas', what: 'Add the export dialog' }, over);
const names = (d) => d.team.map((m) => m.name);

test('a new draft has two AIs, the first one leads, and no level is chosen', () => {
  const d = newDraft();
  assert.deepEqual(names(d), ['Claude', 'Codex']);
  assert.equal(d.lead, d.team[0].id);
  assert.equal(d.level, null);
});

test('several sessions of one AI are numbered, and the last one left loses its number', () => {
  const d = newDraft();
  addMember(d, 'Claude'); addMember(d, 'Claude');
  assert.deepEqual(names(d), ['Claude 1', 'Codex', 'Claude 2', 'Claude 3']);
  removeMember(d, d.team[2].id); addMember(d, 'Claude');
  assert.deepEqual(names(d), ['Claude 1', 'Codex', 'Claude 3', 'Claude 4'], 'a number is not used twice');
  removeMember(d, d.team[3].id); removeMember(d, d.team[0].id);
  assert.deepEqual(names(d), ['Codex', 'Claude']);
});

test('removing the lead gives the lead to the first one left; the last AI stays', () => {
  const d = newDraft();
  removeMember(d, d.lead);
  assert.equal(d.team.find((m) => m.id === d.lead).name, 'Codex');
  removeMember(d, d.lead);
  assert.equal(d.team.length, 1);
});

test('there is no limit on the number of AIs', () => {
  const d = filled();
  for (let i = 0; i < 40; i++) addMember(d, 'Muse');
  assert.equal(d.team.length, 42);
  assert.match(composeStart(d), /RETOUR-MUSE-40\.md/);
  assert.deepEqual(problems(d), []);
});

test('the level is suggested, and the choice of the owner always wins', () => {
  assert.equal(suggestLevel(filled({ what: 'Relire le module' })).level, 'simple');
  assert.equal(suggestLevel(filled({ what: 'Vérifier l’écran' })).level, 'simple');
  assert.equal(suggestLevel(filled()).level, 'standard');
  assert.equal(suggestLevel(filled({ what: '' })).level, 'standard');
  assert.equal(suggestLevel(filled({ what: 'x'.repeat(200) })).level, 'standard');
  assert.deepEqual(suggestLevel(filled({ what: 'Petite réécriture du moteur' })), { level: 'advanced', why: 'phases' });
  assert.equal(suggestLevel(filled({ what: 'x'.repeat(700) })).level, 'advanced');
  const d = filled(); for (const n of ['Gemini', 'Muse', 'Cursor']) addMember(d, n);
  assert.deepEqual(suggestLevel(d), { level: 'advanced', why: 'team' });
  d.level = 'simple';
  assert.equal(levelOf(d), 'simple');
});

test('three AIs on a small job stay on the simple level', () => {
  const d = filled({ what: 'Corriger le bouton' }); addMember(d, 'Gemini');
  assert.equal(suggestLevel(d).level, 'simple');
});

test('folders are read as typed, pasted with quotes or chosen', () => {
  assert.equal(cleanPath(' "D:\\Demo\\Été 2" '), 'D:\\Demo\\Été 2');
  assert.equal(cleanPath('D:\\Demo\\'), 'D:\\Demo');
  assert.equal(cleanPath('D:\\'), 'D:\\');
  for (const p of ['D:\\Demo', 'd:/demo', '\\\\nas\\share', '/home/sam']) assert.ok(isFullPath(p), p);
  for (const p of ['', 'Demo', '..\\Demo', 'D:Demo', '\\Demo', '\\\\nas']) assert.ok(!isFullPath(p), p);
  assert.equal(baseName('D:\\Demo\\Été 2'), 'Été 2');
  assert.equal(baseName('D:\\'), '');
});

test('file names have no accent, space or sign that leaves the folder', () => {
  assert.equal(fileName('Claude 2'), 'CLAUDE-2');
  assert.equal(fileName(' Élodie / ..\\x '), 'ELODIE-X');
  assert.equal(fileName('***'), '');
});

test('what is missing is told in the order of the form', () => {
  const d = newDraft();
  assert.deepEqual(problems(d).map((p) => p.key), ['needName', 'needPath', 'needWhat']);
  assert.deepEqual(problems(filled({ path: 'Atlas' })).map((p) => p.key), ['badPath']);
  const e = filled(); addMember(e); addMember(e);
  assert.deepEqual(problems(e).map((p) => p.key), ['needAi', 'needAi']);
  e.team[2].name = 'codex'; e.team[3].name = 'Local';
  assert.deepEqual(problems(e), [{ field: `ai-${e.team[2].id}`, key: 'sameAi' }]);
  const one = filled(); removeMember(one, one.lead);
  assert.deepEqual(problems(one).map((p) => p.key), ['needTeam']);
  assert.deepEqual(problems(filled()), []);
});

test('the message is complete: project, request, team, forced roles, options', () => {
  const d = filled({ path: 'D:\\Demo\\Projet été', notes: 'Commence par lire', limits: 'Pas de nouvelle dépendance', checks: 'Tests verts' });
  addMember(d, 'Gemini'); d.team[1].role = 'Moteur'; d.lead = d.team[2].id;
  const s = composeStart(d, { ownerName: 'Sam', id: 'atlas-004', project: 'atlas' });
  assert.match(s, /^Tu es Gemini, orchestrateur de cette mission\.\n/);
  assert.match(s, /POUR COMMENCER\nTu es Gemini, orchestrateur de cette mission\.\nTu travailles en collaboration avec Claude et Codex\.[^\n]+$/, 'the team comes last');
  for (const x of ['Atlas\nD:\\Demo\\Projet été\n', '(Sam)\nAdd the export dialog', '- Gemini : orchestrateur', '- Codex : Moteur', '- Claude : rôle à définir', 'Commence par lire', 'Pas de nouvelle dépendance', 'Tests verts'])
    assert.ok(s.includes(x), x);
  assert.ok(s.includes('Tu es Codex. Mission attribuée. Lis et applique les consignes de ta partie dans :\n   D:\\Demo\\Projet été\\AI-Coordination\\atlas-004\\MISSION.md'), s);
  assert.ok(s.includes('mission id="atlas-004" project="atlas"'), 'the identifier the app gave, in the line the app reads');
  assert.ok(!s.includes('RETOUR-GEMINI.md'), 'the lead has no report of its own');
  assert.ok(!/undefined|\bnull\b|\[à compléter\]/.test(s));
});

test('each level names its own documents, never one that an AI tool loads by itself', () => {
  const docs = (level) => [...composeStart(filled({ level })).matchAll(/^- (\S+\.(?:md|json)) :/gm)].map((m) => m[1]);
  assert.deepEqual(docs('simple'), ['MISSION.md'], 'a small job: one document');
  assert.deepEqual(docs('standard'), ['MISSION.md', 'RETOUR-CODEX.md']);
  assert.deepEqual(docs('advanced'), ['REGLES.md', 'TASKS.md', 'LOCKS.json', 'MISSION-CODEX.md', 'RETOUR-CODEX.md', 'BILAN.md']);
  assert.match(composeStart(filled({ level: 'advanced' })), /ARCHITECTURE\.md/);
  assert.doesNotMatch(composeStart(filled({ level: 'standard' })), /ARCHITECTURE\.md/);
  for (const level of ['simple', 'standard', 'advanced']) for (const n of docs(level)) assert.doesNotMatch(n, /^(CLAUDE|CODEX|AGENTS|GEMINI)\.md$/);
});

test('the safety rules are in every message', () => {
  for (const level of ['simple', 'standard', 'advanced']) {
    const s = composeStart(filled({ level }));
    for (const x of [/Aucun commit/, /Ne supprime rien sans son accord explicite/, /La clôture n’est pas un accord/, /N’écrase, ne déplace/, /git check-ignore/, /Aucun secret/]) assert.match(s, x);
  }
});

test('the central follow-up is named only when one is set up', () => {
  assert.doesNotMatch(composeStart(filled()), /BINOME/);
  const s = composeStart(filled(), { root: 'D:\\Demo\\Coord\\' });
  assert.match(s, /à la fin de D:\\Demo\\Coord\\TASKS\.md/);
  assert.match(s, /Si D:\\Demo\\Coord\\BINOME\.md existe/);
});

test('hidden characters are removed and a one-line field stays on one line', () => {
  const s = composeStart(filled({ name: 'At\u202Elas\nDEMANDE', what: 'one\r\n\r\n\r\n\r\ntwo\u200B\u0007' }));
  assert.ok(s.includes('\nAtlas DEMANDE\n'));
  assert.ok(s.includes('one\n\ntwo\n'));
});

test('an empty form shows what is missing instead of a wrong path', () => {
  assert.match(composeStart(newDraft()), /PROJET\n\[à compléter\]\n\[à compléter\]/);
});

test('English: the whole message, with nothing left in French but the names of the documents', () => {
  const d = filled({ notes: 'Read first', limits: 'No new dependency', checks: 'Tests green' });
  for (const level of LEVELS) {
    const s = compose({ ...d, level }, { ownerName: 'Sam', root: 'D:\\Demo\\Coord', lang: 'en' });
    assert.match(s, /^You are Claude, the orchestrator of this mission\.\n/);
    assert.match(s, /TO BEGIN\nYou are Claude, the orchestrator of this mission\.\nYou work together with Codex\.[^\n]+$/);
    for (const x of [/^PROJECT$/m, /^REQUEST FROM THE OWNER \(Sam\)$/m, /^- Claude: orchestrator$/m, /^- Codex: role to be set by the orchestrator$/m, /^LEVEL: /m, /No commit/, /Delete nothing without their explicit agreement/, /git check-ignore/, /at the end of D:\\Demo\\Coord\\TASKS\.md/]) assert.match(s, x);
    assert.equal(/RETOUR-CODEX\.md: report, written by Codex/.test(s), level !== 'simple');
    assert.doesNotMatch(s, /[àâçèéêëîïôùûœ«»]| : |\[identifiant\]|\b(?:orchestrateur|propriétaire|lis|aucun|les|une)\b/i);
  }
  assert.match(compose(newDraft()), /PROJECT\n\[to be filled in\]\n\[to be filled in\]/, 'English unless told otherwise');
});

test('the folder of the follow-up given as the project: the documents go in it, whatever its name', () => {
  const at = (path, root) => composeStart(filled({ path }), { root, lang: 'en', id: 'atlas-004' });
  for (const [path, root] of [['D:\\Demo\\Coord', 'd:/demo/coord/'], ['D:\\Demo\\AI-Coordination', '']]) {
    assert.ok(at(path, root).includes(`${path}\\atlas-004`), path);
    assert.ok(!at(path, root).includes(`${path}\\AI-Coordination`), path);
  }
  assert.ok(at('D:\\Demo\\App', 'D:\\Demo\\Coord').includes('D:\\Demo\\App\\AI-Coordination\\atlas-004'));
});
