import test from 'node:test';
import assert from 'node:assert/strict';
import { FILTERS, LEVELS, STATES, aisOf, cardsOf, commonDocs, doersOf, figures, folderPath, foundIn, hide, historyOf, idOf, isDue, messagesOf as messagesIn, newProject, outsideDocs, outsideFor, outsideText as outsideIn, readPrefixes, partOf, pathIn, pick, presenceOf, shielded } from '../../ui/coordination/board-model.js';
import { STRINGS } from '../../ui/i18n.js';

const messagesOf = (card) => messagesIn(card, 'fr'), outsideText = (member, docs) => outsideIn(member, docs, 'fr');

const mate = (name, state, over = {}) => { const key = name.toUpperCase().replace(' ', '-'); return { key, name, role: null, lead: false, reviewer: false, state, from: 'lots', done: 0, total: 0, mission: `MISSION-${key}.md`, report: null, resume: null, replaces: null, reportState: null, reportMs: null, ...over }; };
const folder = (id, over = {}) => ({ key: `k-${id}`, project: 'p1', base: 'project', sub: `AI-Coordination\\${id}`, id, title: 'T', projectName: null, level: 'standard', state: 'doing', updatedMs: 1000, members: [], lots: [], progress: null, toClose: false, toCheck: 0, files: [], ...over });
const files = (...names) => names.map((name) => ({ name, state: 'ok', size: 1, ms: 5 }));
const field = (value) => ({ value, origin: 'declared', source: 'TASKS.md:1' });
const mission = (id, status, over = {}) => ({ id, title: field(`About ${id}`), owner: field('claude'), next: null, project: field('p1'), status: field(status), updated: null, disagreements: [], ...over });
const snap = (over = {}) => ({ config: { root: 'D:\\Coord\\', ownerName: 'Sam', projects: [{ id: 'p1', label: 'Projet été', path: 'D:\\Projet été\\', prefixes: ['AB'], private: false }, { id: 'p2', label: 'Hidden', path: 'D:\\Hidden', prefixes: [], private: true }] }, agents: [], folders: [], missions: [], ...over });
const card = (f, s = {}) => cardsOf(snap({ folders: [f], ...s }))[0];

test('a mission with its own folder is shown once, an older one from its line only, with nothing made up', () => {
  const cards = cardsOf(snap({ folders: [folder('AB-1', { progress: { done: 1, total: 2, percent: 50, weighted: false } })], missions: [mission('ab-1', 'in_progress'), mission('AB-2', 'in_progress'), mission('AB-3', 'completed')] }));
  assert.deepEqual(cards.map((c) => [c.id, c.state, c.progress?.percent ?? null]), [['AB-1', 'doing', 50], ['AB-2', 'doing', null], ['AB-3', 'closed', null]]);
  assert.deepEqual(messagesOf(cards[1]), [], 'no folder, no message');
});

test('the same number in two different projects stays two missions', () => {
  assert.equal(cardsOf(snap({ folders: [folder('AB-1', { project: 'p2' })], missions: [mission('AB-1', 'ready')] })).length, 2);
});

test('what waits for the owner comes first, closed missions last', () => {
  const cards = cardsOf(snap({ folders: [folder('AB-1', { updatedMs: 9 }), folder('AB-2', { state: 'closed', updatedMs: 99 }), folder('AB-3', { members: [mate('Codex', 'decision')] }), folder('AB-4', { state: 'blocked' })] }));
  assert.deepEqual(cards.map((c) => c.id), ['AB-3', 'AB-4', 'AB-1', 'AB-2']);
  assert.deepEqual(figures(cards), { decision: 1, reports: 0, check: 0, blocked: 1, open: 3 });
});

test('an approval asked, or the owner named next, waits for the owner; the owner is not an AI of the team', () => {
  const [a, b] = cardsOf(snap({ missions: [mission('AB-1', 'waiting_approval', { owner: field('Sam') }), mission('AB-2', 'in_progress', { next: field('owner') })] }));
  assert.ok(a.waits && b.waits);
  assert.deepEqual([a.members.length, b.members[0].name], [0, 'Claude']);
});

test('filters by state, project, AI and level', () => {
  const cards = cardsOf(snap({ folders: [folder('AB-1', { members: [mate('Claude 2', 'doing'), mate('Gemini', 'doing')], toCheck: 2 }), folder('AB-2', { level: 'simple', project: 'p2', toClose: true }), folder('AB-3', { state: 'closed' }), folder('AB-4', { project: null, state: 'unknown' })] }));
  const ids = (f) => pick(cards, f).map((c) => c.id).sort();
  assert.deepEqual(ids(), ['AB-1', 'AB-2', 'AB-4']);
  assert.deepEqual(ids({ state: 'all' }).length, 4);
  assert.deepEqual(ids({ state: 'closed' }), ['AB-3']);
  assert.deepEqual(ids({ state: 'reports' }), ['AB-1']);
  assert.deepEqual(ids({ state: 'check' }), ['AB-2', 'AB-4']);
  assert.deepEqual(ids({ project: '?' }), ['AB-4']);
  assert.deepEqual(ids({ project: 'p2' }), ['AB-2']);
  assert.deepEqual(ids({ ai: 'claude' }), ['AB-1']);
  assert.deepEqual(ids({ level: 'simple' }), ['AB-2']);
  assert.deepEqual(aisOf(cards), [['claude', 'Claude'], ['gemini', 'Gemini']]);
});

test('full paths come from the settings, with spaces and accents, and never double a separator', () => {
  assert.equal(folderPath(folder('AB-1'), snap()), 'D:\\Projet été\\AI-Coordination\\AB-1');
  assert.equal(folderPath(folder('AB-1', { base: 'coordination', sub: 'AB-1' }), snap()), 'D:\\Coord\\AB-1');
  assert.equal(folderPath(folder('AB-1', { project: 'gone' }), snap()), null);
});

test('a message is proposed only when its document exists', () => {
  const team = [mate('Claude', 'doing', { lead: true, mission: null }), mate('Codex', 'assigned')];
  assert.deepEqual(messagesOf(card(folder('AB-1', { members: team }))), []);
  const [m] = messagesOf(card(folder('AB-1', { members: team, files: files('MISSION-CODEX.md') })));
  assert.equal(m.text, 'Mission attribuée. Lis et applique les consignes de :\nD:\\Projet été\\AI-Coordination\\AB-1\\MISSION-CODEX.md');
  assert.deepEqual([m.to, m.now], ['Codex', true]);
});

test('each state gives its own sentence, to the right AI', () => {
  const say = (state, over = {}, extra = {}) => messagesOf(card(folder('AB-1', { members: [mate('Claude', 'doing', { lead: true, mission: null }), mate('Codex', state, over)], files: files('MISSION-CODEX.md', 'RETOUR-CODEX.md', 'REPRISE-CODEX.md', 'REPRISE.md', 'BILAN.md'), ...extra }))).filter((m) => m.now).map((m) => [m.kind, m.to, m.doc]);
  const back = (reportState) => ({ report: 'RETOUR-CODEX.md', reportState });
  assert.deepEqual(say('delivered', back('delivered')), [['done', 'Claude', 'RETOUR-CODEX.md']]);
  assert.deepEqual(say('blocked', back('blocked')), [['blocked', 'Claude', 'RETOUR-CODEX.md']]);
  assert.deepEqual(say('decision', back('decision')), [['decision', 'Claude', 'RETOUR-CODEX.md']]);
  assert.deepEqual(say('changes', back('delivered')), [['changes', 'Codex', 'MISSION-CODEX.md']]);
  assert.deepEqual(say('assigned', { reviewer: true }), [['review', 'Codex', 'MISSION-CODEX.md']]);
  assert.deepEqual(say('assigned', { resume: 'REPRISE-CODEX.md', replaces: 'Gemini' }).map((x) => x[0]).sort(), ['mission', 'takeover']);
  assert.deepEqual(say('doing', { report: 'RETOUR-CODEX.md' }), [['progress', 'Claude', 'RETOUR-CODEX.md']], 'a report without a state is never called finished');
  assert.deepEqual(say('doing'), [], 'at work: nothing to pass on');
  assert.deepEqual(say('closed', back('delivered'), { state: 'closed' }), [['validated', 'Claude', 'BILAN.md']]);
  assert.deepEqual(say('cancelled', {}, { state: 'cancelled' }), []);
});

test('a takeover names the AI replaced only when it is written', () => {
  const text = (replaces) => messagesOf(card(folder('AB-1', { members: [mate('Codex', 'assigned', { resume: 'REPRISE-CODEX.md', replaces })], files: files('REPRISE-CODEX.md') })))[0].text;
  assert.match(text('Gemini'), /^Tu reprends la mission de Gemini\. Lis :\n/);
  assert.match(text(null), /^Tu reprends la mission de l’IA précédente\. Lis :\n/);
});

test('presence is what the app sees, never a guess', () => {
  const s = snap({ agents: [{ id: 'claude', state: 'write', sessions: 2, projects: ['p1'] }, { id: 'codex', state: 'offline', sessions: 0, projects: [] }, { id: 'other', state: 'write', sessions: 1, projects: ['p1'] }] });
  assert.equal(presenceOf('Claude 2', 'p1', s), 'here');
  assert.equal(presenceOf('Claude', 'p2', s), 'elsewhere');
  assert.equal(presenceOf('Claude', null, s), 'elsewhere');
  assert.equal(presenceOf('Codex', 'p1', s), 'none');
  assert.equal(presenceOf('Gemini', 'p1', s), 'unknown', 'another session is not taken for Gemini');
});

test('the text for an AI without access to the disk holds its documents in full and says what it cannot claim', () => {
  const c = card(folder('AB-1', { members: [mate('Gemini', 'assigned')], files: files('MISSION-GEMINI.md', 'MISSION-CODEX.md', 'REGLES.md', 'LOCKS.json') }));
  assert.deepEqual(outsideDocs(c, c.members[0]), ['MISSION-GEMINI.md', 'REGLES.md']);
  const text = outsideText(c.members[0], [{ name: 'MISSION-GEMINI.md', text: 'Do this\n' }, { name: 'REGLES.md', text: 'Rules' }]);
  for (const x of ['Tu es Gemini.', 'n’affirme jamais les avoir ouverts', 'RETOUR-GEMINI.md', '===== DOCUMENT : MISSION-GEMINI.md =====\nDo this\n===== FIN', 'Rules']) assert.ok(text.includes(x), x);
});

test('sensitive things of several documents are added up, secrets first', () => {
  const f = foundIn([{ name: 'A', found: [{ kind: 'path', count: 2, lines: [1, 4] }] }, { name: 'B', found: [{ kind: 'secret', count: 1, lines: [3] }, { kind: 'path', count: 1, lines: [2] }] }]);
  assert.deepEqual(f.map((x) => [x.kind, x.count, x.where.length]), [['secret', 1, 1], ['path', 3, 2]]);
});

test('history: what a report declares and when a file changed, newest first, nothing from the future', () => {
  const c = card(folder('AB-1', { members: [mate('Codex', 'delivered', { report: 'RETOUR-CODEX.md', reportState: 'delivered', reportMs: 50 })], files: [{ name: 'TASKS.md', ms: 80, state: 'ok' }, { name: 'BILAN.md', ms: 9e15, state: 'ok' }] }));
  assert.deepEqual(historyOf(c, 100).map((e) => [e.kind, e.name]), [['file', 'TASKS.md'], ['report', 'RETOUR-CODEX.md']]);
});

test('an identifier of several words: the first one is the letters of the project, and only once', () => {
  const s = snap(), of = (id, config = s.config) => newProject('D:\\Demo\\New', { id, projectName: null }, config).prefixes;
  assert.deepEqual([of('SHOP-APP-08'), of('HUB-3'), of('HUB-10.2 A'), of('new-004'), of('SHOP-APP'), of('')], [['SHOP'], ['HUB'], ['HUB'], [], [], []]);
  assert.deepEqual([of('AB-CD-08'), of('AI2-01'), of('WORKSHOP-04'), of('2AI-01')], [[], ['AI2'], ['WORKSHOP'], []]);
});

test('the letters of a project: what is accepted, and what is refused as it was typed', () => {
  assert.deepEqual(readPrefixes(' atl, AI2;Shop-app  hub- '), { prefixes: ['ATL', 'AI2', 'SHOP-APP', 'HUB'], refused: [] });
  assert.deepEqual(readPrefixes('AI 2'), { prefixes: ['AI'], refused: ['2'] });
  assert.deepEqual(readPrefixes(`x 2ai HUB-2 A--B -AB \u00e9t\u00e9 a_b ${'L'.repeat(36)}`), { prefixes: [], refused: ['x', '2ai', 'HUB-2', 'A--B', '-AB', '\u00e9t\u00e9', 'a_b', 'L'.repeat(36)] });
  assert.deepEqual(readPrefixes('L'.repeat(35)).refused, []);
  assert.deepEqual([readPrefixes(''), readPrefixes(' , ; '), readPrefixes(null)], Array(3).fill({ prefixes: [], refused: [] }));
  assert.deepEqual(readPrefixes('atl ATL'), { prefixes: ['ATL'], refused: [] });
});

test('a folder picked becomes a line of the settings, once', () => {
  const s = snap(), c = { id: 'HUB-3', projectName: 'Hub' };
  assert.deepEqual(newProject('D:\\Demo\\Hub Two', c, s.config), { label: 'Hub', path: 'D:\\Demo\\Hub Two', prefixes: ['HUB'], private: false });
  assert.equal(newProject('d:/projet été/', c, s.config), null);
  assert.deepEqual(newProject('D:\\Other', { id: 'AB-9', projectName: null }, s.config), { label: 'Other', path: 'D:\\Other', prefixes: [], private: false });
});

test('every state, filter and level has its words in both languages', () => {
  const keys = [...STATES.map((s) => `st.${s}`), ...FILTERS.map((f) => `flt.${f}`), ...LEVELS.map((l) => `lv.${l}`), ...['here', 'elsewhere', 'none', 'unknown'].map((p) => `pr.${p}`), ...['too_big', 'unreadable', 'invalid', 'waiting'].map((f) => `file.${f}`),
    ...['mission', 'done', 'progress', 'blocked', 'decision', 'review', 'changes', 'validated', 'resume', 'takeover'].map((m) => `msg.${m}`), ...['toGive', 'theLead', 'prompt', 'copyPrompt', 'promptHint', 'promptHintOff', 'edit', 'drop', 'dropAsk', 'dropYes', 'dropNo', 'dropped', 'prepared', 'notYet', 'noLotsOwn', 'ownFiles', 'ownKept', 'h.made'], ...['gone', 'too_big', 'busy', 'refused', 'failed'].map((e) => `err.${e}`), ...['secret', 'private', 'email', 'path'].map((f) => `found.${f}`)];
  for (const k of keys) for (const l of ['en', 'fr']) assert.ok(STRINGS[l][`coord.b.${k}`], `${l} ${k}`);
});

const made = (id, over = {}) => ({ key: `m-${id}`, id, project: 'p1', folder: 'D:\\Projet été', title: 'Redo the page', level: 'simple', members: [{ name: 'Claude', role: '', lead: true }, { name: 'Codex 2', role: 'Engine', lead: false }], files: [], draft: {}, createdMs: 500, found: false, ...over });

test('a coordination created here has its tile at once, ready to be given to the lead', () => {
  const [a, b] = cardsOf(snap({ folders: [folder('AB-1')], made: [made('projet-ete-001')] }));
  assert.deepEqual([a.id, a.state, a.projectName, a.project, a.title, a.level, isDue(a), a.closed], ['projet-ete-001', 'ready', 'Projet été', 'p1', 'Redo the page', 'simple', true, false]);
  assert.deepEqual(a.members.map((m) => [m.key, m.name, m.role, m.lead]), [['CLAUDE', 'Claude', null, true], ['CODEX-2', 'Codex 2', 'Engine', false]]);
  assert.deepEqual([messagesOf(a), outsideFor(a), a.progress], [[], [], null], 'nothing is said that no document says');
  assert.deepEqual(historyOf(a, 1000).map((e) => e.kind), ['made']);
  assert.equal(b.id, 'AB-1');
  assert.equal(pick([a, b], { project: 'p1' }).length, 2);
});

test('once its documents are there it is one tile, and it is not ready again when they are deleted', () => {
  const m = made('projet-ete-001'), f = folder('PROJET-ETE-001', { title: null, level: null, updatedMs: 900 });
  const cards = cardsOf(snap({ folders: [f], made: [m] }));
  assert.deepEqual(cards.map((c) => [c.state, c.title, c.level, c.made?.key, isDue(c)]), [['doing', 'Redo the page', 'simple', m.key, false]]);
  assert.equal(cardsOf(snap({ folders: [folder('projet-ete-001', { project: 'p2' })], made: [m] })).length, 2, 'the same identifier in another project is another mission');
  assert.equal(cardsOf(snap({ missions: [mission('projet-ete-001', 'in_progress')], made: [m] })).length, 1);
  assert.equal(cardsOf(snap({ made: [{ ...m, found: true }] })).length, 0);
  // Taken up again after its documents were written: the new message is still to be given.
  assert.ok(isDue(cardsOf(snap({ folders: [f], made: [{ ...m, createdMs: 5000 }] }))[0]));
});

test('one file of the owner for two AIs: the tile, its progress and its messages come from it', () => {
  const at = 'D:\\Projet été\\notes\\Notre suivi.md', m = made('projet-ete-002', { files: [at] });
  const f = folder('projet-ete-002', { key: m.key, base: 'files', sub: '', updatedMs: 900, progress: { done: 1, total: 2, percent: 50, weighted: false }, members: [mate('Claude', 'doing', { lead: true, mission: null }), mate('Codex', 'assigned', { mission: null })], files: files('notes\\Notre suivi.md') });
  const c = cardsOf(snap({ folders: [f], made: [m] }))[0];
  assert.deepEqual([c.own, c.folder, c.progress.percent, c.made.key, pathIn(c, 'notes\\Notre suivi.md')], [true, 'D:\\Projet été', 50, m.key, at]);
  const say = (state) => messagesOf({ ...c, members: [c.members[0], { ...c.members[1], state }] }).filter((x) => x.now);
  assert.deepEqual(say('assigned').map((x) => [x.kind, x.to, x.doc]), [['mission', 'Codex', 'notes\\Notre suivi.md']]);
  assert.match(say('assigned')[0].text, /projet-ete-002[\s\S]*\nD:\\Projet été\\notes\\Notre suivi\.md$/);
  assert.deepEqual(say('delivered').map((x) => [x.kind, x.to]), [['done', 'Claude']]);
  assert.deepEqual(say('blocked').map((x) => [x.kind, x.to]), [['blocked', 'Claude']]);
  assert.deepEqual([commonDocs(c), outsideDocs(c, c.members[1]), partOf(c, c.members[1]), outsideFor(c).map((x) => x.name)], [['notes\\Notre suivi.md'], ['notes\\Notre suivi.md'], 'notes\\Notre suivi.md', ['Codex']]);
});

test('a whole folder of the owner: the messages name the files that speak of the mission, or the folder until one does', () => {
  const dir = 'E:\\Mes agents', m = made('projet-ete-002', { dirs: [dir] });
  const list = (...about) => ['claude.md', 'codex.md', 'README.md'].map((n, i) => ({ name: `Mes agents\\${n}`, state: 'ok', size: 1, ms: 5, path: `${dir}\\${n}`, about: about.includes(i) }));
  const at = (fs) => cardsOf(snap({ folders: [folder('projet-ete-002', { key: m.key, base: 'files', sub: '', members: [mate('Claude', 'doing', { lead: true, mission: null }), mate('Codex', 'assigned', { mission: null })], files: fs })], made: [m] }))[0];
  const paths = (c) => messagesOf(c)[0].text.split('\n').slice(1);
  const before = at(list()), then = at(list(1));
  assert.deepEqual([commonDocs(before).length, paths(before)], [3, [dir]]);
  assert.deepEqual([commonDocs(then), paths(then), pathIn(then, 'Mes agents\\README.md')], [['Mes agents\\codex.md'], [`${dir}\\codex.md`], `${dir}\\README.md`]);
  // Emptied, or gone: nothing to read, no message.
  assert.deepEqual(messagesOf(at([{ name: 'Mes agents', state: 'missing', size: 0, ms: 0, path: dir }])), []);
  const secret = { ...then, private: true };
  assert.equal(shielded(secret, `see ${dir}\\codex.md`), 'see […]\\codex.md');
});

test('a private project: its name and its folders are hidden however they are typed, even once it left the settings', () => {
  assert.equal(hide('see d:/work/Secret Place/a and D:\\Work\\secret place', ['D:\\Work\\Secret Place\\', null, 'x']), 'see […]/a and […]');
  const gone = cardsOf(snap({ made: [made('secret-004', { project: null, private: true, folder: 'D:\\Work\\Secret', draft: { path: 'd:/work/secret', name: 'My secret' } })] })).find((c) => c.id === 'secret-004');
  assert.deepEqual([gone.private, idOf(gone)], [true, '[…]-004']);
  assert.equal(shielded(gone, 'PROJECT\nMy Secret\nd:/work/secret\nD:\\Work\\Secret\\AI-Coordination\\secret-004'), 'PROJECT\n[…]\n[…]\n[…]\\AI-Coordination\\[…]-004');
  assert.deepEqual([idOf({ id: 'private-001', private: true, made: {} }), idOf({ id: 'HUB-10', private: true, made: {} }), idOf({ id: 'atlas-004', private: false, made: {} })], ['private-001', 'HUB-10', 'atlas-004']);
  const own = cardsOf(snap({ folders: [folder('secret-004', { key: 'k9', project: null, base: 'files', sub: '' })], made: [made('secret-004', { key: 'k9', project: null, private: true, files: ['D:\\x.md'] })] })).find((c) => c.id === 'secret-004');
  assert.ok(own.private);
});

test('a small mission in one MISSION.md: each message says whose part it is', () => {
  const c = card(folder('AB-1', { level: 'simple', members: [mate('Claude', 'doing', { lead: true, mission: null }), mate('Codex', 'assigned', { mission: null })], files: files('MISSION.md') }));
  const [m] = messagesOf(c);
  assert.deepEqual([m.kind, m.to, m.doc, m.now, partOf(c, c.members[1])], ['mission', 'Codex', 'MISSION.md', true, 'MISSION.md']);
  assert.match(m.text, /Codex[\s\S]*AB-1\\MISSION\.md$/);
});

test('English: the short messages and the text for an AI without access to the disk', () => {
  const c = card(folder('AB-1', { members: [mate('Gemini', 'assigned')], files: files('MISSION-GEMINI.md') }));
  assert.match(messagesIn(c, 'en')[0].text, /^Mission assigned\. Read and follow the instructions in:\n/);
  const text = outsideIn(c.members[0], [{ name: 'MISSION-GEMINI.md', text: 'Do this' }], 'en');
  assert.match(text, /^You are Gemini\./); assert.match(text, /===== DOCUMENT: MISSION-GEMINI\.md =====\nDo this\n===== END OF THE DOCUMENT: MISSION-GEMINI\.md =====/);
  assert.doesNotMatch(text, /[àâçèéêëîïôùûœ«»]| : /);
});

test('a path is joined the way its system writes it', async () => {
  const { join } = await import('../../ui/coordination/board-model.js');
  assert.equal(join('/srv/docs/', 'HUB-1', '/TASKS.md'), '/srv/docs/HUB-1/TASKS.md');
  assert.equal(join('C:\\docs\\', 'HUB-1', 'TASKS.md'), 'C:\\docs\\HUB-1\\TASKS.md');
  assert.equal(join('', '/srv/docs', 'a'), '/srv/docs/a');
});

test('the agents of an AI are on its tile, and a task says which one does it', () => {
  const agents = [{ name: 'dev', about: 'Writes the code' }, { name: 'tester', about: '' }];
  const [a] = cardsOf(snap({ made: [made('projet-ete-001', { members: [{ name: 'Claude', role: '', lead: true, agents }] })] }));
  assert.deepEqual(a.members[0].agents, agents.map((x) => ({ ...x, state: 'none', done: 0, total: 0 })));
  assert.deepEqual(cardsOf(snap({ made: [made('projet-ete-001')] }))[0].members.map((m) => m.agents), [[], []], 'a coordination of an earlier version');
  const c = cardsOf(snap({ folders: [folder('AB-1', { members: [mate('Claude', 'doing', { lead: true }), mate('Codex', 'doing')] })] }))[0], does = (owners, by) => doersOf(c, { owners, agents: by });
  assert.equal(does(['CLAUDE', 'CODEX'], [{ ai: 'CLAUDE', name: 'dev' }, { ai: 'CLAUDE', name: 'tester' }]), 'Claude (dev, tester), Codex');
  assert.deepEqual([does(['CODEX']), does([]), does(['ZED'])], ['Codex', '', 'ZED']);
});

test('a private project: the folders of its agents are hidden too', () => {
  const draft = { path: 'D:\\Projet été', agentDirs: ['E:\\Mes agents'], agents: [{ name: 'x', from: 'C:\\Users\\sam\\.claude\\agents\\x.md' }, { name: 'y', from: '.claude\\agents\\y.md' }, null] };
  const [c] = cardsOf({ ...snap({ made: [made('projet-ete-001', { draft })] }), config: { ...snap().config, projects: [{ id: 'p1', label: 'Projet été', path: 'D:\\Projet été', prefixes: [], private: true }] } });
  assert.equal(shielded(c, 'E:\\Mes agents\\a.md, C:\\Users\\sam\\.claude\\agents\\x.md, .claude\\agents\\y.md', 'Projet été'), '[…]\\a.md, […]\\x.md, .claude\\agents\\y.md');
});
