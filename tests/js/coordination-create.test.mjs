// The button "Create": what is sent, what is kept, and the message of the tile written again from it.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { askOf, draftOf, fromKept, kept, promptOf, titleOf, tooLong } from '../../ui/coordination/create.js';
import { standing } from '../../ui/coordination/crew.js';
import { addDir, choicesOf, choose, tick, tickDir } from '../../ui/coordination/existing.js';
import { addMember, composeStart, newDraft, problems } from '../../ui/coordination/start.js';
import { STRINGS } from '../../ui/i18n.js';

const filled = (over = {}) => Object.assign(newDraft(), { name: 'testproject', path: 'D:\\Demo\\testproject\\', what: 'Redo the settings page\nwith tabs' }, over);
const mission = (over = {}) => ({ sub: 'AI-Coordination', id: 'ATL-10', title: 'Rebuild', state: 'doing', level: 'advanced', members: [{ name: 'Codex', role: null, lead: true }, { name: 'Gemini', role: 'Interface', lead: false }], updatedMs: 1, ...over });
const seen = (over = {}) => ({ folder: 'D:\\Demo\\testproject', rules: [{ path: 'CLAUDE.md', ai: 'Claude' }], places: [{ sub: 'AI-Coordination', files: ['TASKS.md'] }, { sub: 'docs', files: ['HANDOFF.md'] }], texts: ['agent.md'], missions: [mission(), mission({ sub: 'docs', id: 'ATL-4' })], closed: 0, projects: [], more: false, ...over });
const pickOf = (d, test) => choose(d, choicesOf(d.seen).find(test));
/** As the app gives it back: kept as JSON, with what it adds. */
const madeOf = (d, over = {}) => { const a = JSON.parse(JSON.stringify(askOf(d))); return { key: 'k1', id: 'testproject-004', project: 'testproject', folder: a.path, title: a.title, level: a.level, members: a.members, files: a.files, dirs: a.dirs, draft: a.draft, createdMs: 1, found: false, ...over }; };

test('what is sent: the project, the team, and no identifier, which the app gives', () => {
  const d = filled(); addMember(d, 'Codex'); d.team[1].role = ' Engine ';
  const a = askOf(d);
  assert.deepEqual([a.path, a.name, a.private, a.title, a.level, a.files, a.again], ['D:\\Demo\\testproject', 'testproject', false, 'Redo the settings page', 'standard', [], '']);
  assert.deepEqual(a.members, [{ name: 'Claude', role: '', lead: true, agents: [] }, { name: 'Codex 1', role: 'Engine', lead: false, agents: [] }, { name: 'Codex 2', role: '', lead: false, agents: [] }]);
});

test('the message of the tile is the one of the form, with the identifier', () => {
  for (const lang of ['en', 'fr']) for (const set of [() => {}, (d) => { d.seen = seen(); pickOf(d, (c) => c.kind === 'files'); tick(d, 'D:\\Demo\\testproject\\agent.md', true); }, (d) => { d.seen = seen(); pickOf(d, (c) => c.kind === 'files'); addDir(d, { path: 'E:\\Mes agents', files: ['E:\\Mes agents\\a.md'] }); }, (d) => { d.seen = seen(); pickOf(d, (c) => c.kind === 'mission'); }, (d) => { d.seen = seen(); pickOf(d, (c) => c.kind === 'fresh'); d.notes = 'Read first'; d.level = 'advanced'; }]) {
    const d = filled(); set(d);
    const m = madeOf(d, d.reuse?.mission ? { id: 'ATL-10' } : {}), options = { ownerName: 'Sam', root: 'D:\\Demo\\Suivi', lang };
    assert.equal(promptOf(m, options), composeStart(d, { ...options, id: m.id, project: 'testproject' }));
    assert.ok(promptOf(m, options).includes(m.id));
  }
});

test('the folders followed whole are sent with the files, and the form keeps the ones that were taken off', () => {
  const d = filled({ seen: seen() }); pickOf(d, (c) => c.kind === 'files');
  addDir(d, { path: 'E:\\Mes agents', files: [] }); addDir(d, { path: 'E:\\Autre', files: [] }); tickDir(d, 'E:\\Autre', false);
  assert.deepEqual([askOf(d).dirs, askOf(d).files.length], [['E:\\Mes agents'], 2]);
  assert.deepEqual(draftOf(madeOf(d), null).dirs, d.dirs);
  assert.deepEqual(fromKept({ dirs: [null, 3, { path: 1 }, { path: 'E:\\x' }] }).dirs, [{ path: 'E:\\x', n: 0, on: true }]);
  pickOf(d, (c) => c.kind === 'fresh');
  assert.deepEqual([askOf(d).dirs, askOf(d).files], [[], []]);
});

test('the files of the owner are sent, or the ones of a mission that is where the app does not look', () => {
  const own = filled({ seen: seen() }); pickOf(own, (c) => c.kind === 'files');
  for (const f of [...own.files]) tick(own, f, false);
  tick(own, 'E:\\Ailleurs\\Notre suivi.txt', true);
  assert.deepEqual(problems(own), []);
  assert.deepEqual([askOf(own).files, askOf(own).again], [['E:\\Ailleurs\\Notre suivi.txt'], '']);
  const near = filled({ seen: seen() }); pickOf(near, (c) => c.mission?.id === 'ATL-10');
  assert.deepEqual([askOf(near).files, askOf(near).again], [[], 'ATL-10']);
  const away = filled({ seen: seen() }); pickOf(away, (c) => c.mission?.id === 'ATL-4');
  assert.deepEqual([askOf(away).files, askOf(away).again], [['D:\\Demo\\testproject\\docs\\HANDOFF.md'], 'ATL-4']);
  assert.deepEqual(askOf(away, { root: 'D:\\Demo\\testproject\\docs' }).files, [], 'the settings already look there');
});

test('the title: the first line of the request, cut at a word, or the mission that goes on', () => {
  assert.equal(titleOf(filled({ what: '\n  \nFix   the button\nand more' })), 'Fix the button');
  const long = titleOf(filled({ what: 'word '.repeat(60) }));
  assert.ok(long.length <= 90 && long.endsWith('word…'), long);
  const d = filled({ what: '', seen: seen() }); pickOf(d, (c) => c.mission?.id === 'ATL-10');
  assert.equal(titleOf(d), 'Rebuild');
  assert.equal(titleOf(filled({ what: '' })), 'testproject');
});

test('changing the message keeps the identifier, and another folder gives up on it', () => {
  const config = { projects: [{ id: 'testproject', path: 'D:\\Demo\\testproject', private: true }] }, d = draftOf(madeOf(filled()), config);
  assert.deepEqual([d.edit, d.private, d.what], [{ key: 'k1', id: 'testproject-004', folder: 'D:\\Demo\\testproject', taken: false }, true, 'Redo the settings page\nwith tabs']);
  d.path = 'd:\\demo\\TESTPROJECT\\';
  assert.equal(askOf(d).again, 'testproject-004');
  d.path = 'D:\\Demo\\other';
  assert.deepEqual([askOf(d).again, askOf(d).replaces], ['', 'k1'], 'the tile changes, there is no second one');
  assert.equal(askOf(filled()).replaces, '');
});

test('a tile that came from a mission gives up its identifier when it is no longer about it', () => {
  const d = filled({ seen: seen() }); pickOf(d, (c) => c.mission?.id === 'ATL-10');
  const e = draftOf(madeOf(d, { id: 'ATL-10' }), { projects: [] });
  assert.deepEqual([e.edit.taken, askOf(e).again], [true, 'ATL-10']);
  e.reuse = { key: 'fresh', kind: 'fresh' };
  assert.deepEqual([askOf(e).again, askOf(e).replaces], ['', 'k1']);
});

test('what the folder had when the tile was created stays in its message, and is worked out again when it is changed', () => {
  const d = filled({ seen: seen({ rules: [], places: [], missions: [], blank: true }) }), made = madeOf(d);
  assert.equal(promptOf(made, { lang: 'en' }), composeStart(d, { lang: 'en', id: made.id, project: 'testproject' }));
  assert.match(promptOf(made, { lang: 'en' }), /This folder is empty/);
  assert.equal(standing(draftOf(made, null)).blank, true);
  const e = draftOf(madeOf(filled({ seen: seen() })), null);
  assert.deepEqual([standing(e).kind, standing(e).follow], ['part', true]);
  // A tile made before this was kept says nothing of it, rather than something wrong.
  delete made.draft.seen.state;
  assert.doesNotMatch(promptOf(made, { lang: 'en' }), /AI-Interact found|is empty/);
});

test('what was kept is read with care: anything missing or odd takes its usual value', () => {
  for (const k of [null, 'x', {}, { team: 'x', files: [1, null], reuse: { kind: 'mission' }, seen: { places: [{}], rules: [null] }, level: 'huge', what: 3 }]) {
    const d = fromKept(k);
    assert.deepEqual([d.team.map((m) => m.name), d.files, d.reuse, d.level, d.what], [['Claude', 'Codex'], [], null, null, '']);
    assert.doesNotMatch(composeStart(d, { lang: 'en' }), /undefined|\[object/);
  }
  const d = filled(); addMember(d); d.team[2].name = 'Zed'; d.lead = d.team[2].id;
  const back = fromKept(JSON.parse(JSON.stringify(kept(d))));
  assert.deepEqual([back.team.map((m) => [m.name, m.custom]), back.team.find((m) => m.id === back.lead).name], [[['Claude', false], ['Codex', false], ['Zed', true]], 'Zed']);
});

test('a request too long to be kept is told before it is sent', () => {
  assert.ok(!tooLong(filled()));
  assert.ok(tooLong(filled({ what: 'é'.repeat(24000) })), 'counted in bytes');
});

test('every refusal of the app has its words in both languages, and a place in the form', () => {
  const rust = readFileSync(new URL('../../src-tauri/src/coord_made.rs', import.meta.url), 'utf8'), page = readFileSync(new URL('../../ui/coordination/start-dialog.js', import.meta.url), 'utf8');
  const from = rust.indexOf('pub fn create('), body = rust.slice(from, rust.indexOf('fn keep(', from));
  const codes = new Set([...body.matchAll(/(?:Err\(|return Err\(|\{ )"([a-z_]+)"/g)].map((m) => m[1]).filter((c) => c !== 'not_saved'));
  for (const c of ['gone', 'refused', 'too_big', 'not_text']) codes.add(`file_${c}`);
  for (const c of [...codes, 'not_saved', 'settings_invalid', 'busy']) {
    for (const l of ['en', 'fr']) assert.ok(STRINGS[l][`coord.new.err.${c}`], `${l} ${c}`);
    assert.match(page, new RegExp(`\\b${c}: `), c);
  }
  for (const c of ['gone', 'refused', 'too_big', 'not_text']) for (const l of ['en', 'fr']) assert.ok(STRINGS[l][`coord.ex.file.${c}`], `${l} ${c}`);
  assert.ok(codes.size >= 9, [...codes].join());
});
