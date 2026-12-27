import test from 'node:test';
import assert from 'node:assert/strict';
import { layoutLabels, placeLabels } from '../../ui/engine/label-layout.js';
const rng = (a) => () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

test('labels: never overlap, stay in the column, priority first, nearest to their anchors', () => {
  const R = rng(11), items = [];
  for (let i = 0; i < 30; i++) items.push({ id: 'g' + i, y: 100 + R() * 300, side: i % 2 ? -1 : 1, priority: i === 17 ? 1000 : 30 - i });
  const out = layoutLabels(items, { top: 80, bottom: 420, minGap: 22 });
  for (const side of [-1, 1]) {
    const col = out.filter((o) => o.side === side).sort((a, b) => a.y - b.y);
    assert.ok(col.length <= Math.floor((420 - 80) / 22) + 1);
    for (let i = 1; i < col.length; i++) assert.ok(col[i].y - col[i - 1].y >= 22 - 1e-9, 'no overlap');
    for (const o of col) assert.ok(o.y >= 80 - 1e-9 && o.y <= 420 + 1e-9);
  }
  assert.ok(out.some((o) => o.id === 'g17'), 'the hovered one is always shown');
  const few = layoutLabels([{ id: 'a', y: 100, side: 1, priority: 1 }, { id: 'b', y: 300, side: 1, priority: 1 }], { top: 0, bottom: 600, minGap: 20 });
  assert.deepEqual(few.map((o) => o.y), [100, 300]);
  const many = Array.from({ length: 40 }, (_, i) => ({ id: i, y: 200, side: 1, priority: i }));
  const kept = layoutLabels(many, { top: 100, bottom: 300, minGap: 20 });
  assert.equal(kept.length, 11);
  assert.ok(kept.every((o) => o.id >= 29));
  assert.equal(layoutLabels([{ id: 'x', y: -500, side: 1, priority: 9 }], { top: 0, bottom: 500 }).length, 0);
  assert.deepEqual(layoutLabels(items, { top: 80, bottom: 420, minGap: 22 }), out);
});

const overlaps = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const boxes = (items, out) => items.filter((i) => out.get(i.id)).map((i) => ({ ...i, x: i.x + out.get(i.id)[0], y: i.y + out.get(i.id)[1] }));

test('moving labels: many at the same time never cover each other and stay near their point', () => {
  const R = rng(5), items = Array.from({ length: 14 }, (_, i) => ({ id: i, x: 300 + R() * 20, y: 200 + R() * 10, w: 60 + R() * 30, h: 17 }));
  const out = placeLabels(items, { right: 900, bottom: 600 }), placed = boxes(items, out);
  assert.equal(placed.length, 14, 'all shown');
  placed.forEach((a, i) => placed.slice(i + 1).forEach((b) => assert.ok(!overlaps(a, b))));
  for (const [dx, dy] of out.values()) assert.ok(Math.abs(dy) <= 100 && Math.abs(dx) <= 200, `${dx} ${dy}`);
});

test('moving labels: a free one stays where it is, the first served keeps its place', () => {
  const out = placeLabels([{ id: 'a', x: 0, y: 100, w: 80, h: 17 }, { id: 'b', x: 10, y: 105, w: 80, h: 17 }, { id: 'c', x: 400, y: 100, w: 80, h: 17 }]);
  assert.deepEqual(out.get('a'), [0, 0]); assert.deepEqual(out.get('c'), [0, 0]); assert.notDeepEqual(out.get('b'), [0, 0]);
});

test('moving labels: the last shift is kept while needed and near, dropped once there is room', () => {
  const a = { id: 'a', x: 200, y: 100, w: 80, h: 17 }, b = { ...a, id: 'b', prev: [0, 25] };
  assert.deepEqual(placeLabels([a, b]).get('b'), [0, 25]);
  assert.notDeepEqual(placeLabels([a, { ...b, prev: [0, 200] }]).get('b'), [0, 200], 'too far: a nearer place is taken');
  assert.deepEqual(placeLabels([{ ...a, y: 300 }, b]).get('b'), [0, 0]);
});

test('moving labels: none leaves the screen to find room, one without room is hidden', () => {
  const same = Array.from({ length: 6 }, (_, i) => ({ id: i, x: 0, y: 2, w: 80, h: 17 }));
  const out = placeLabels(same, { right: 90, bottom: 65 });
  assert.deepEqual([...out.values()], [[0, 0], [0, 20], [0, 40], null, null, null]);
});
