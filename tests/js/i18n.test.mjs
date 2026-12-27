import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { WORDS } from '../../ui/engine/label-words.js';
import { contextText } from '../../ui/engine/context-meter.js';
import { FACES } from '../../ui/faces/catalog.js';
import { STRINGS, LANGS, createT, errorText, labelWords, localGraph, normLang, normTheme, THEMES } from '../../ui/i18n.js';

test('English is the default and the fallback', () => {
  assert.equal(normLang(undefined), 'en');
  assert.equal(normLang('de'), 'en');
  assert.equal(normLang('fr'), 'fr');
  assert.deepEqual(LANGS, ['en', 'fr']);
  const t = createT('xx');
  assert.equal(t('mood.rest'), 'Resting');
});

test('every English key has a French translation and the other way round', () => {
  const en = Object.keys(STRINGS.en).sort();
  const fr = Object.keys(STRINGS.fr).sort();
  assert.deepEqual(fr, en);
  for (const k of en) {
    const vars = (s) => [...String(s).matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    assert.deepEqual(vars(STRINGS.fr[k]), vars(STRINGS.en[k]), `placeholders of ${k}`);
  }
});

test('placeholders are filled, unknown keys come back as the key', () => {
  const t = createT('en');
  assert.equal(t('act.read', { x: 'body.js' }), 'Reads body.js');
  assert.equal(t('no.such.key'), 'no.such.key');
  assert.equal(t('act.read', {}), 'Reads {x}');
});

test('plural forms: English singular only for 1, French for 0 and 1', () => {
  const en = createT('en');
  assert.equal(en('recap.read', { n: 1 }), '1 file read');
  assert.equal(en('recap.read', { n: 0 }), '0 files read');
  assert.equal(en('recap.read', { n: 12 }), '12 files read');
  const fr = createT('fr');
  assert.equal(fr('recap.read', { n: 0 }), '0 fichier lu');
  assert.equal(fr('recap.read', { n: 1 }), '1 fichier lu');
  assert.equal(fr('recap.read', { n: 3 }), '3 fichiers lus');
});

test('theme names are checked', () => {
  assert.deepEqual(THEMES, ['neon', 'soft']);
  assert.equal(normTheme('soft'), 'soft');
  assert.equal(normTheme('pink'), 'neon');
  assert.equal(normTheme(null), 'neon');
});

test('refusals of the program are shown in the chosen language, other errors as they came', () => {
  const fr = createT('fr'), en = createT('en');
  assert.equal(errorText(fr, 'memory not found'), 'souvenir introuvable');
  assert.equal(errorText(fr, 'code folder refused (drive root, too large): D:\\. Pick a subfolder.'),
    "dossier de code refusé (un disque entier, c'est trop grand) : D:\\. Choisis un sous-dossier.");
  assert.equal(errorText(fr, new Error('settings not saved: Access denied')), 'réglages non enregistrés : Access denied');
  assert.equal(errorText(fr, 'something new'), 'something new');
  assert.equal(errorText(fr, 'code folder ignored (inside C:\\a): C:\\a\\b'), 'dossier de code ignoré (déjà compris dans C:\\a) : C:\\a\\b'.replace(' : ', ': '));
  for (const k of Object.keys(STRINGS.en).filter((x) => x.startsWith('no.'))) {
    const raw = STRINGS.en[k].replace('{x}', 'C:\\a');
    assert.equal(errorText(en, raw), raw, k);
    assert.equal(errorText(fr, raw), fr(k, { x: 'C:\\a' }), k);
  }
});

test('the refusals looked for are the ones the program really sends', () => {
  const dir = new URL('../../src-tauri/src/', import.meta.url);
  const rust = readdirSync(dir).filter((f) => f.endsWith('.rs')).map((f) => readFileSync(new URL(f, dir), 'utf8')).join('\n');
  for (const [k, text] of Object.entries(STRINGS.en)) {
    if (k.startsWith('no.')) for (const part of text.split('{x}')) assert.ok(rust.includes(part), `${k}: ${part}`);
  }
});

test('no message of the full window is written outside the string table', () => {
  const src = readFileSync(new URL('../../ui/full.js', import.meta.url), 'utf8');
  assert.deepEqual(src.match(/toast\((?:`|'|"|String)[^\n]*/g) ?? [], []);
  for (const [, key] of src.matchAll(/\bt\('((?:msg|ask)\.\w+)'/g)) assert.ok(STRINGS.en[key], key);
});

const read = (p) => readFileSync(new URL('../../' + p, import.meta.url), 'utf8');

test('compact window: every button takes its words from the string table', () => {
  const html = read('ui/compact.html');
  for (const [tag] of html.matchAll(/<button[^>]*>/g)) assert.match(tag, /data-i18n(-title)?="/, tag);
  for (const [, key] of html.matchAll(/data-i18n(?:-\w+)?="([^"]+)"/g)) assert.ok(STRINGS.en[key] && STRINGS.fr[key], key);
});

test('compact window and face styles: no text written outside the string table', () => {
  for (const p of ['ui/compact.js', 'ui/faces-view.js']) {
    const src = read(p);
    assert.deepEqual(src.match(/(?:textContent|title) = ['`][^'`]*[A-Za-z][^\n]*/g) ?? [], [], p);
    for (const [, key] of src.matchAll(/'((?:compact|fstyle)\.\w+)'/g)) assert.ok(STRINGS.en[key] && STRINGS.fr[key], key);
  }
  assert.doesNotMatch(read('ui/faces-view.js'), /node\('[a-z0-9]+', (?:null|'[^']*'), '/);
});

test('main window: every name and tooltip written in the page has its key', () => {
  const html = read('ui/index.html');
  for (const [tag] of html.matchAll(/<[a-z][^>]*>/g)) {
    if (/\saria-label="/.test(tag)) assert.match(tag, /data-i18n-aria="/, tag);
    if (/\stitle="/.test(tag)) assert.match(tag, /data-i18n-title="/, tag);
  }
  for (const [, key] of html.matchAll(/data-i18n(?:-\w+)?="([^"]+)"/g)) assert.ok(STRINGS.en[key] && STRINGS.fr[key], key);
  for (const f of Object.keys(FACES)) assert.ok(STRINGS.en[`fstyle.name.${f}`] && STRINGS.fr[`fstyle.name.${f}`], f);
});

test('words of the map: the English ones are the default of the engine, the French ones have the same shape', () => {
  const en = labelWords(createT('en')), fr = labelWords(createT('fr'));
  for (const w of [en, fr]) { assert.deepEqual(Object.keys(w).sort(), Object.keys(WORDS).sort()); assert.deepEqual(Object.keys(w.scan), Object.keys(WORDS.scan)); }
  const say = (w) => [w.mems(1), w.mems(3), w.none, w.gone, w.scratch, w.context(), w.context('CLAUDE'), w.noSession, w.compacted, w.scan.findings(['ruff'], 2), w.scan.clean(['ruff'])];
  assert.deepEqual(say(en), say(WORDS));
  assert.equal(contextText(null, undefined, fr), 'CONTEXTE · aucune session');
  assert.equal(contextText({ fill: 0.43, exact: false, agent: 'Claude' }, undefined, fr), 'CONTEXTE CLAUDE · ~43 %');
});

test('names given by the app to groups of projects follow the language, back and forth; a real folder keeps its name', () => {
  const graph = { folders: [{ label: 'Dev', path: 'D:\\Work' }, { label: 'Outside Dev', path: '' }, { label: 'Outside', path: '' }, { label: 'Outside Dev', path: 'D:\\Outside Dev' }, { label: 'Sessions without folder', path: 'C:\\t' }], projects: [{ slug: 'a', label: 'Outside Dev' }, { slug: 's', label: 'Sessions without folder' }] };
  const names = (lang) => { const g = localGraph(graph, createT(lang)); return [...g.folders, ...g.projects].map((x) => x.label); };
  const en = ['Dev', 'Outside Dev', 'Outside', 'Outside Dev', 'Sessions without folder', 'Outside Dev', 'Sessions without folder'];
  assert.deepEqual(names('fr'), ['Dev', 'Hors de Dev', 'Ailleurs', 'Outside Dev', 'Sessions sans dossier', 'Outside Dev', 'Sessions sans dossier']);
  assert.deepEqual(names('en'), en);
  assert.equal(localGraph(null, createT('fr')), null);
});
