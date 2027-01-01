// A name imported from a file that does not export it stops the whole page from loading, and the tests of the pure modules do not see it:
// those that need a page are never run here. The files are only read.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const UI = new URL('../../ui/', import.meta.url);
const read = (url) => readFileSync(url, 'utf8').replace(/^[ \t]*\/\/.*$/gm, '').replace(/^[ \t]*\/\*[\s\S]*?\*\//gm, '');
const listed = (names) => names.replace(/\/\/.*$/gm, '').split(',').map((n) => n.trim()).filter(Boolean).map((n) => n.split(/\s+as\s+/));

/** The other names of `export const A = 1, B = 2;`: those after a comma that is inside no bracket and no text, on the first line. */
function others(line) {
  const out = [];
  for (let i = 0, depth = 0, quote = ''; i < line.length; i++) {
    const c = line[i];
    if (quote) { if (c === '\\') i++; else if (c === quote) quote = ''; continue; }
    if ('\'"`'.includes(c)) quote = c;
    else if ('([{'.includes(c)) depth++;
    else if (')]}'.includes(c)) depth--;
    else if (c === ',' && !depth) { const m = /^\s*([\w$]+)\s*=/.exec(line.slice(i + 1)); if (m) out.push(m[1]); }
  }
  return out;
}

function exportsOf(source) {
  const names = new Set();
  for (const [, name] of source.matchAll(/^\s*export\s+(?:async\s+)?(?:function\b\s*\*?|class\b)\s*([\w$]+)/gm)) names.add(name);
  for (const [, name, rest] of source.matchAll(/^\s*export\s+(?:const|let|var)\s+([\w$]+)(.*)$/gm)) for (const n of [name, ...others(rest)]) names.add(n);
  for (const [, list] of source.matchAll(/(?:^|[;}])\s*export\s*\{([^}]*)\}/gm)) for (const [name, as] of listed(list)) names.add(as ?? name);
  if (/^\s*export\s+default\b/m.test(source)) names.add('default');
  return names;
}
/** `[name, path]` of each name taken from another file of ours. */
const importsOf = (source) => [...source.matchAll(/^\s*(?:import|export)\s+(?:[\w$]+\s*,\s*)?\{([^}]*)\}\s*from\s*['"](\.{1,2}\/[^'"]+)['"]/gm)]
  .flatMap(([, list, path]) => listed(list).map(([name]) => [name, path]));

test('the ways of writing an import or an export are all read', () => {
  assert.deepEqual([...exportsOf("export function a() {}\nexport async function b() {}\nexport class C {}\nexport const d = (x, y = 1) => [x, 'z, no = 1'], e = 2;\nconst f = 1;\nexport { f, f as g };\n")].sort(), ['C', 'a', 'b', 'd', 'e', 'f', 'g']);
  assert.deepEqual(importsOf("import { a, b as c } from './x.js';\nimport {\n  d, // one\n} from '../y.js';\nexport { e } from './z.js';\nimport * as T from './t.js';\n"), [['a', './x.js'], ['b', './x.js'], ['d', '../y.js'], ['e', './z.js']]);
});

test('every name a module of ui/ imports is exported by the file it names', () => {
  const files = readdirSync(UI, { recursive: true }).map((f) => f.replaceAll('\\', '/')).filter((f) => /\.m?js$/.test(f) && !f.startsWith('vendor/'));
  const known = new Map(), wrong = [];
  let seen = 0;
  for (const file of files) {
    const url = new URL(file, UI);
    for (const [name, path] of importsOf(read(url))) {
      const target = new URL(path, url);
      if (!known.has(target.href)) known.set(target.href, exportsOf(read(target)));
      seen++;
      if (!known.get(target.href).has(name)) wrong.push(`${file}: ${name} is not exported by ${path}`);
    }
  }
  assert.ok(seen > 100, `only ${seen} imported names were read`);
  assert.deepEqual(wrong, []);
});
