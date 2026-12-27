// Pure layout of the name tags on screen (no three.js or DOM), tested by tests/js/label-layout.test.mjs.
/**
 * Screen-space label layout that never overlaps. items: [{ id, y (anchor, px), side: -1 | 1, priority }].
 * Each side is a column; it holds at most floor((bottom - top) / minGap) + 1 labels, picked by priority (ties: lower
 * index first), then spread so that neighbours are at least minGap apart, each as close to its anchor as possible.
 * Items whose anchor is outside [top - margin, bottom + margin] are dropped. Returns [{ id, y, side, anchor }].
 */
export function layoutLabels(items, { top = 0, bottom = 600, minGap = 18, margin = 40 } = {}) {
  const out = [];
  const cap = Math.max(0, Math.floor((bottom - top) / minGap) + 1);
  for (const side of [-1, 1]) {
    const col = items.map((it, i) => ({ ...it, i })).filter((it) => it.side === side && it.y >= top - margin && it.y <= bottom + margin);
    col.sort((a, b) => (b.priority - a.priority) || (a.i - b.i));
    const kept = col.slice(0, cap).sort((a, b) => (a.y - b.y) || (a.i - b.i));
    const y = kept.map((k) => Math.min(bottom, Math.max(top, k.y)));
    for (let i = 1; i < y.length; i++) y[i] = Math.max(y[i], y[i - 1] + minGap);
    if (y.length && y[y.length - 1] > bottom) {
      y[y.length - 1] = bottom;
      for (let i = y.length - 2; i >= 0; i--) y[i] = Math.min(y[i], y[i + 1] - minGap);
    }
    kept.forEach((k, i) => out.push({ id: k.id, y: y[i], side, anchor: k.y }));
  }
  return out;
}

/** Places tried around a label, nearest first: [columns (half a width each), rows]. */
const AROUND = [];
for (let r = -12; r <= 12; r++) for (let c = -4; c <= 4; c++) if (r || c) AROUND.push([c, r]);
const far = ([c, r]) => Math.hypot(c * 2.4, r);               // half a label's width is about two rows and a half
AROUND.sort((a, b) => far(a) - far(b));

/**
 * Labels that follow a point (a file being read, a memory being written): each keeps its own place when it is free,
 * else goes to the nearest free one around it. items, first served first: [{ id, x, y, w, h (box on screen, px),
 * prev ([dx, dy] given last time) }]. The last shift is kept while it is free and not much farther than the best one, so
 * that a label does not jump about while the camera turns. Returns Map id -> [dx, dy] in px, or null when no place is free.
 */
export function placeLabels(items, { gap = 3, left = 0, right = Infinity, top = 0, bottom = Infinity } = {}) {
  const taken = [], out = new Map();
  for (const it of items) {
    const free = ([dx, dy], g = gap) => taken.every((b) => it.x + dx >= b.x + b.w + g || b.x >= it.x + dx + it.w + g || it.y + dy >= b.y + b.h + g || b.y >= it.y + dy + it.h + g);
    const inside = ([dx, dy]) => it.x + dx >= left && it.x + dx + it.w <= right && it.y + dy >= top && it.y + dy + it.h <= bottom;
    const moved = !!it.prev && !!(it.prev[0] || it.prev[1]);
    let d = null;
    if (free([0, 0], moved ? gap * 2 : gap)) d = [0, 0];      // back home only once there is some room
    else {
      const sx = (it.w + gap) / 2, sy = it.h + gap;
      for (const [c, r] of AROUND) { const s = [c * sx, r * sy]; if (inside(s) && free(s)) { d = s; break; } }
      if (d && moved && inside(it.prev) && free(it.prev) && Math.hypot(...it.prev) <= Math.hypot(...d) + sy * 1.5) d = it.prev;
    }
    out.set(it.id, d);
    if (d) taken.push({ x: it.x + d[0], y: it.y + d[1], w: it.w, h: it.h });
  }
  return out;
}
