// What the window "Start a coordination" (start-dialog.js) shows before and around its form: the first screen, with its two choices, and, for
// a project that goes on, the projects that already have conversations and the conversations of the one picked. Titles and dates only: what
// was said in them is never asked for. Nothing here stops the owner from creating: an empty list, a slow one or an error leaves the folder
// to type and the new conversation to choose.
import { h, icon, onPick, setText } from './dom.js';
import { samePath } from './existing.js';
import { baseName, bestTalk, cleanPath, forgetTalks, isFullPath, leadAi, pickTalk, talkOf } from './start.js';

const SHORT = 5;   // rows shown before "See all"
const same = (a, b) => !!a && !!b && a.ai === b.ai && a.id === b.id;
const flat = (p) => cleanPath(p).replaceAll('/', '\\').toLowerCase();
/** In one of these folders, or one of them. */
const isUnder = (path, folders) => folders.some((f) => flat(f) && `${flat(path)}\\`.startsWith(`${flat(f)}\\`));

/** Puts new rows in `box`. The focus stays on the same control, or goes to the one named. */
function refill(box, kids, focus = null) {
  const key = focus ?? (box.contains(document.activeElement) ? document.activeElement.dataset.fk : null);
  box.replaceChildren(...kids.filter(Boolean));
  if (key) [...box.querySelectorAll('[data-fk]')].find((e) => e.dataset.fk === key)?.focus({ preventScroll: !focus });
}

/** The first screen: two large choices. `onPick('new' | 'go')`. */
export function firstScreen({ t, id, onPick }) {
  const card = (start, ic) => h('button', { cls: 'cb-new-lv cb-go-card', attrs: { type: 'button' }, dataset: { fk: `start-${start}` }, on: { click: () => onPick(start) } },
    icon(ic), h('b', { text: t(`coord.go.${start}T`) }), h('span', { text: t(`coord.go.${start}D`) }));
  return h('div', { cls: 'cb-go-first', attrs: { role: 'group', 'aria-labelledby': id } }, h('p', { text: t('coord.go.first'), attrs: { id } }), h('div', { cls: 'cb-go-cards' }, card('new', 'plus'), card('go', 'play')));
}

/** The projects and the conversations. `v`: what the window lends: `{ t, api, draft, ids, button, when, denied, isOpen, pathRow, path }`, and
 *  what it does then: `onFolder(project)` once one is picked, `onTalk()` once the owner chose, `onList()` once the list is known. */
export function createGo(v) {
  const { t, api, draft, ids, button } = v, g = (k, x) => t(`coord.go.${k}`, x);

  // ---- projects
  let found = null, state = 'idle', folded = !!cleanPath(draft.path), every = false, byHand = false;
  const list = h('div', { cls: 'cb-go-list' }), said = h('p', { cls: 'cb-hint', attrs: { role: 'status', hidden: true } });
  const say = (e, text) => { e.hidden = !text; setText(e, text); };
  const projectsOf = () => (found?.projects ?? []).filter((p) => !isUnder(p.path, v.denied()));
  /** The folder given holds a forbidden one, in the settings or typed there and not saved yet. */
  const around = () => { const at = cleanPath(draft.path); return !!at && ((found?.projects ?? []).some((p) => p.around && samePath(p.path, at)) || v.denied().some((f) => isUnder(f, [at]))); };
  const isListed = () => projectsOf().some((p) => samePath(p.path, draft.path));
  const other = button(g('other'), () => { byHand = true; drawProjects(); v.path.focus(); }, { ic: 'file', key: 'go-other' });
  const where = h('div', { cls: 'cb-go-where' });
  const projects = h('fieldset', { cls: 'cb-new-set' }, h('legend', { text: g('projects') }), said, list, h('div', { cls: 'cb-btnrow' }, other), where);

  function drawProjects(focus = null) {
    const all = projectsOf(), at = cleanPath(draft.path);
    if (folded && !at) folded = false;
    // Without a list to pick from, the field of the folder is there at once.
    v.pathRow.hidden = folded || !(byHand || state === 'failed' || (state === 'done' && !all.length) || (state === 'done' && at && !isListed()));
    other.parentElement.hidden = folded || !v.pathRow.hidden;
    say(said, folded ? '' : state === 'looking' ? g('looking') : state === 'failed' ? g('failed') : state === 'done' && !all.length ? g('none') : '');
    if (folded) {
      refill(list, [h('div', { cls: 'cb-go-picked' }, h('span', {}, h('b', { text: draft.name.trim() || baseName(at), attrs: { id: ids('picked') } }), h('small', { text: at })),
        button(g('change'), () => unfold(), { key: 'go-project', attrs: { 'aria-describedby': ids('picked') } }))], focus);
      return;
    }
    const shown = every ? all : all.slice(0, SHORT);
    refill(list, [...shown.map((p, i) => h('button', { cls: 'cb-go-row', attrs: { type: 'button' }, dataset: { fk: `go-p-${i}`, path: p.path }, on: { click: () => take(p) } },
      h('span', {}, h('b', { text: p.name }), h('small', { text: p.path })), h('small', { cls: 'cb-go-when', text: p.lastMs ? v.when(p.lastMs) : g('never') }))),
    all.length > shown.length ? button(g('all', { n: all.length }), () => { every = true; drawProjects(`go-p-${SHORT}`); }, { key: 'go-all' }) : null,
    found?.more && all.length === shown.length && all.length ? h('p', { cls: 'cb-hint', text: g('more') }) : null], focus);
    mark();
  }
  /** Which one is the folder typed. The rows stay as they are: the click that leaves the field may be on one of them. */
  function mark() {
    const at = cleanPath(draft.path);
    for (const e of list.querySelectorAll('.cb-go-row')) {
      const on = !!at && samePath(e.dataset.path, at);
      e.classList.toggle('is-on', on);
      if (on) e.setAttribute('aria-current', 'true'); else e.removeAttribute('aria-current');
    }
  }
  function take(p) { byHand = false; v.onFolder(p); fold(); }
  /** The list makes room for what comes next, and the focus stays where it was. */
  function fold() { folded = true; byHand = false; drawProjects('go-project'); }
  function unfold() {
    folded = false;
    const at = projectsOf().findIndex((p) => samePath(p.path, draft.path));
    if (at >= SHORT) every = true;
    drawProjects(`go-p-${Math.max(0, at)}`);
    if (!list.contains(document.activeElement)) (v.pathRow.hidden ? other : v.path).focus();
  }
  async function loadProjects() {
    if (state === 'looking' || state === 'done') return;
    state = 'looking'; drawProjects();
    try { found = await api.projects(); state = 'done'; } catch (_) { state = 'failed'; }
    if (v.isOpen()) drawProjects();
  }

  // ---- conversations
  // `owner`: the folder the choice was made for, `asked`: the one the list was asked for since the window is open.
  let owner = cleanPath(draft.path), asked = null, turn = 0, loading = false, code = null, whole = false, shut = !!draft.private, pending = Promise.resolve(), drawn = '';
  const talksSaid = h('p', { cls: 'cb-hint', attrs: { role: 'status', hidden: true } }), rows = h('div', { cls: 'cb-go-list' });
  const talks = h('fieldset', { cls: 'cb-new-set', attrs: { hidden: true } }, h('legend', { text: g('talks') }), h('p', { cls: 'cb-hint', text: g('talksHint') }), talksSaid, rows);
  const waiting = () => loading && !draft.talks && draft.talk === null;

  /** The conversations of the folder given. Another folder forgets the ones before, and an answer that comes too late is left out. Those
   *  of a private project are not even asked for. */
  function lookTalks() {
    const at = cleanPath(draft.path);
    if (at !== owner) { owner = at; forgetTalks(draft); whole = false; }
    if (at === asked) return pending;
    asked = at; code = null; loading = isFullPath(at) && !shut;
    const mine = ++turn;
    drawTalks();
    if (!loading) return pending;
    pending = (async () => {
      let got = null, bad = null;
      try { got = await api.talks(at, v.denied()); } catch (e) { bad = ['missing', 'refused'].includes(String(e)) ? String(e) : 'failed'; }
      if (mine !== turn || !v.isOpen()) return;
      loading = false; code = bad;
      if (got) draft.talks = got;
      drawTalks(); v.onList();
    })();
    return pending;
  }
  /** Private from now on, or not any more: what was listed is forgotten, and asked for again in the second case. */
  function hushed() {
    if (shut === !!draft.private) return;
    shut = !shut; turn++; asked = null; loading = false; code = null;
    if (shut) forgetTalks(draft);
  }
  const signature = () => JSON.stringify([asked, loading, code, whole, shut, leadAi(draft), draft.talk?.id ?? draft.talk, draft.talks?.talks?.length ?? null]);
  function drawTalks(focus = null) {
    drawn = signature();
    // A folder that is not there, or not allowed, is already told above.
    talks.hidden = !isFullPath(cleanPath(draft.path)) || ['missing', 'refused'].includes(code);
    const all = shut ? [] : draft.talks?.talks ?? [], best = bestTalk(draft), kept = talkOf(draft), lead = leadAi(draft);
    const on = waiting() ? null : kept?.id ? kept : 'new', ordered = best ? [best, ...all.filter((x) => !same(x, best))] : all;
    const shown = whole ? [...ordered] : ordered.slice(0, SHORT), hiddenOnes = ordered.length - shown.length;
    // The one chosen always shows, even when it is not in the list any more.
    if (on?.id && !shown.some((x) => same(x, on))) shown.push(on);
    say(talksSaid, loading && !draft.talks ? g('talksLooking') : code ? g('talksFailed') : shut || draft.talks?.private ? g('talksPrivate') : draft.talks && !all.length ? g('talksNone') : '');
    // The one advised is ticked before the files are read: used by the owner, it is a choice, which they no longer change.
    const isOn = (x, y) => x === y || same(x, y), take = (x, key) => { pickTalk(draft, x); v.onTalk(); drawTalks(key); };
    const row = (x, key, title, lines, tags = []) => h('label', { cls: 'cb-new-oldrow cb-go-talk' },
      h('input', { attrs: { type: 'radio', name: ids('talk'), checked: isOn(x, on) }, dataset: { field: 'talk', fk: key }, on: onPick(isOn(x, on), () => isOn(x, draft.talk), () => take(x, key)) }),
      h('span', {}, h('span', { cls: 'cb-go-title' }, h('b', { text: title }), tags.map((k) => h('em', { cls: k === 'best' ? '' : `is-${k}`, text: g(k) }))), lines.filter(Boolean).map((text) => h('small', { text }))));
    refill(rows, [
      ...shown.map((x) => row(x, `talk-${x.ai}-${x.id}`, x.title || g('untitled'), [[x.ai, x.lastMs ? v.when(x.lastMs) : null, g(`from.${x.from}`), x.sub ? g('tree', { name: x.sub }) : null].filter(Boolean).join(' · '), x.ai !== lead ? g('leads', { name: x.ai }) : null], [same(x, best) ? 'best' : x.busy ? 'busy' : null, x.archived ? 'archived' : null].filter(Boolean))),
      hiddenOnes ? button(g('allTalks', { n: ordered.length }), () => { const next = ordered[SHORT]; whole = true; drawTalks(`talk-${next.ai}-${next.id}`); }, { key: 'go-all-talks' }) : null,
      draft.talks?.more && !hiddenOnes ? h('p', { cls: 'cb-hint', text: g('talksMore') }) : null,
      row('new', 'talk-new', g('newTalk'), [g('newTalkHint')]),
    ], focus);
  }

  return {
    projects, talks, where, around, lookTalks, fold, mark,
    /** The window shows this part: a folder already given is folded, and the projects are asked for, once. */
    start() { folded = isFullPath(cleanPath(draft.path)); drawProjects(); drawTalks(); loadProjects(); },
    /** The folder is asked for again: the list, or the field when there is none. */
    askFolder() { if (folded) unfold(); else if (!v.pathRow.hidden) v.path.focus(); else (list.querySelector('button') ?? other).focus(); },
    showPath() { folded = false; byHand = true; drawProjects(); },
    /** What another part of the form changed: the name of the project, the AI that leads, or whether the project is private. */
    refresh() { hushed(); const b = folded ? list.querySelector('b') : null; if (b) setText(b, draft.name.trim() || baseName(cleanPath(draft.path))); if (signature() !== drawn) drawTalks(); },
    /** Before "Create": a list on its way is waited for a little, as the conversation advised comes from it. */
    settled: (ms) => (waiting() ? Promise.race([pending, new Promise((ok) => { setTimeout(ok, ms); })]) : Promise.resolve()),
    reset() { shut = !!draft.private; turn++; asked = null; owner = ''; loading = false; code = null; whole = false; folded = false; every = false; byHand = false; drawProjects(); drawTalks(); },
  };
}
