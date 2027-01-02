// Hand-off text for the agent that takes a mission over. Built here from structured fields and a fixed frame in
// the language of the app (frame-en.js, frame-fr.js): first the warning about documents, then what the owner asks, then the data. Everything that comes from a
// document goes through `cite`: one line, 200 characters at most, its own quotes defused, with its source. This makes a
// citation recognisable, it does not make its content harmless. Nothing written in a document is quoted for a mission that is
// or may be about a private project: codes in our words, numbers, and where to read the rest. Pure (no DOM at load).
import { EN, frameOf } from './frame-en.js';
import { mayBePrivate, originOf, personOf, projectOf, reservationScope, srcOf as src, topicOf, val } from './model.js';

export const KINDS = Object.keys(EN.KIND);
const MAX = 200;
const MAX_FILES = 40;
// invisible and format characters out, then every kind of line break to a space, the quotes of the language and their look-alikes replaced
const INVISIBLE = /[\p{Cf}\p{Co}\p{Cs}\p{Variation_Selector}]/gu;
const BREAKS = /[\p{Cc}\p{Zl}\p{Zp}]/gu;
const GUILLEMETS = /[«»≪≫《》⟪⟫]/g;
// In English, straight double quotes too: they look like the curly ones that close a citation.
const DOUBLE = /["“”„‟〝〞〟＂«»≪≫《》⟪⟫❝❞]/g;

/** One line of at most 200 characters, safe to put between « and », or “ and ” in English. */
export function flat(s, lang = 'en') {
  const chars = [...String(s ?? '').replace(INVISIBLE, '').replace(BREAKS, ' ').replace(lang === 'fr' ? GUILLEMETS : DOUBLE, lang === 'fr' ? '"' : "'").replace(/\s+/g, ' ').trim()];
  return chars.length > MAX ? `${chars.slice(0, MAX - 1).join('')}…` : chars.join('');
}

/** `“text” (TASKS.md:12)`, or `« text »` in French: a passage of a document with where it comes from. */
export function cite(text, source, lang = 'en') {
  const { open, shut } = frameOf(lang).FRAME;
  const src = source ? ` (${flat(source, lang).replace(/[()]/g, '').trim()})` : '';
  return `${open}${flat(text, lang)}${shut}${src}`;
}

/** The owner's own words: not a citation, but still without invisible characters or a flood of lines. */
export function ownerNote(s) {
  return String(s ?? '').replace(INVISIBLE, '').replace(/\r\n?|[\u2028\u2029]/g, '\n').replace(/[^\S\n]+/g, ' ').replace(/\n{3,}/g, '\n\n').trim().slice(0, 500);
}

// `HUB-12`, of several words too (`BIG-HUB-12`), or the identifier this app gives: the project, then a number (`my-project-004`).
const ID = /^((?=.{4,40}$)[A-Z][A-Z\d]+(-[A-Z][A-Z\d]+)*-\d{1,4}(\.\d{1,2})?( [A-Z])?|(?=.{5,40}$)[a-z0-9]+(-[a-z0-9]+)*-\d{3,4})$/;
const DOC_LINE = /^([\w .-]{1,80}):(\d+)$/;

/** A word of ours for a code found in a document; never a property every object has. */
const own = (table, key) => (typeof key === 'string' && Object.hasOwn(table, key) ? table[key] : undefined);
const plural = (n, [one, many]) => (n > 1 ? many : one);
/** The backend found a private name there and took it out: the rest of the text, a path most often, is about the same thing. */
const holds = (text) => /\[(private|path)\]/.test(String(text ?? ''));
const quoted = (X, paths) => paths.map((x) => (holds(x) ? X.FRAME.pathHidden : cite(x, null, X.lang))).join(', ');

/** As soon as one project is private, a path that was not found where it is said to be may be one of its files. */
const isCareful = (snap) => (snap?.config?.projects ?? []).some((p) => p.private);

/** The files of a reservation with its exceptions: an agent may take the list as its limits, so what is left out is told. */
function filesOf(X, r, files, careful) {
  const F = X.FRAME, but = r.exclude ?? [], more = but.length - MAX_FILES, unseen = new Set(r.unseen ?? []);
  const list = (paths, hidden) => {
    const told = careful ? paths.filter((x) => !unseen.has(x)) : paths, left = paths.length - told.length;
    const text = told.map((x) => quoted(X, [x]) + (unseen.has(x) ? ` ${F.unseen}` : '')).join(', ');
    return [text, left ? `${left} ${plural(left, hidden)}` : ''].filter(Boolean).join(` ${F.and} `);
  };
  return list(files, F.unseenFiles) + (but.length ? ` ${F.except} ${list(but.slice(0, MAX_FILES), F.unseenExceptions)}` : '') + (more > 0 ? ` ${F.and} ${more} ${plural(more, F.moreExceptions)}` : '');
}

/** The files reserved to one holder in one place, at most MAX_FILES of them, and for which mission when it is said. */
function reservedText(X, list, id, guarded, careful) {
  const F = X.FRAME;
  // free text: with a private project it could give back the very path that is only counted
  const named = (x) => (ID.test(x) ? x : guarded || careful || holds(x) ? F.otherMission : cite(x, null, X.lang));
  const forWhom = (r) => (!r.mission ? '' : r.mission === id ? ` ${F.forThis}` : ` ${F.forMission} ${named(r.mission)}`);
  const parts = [];
  let left = MAX_FILES, more = 0;
  for (const r of list) {
    const shown = r.include.slice(0, left);
    left -= shown.length; more += r.include.length - shown.length;
    if (shown.length) parts.push(filesOf(X, r, shown, careful) + forWhom(r));
  }
  // A comma separates the files of one reservation, a semicolon the reservations when one of them says more than its files.
  const sep = list.some((r) => r.exclude?.length || r.mission) ? F.semi : ', ';
  return `${parts.join(sep)}${more ? ` ${F.and} ${more} ${plural(more, F.more)}` : ''} (LOCKS.json)`;
}

/** The lines about reservations: where each one is, who holds it, and what is not told. */
function reservationLines(X, m, snap, person, guarded) {
  const F = X.FRAME, L = [];
  const projects = snap?.config?.projects ?? [], careful = isCareful(snap);
  const { project, here, docs, elsewhere, idle, others } = reservationScope(m, snap);
  const holder = (r) => { const who = person(r.owner); return who === F.theOwner ? F.reservedToOwner : `${F.reservedTo} ${who}`; };
  // a private project gives no path: only how many reservations there are
  const place = (name, list, hidden) => { for (const [who, rs] of Map.groupBy(list, holder)) L.push(`- ${name}, ${who}${F.colon}${hidden ? `${rs.length} ${plural(rs.length, F.count)}, ${F.pathsHidden} (LOCKS.json)` : reservedText(X, rs, m.id, guarded, careful)}`); };
  if ((snap?.docs ?? []).some((d) => d.name === 'LOCKS.json' && d.state !== 'ok')) L.push(`- ${F.locksUnread}`);
  if (!project) L.push(`- ${F.projectUnknown}`);
  else {
    const name = project.private ? F.hereHidden : `${F.here} ${flat(project.label, X.lang)}`;
    if (here.length) place(name, here, project.private); else L.push(`- ${name}${F.colon}${F.noneReserved}`);
  }
  place(F.docs, docs);
  for (const [id, list] of Map.groupBy(elsewhere, (r) => r.project)) {
    const p = projects.find((x) => x.id === id), hidden = p?.private ?? true;
    place(hidden ? (project ? F.elsewhereHidden : F.inProjectHidden) : `${project ? F.elsewhere : F.inProject} ${flat(p.label, X.lang)}`, list, hidden);
  }
  if (others) L.push(`- ${project ? F.otherProjects : F.anyProject}${F.colon}${others} ${plural(others, F.count)}, ${plural(others, F.notCopied)} (LOCKS.json)`);
  L.push(`- ${F.absent}`);
  if (idle.length) {
    const told = careful ? [] : idle, secret = idle.length - told.length;
    const more = told.length - MAX_FILES;
    const why = (r) => (r.state === 'ok' ? F.whyUnplaced : own(F.why, r.state) ?? F.whyUnplaced);
    // an entry that was not understood is quoted whole: a part of it could say more than it did
    const parts = told.slice(0, MAX_FILES).map((r) => `${r.state === 'not_understood' || !r.include?.length ? quoted(X, [r.raw ?? r.id]) : filesOf(X, r, r.include.slice(0, MAX_FILES), careful)} (${person(r.owner)}, ${why(r)})`);
    if (secret) parts.push(`${secret} ${F.idleHidden}, ${F.pathsHidden}`);
    L.push(`- ${F.noEffect}${F.colon}${parts.join(F.semi)}${more > 0 ? ` ${F.and} ${more} ${plural(more, F.more)}` : ''} (LOCKS.json)`);
  }
  return L;
}

/** Text to copy for one mission. `snap` is the coordination snapshot; `kind` one of KINDS, chosen by the owner; `lang` is the language of
 *  the app. Without a kind there is no text, so that nobody gets a mission by default. */
export function composeHandoff({ kind, mission: m, snap, note, lang = 'en' }) {
  const X = frameOf(lang), F = X.FRAME, flatIn = (s) => flat(s, X.lang);
  const frame = own(X.KIND, kind);
  if (!frame) return '';
  const [title, task] = frame;
  const project = projectOf(m, snap);
  const status = val(m.status);
  const name = snap?.config?.ownerName;
  // Every word of a document goes through one of these: quoted, or only told with the line where it is.
  const guarded = mayBePrivate(m, snap);
  const at = (source) => (guarded ? (DOC_LINE.test(source ?? '') ? ` (${source})` : '') : source ? ` (${flatIn(source)})` : '');
  const told = (text, source, instead = F.textHidden) => (guarded || holds(text) ? `${instead}${at(source)}` : cite(text, source, X.lang));
  // Known people are plain words of ours; any other name comes from a document.
  const person = (f) => ({ claude: 'Claude', codex: 'Codex', owner: flatIn(name) || F.theOwner })[personOf(val(f), name)] ?? told(val(f), src(f), F.someone);
  const L = [`${F.head} ${ID.test(m.id) ? m.id : F.noId} | ${title}`, '', F.before, ...F.beforeLines.map((x) => `- ${x}`), '', F.asked, task];
  const words = ownerNote(note);
  if (words) L.push(`${F.note}${F.colon}${words}`);
  const topic = topicOf(m) ?? { value: m.id, source: src(m.status) };
  L.push('', F.data, ...(guarded ? [F.guarded] : []), `${F.mission}${F.colon}${told(val(topic), src(topic))}`);
  L.push(`${F.project}${F.colon}${project?.private ? F.privateProject : project ? flatIn(project.label) : val(m.project) ? told(val(m.project), src(m.project), `${F.unrecognised}, ${F.nameHidden}`) : F.none}`);
  const known = status && status !== 'unknown';
  const where = at(src(m.status));
  const how = originOf(m.status) === 'declared' ? F.status : F.statusDeduced;
  const sentence = val(m.statusText) ? `, ${told(val(m.statusText), src(m.status))}` : '';
  L.push(`${how}${F.colon}${known ? `${own(X.STATUS, status) ?? F.unrecognised}${where}` : `${F.unrecognised}${sentence}`}`);
  L.push(`${F.owner}${F.colon}${val(m.owner) ? person(m.owner) : F.none}`, '', F.readFirst);
  const first = DOC_LINE.exec(src(topic) ?? '');
  L.push(first ? `- ${first[1]}, ${F.line} ${first[2]}` : '- TASKS.md');
  if (val(m.report)) L.push(`- ${F.report}${F.colon}${told(val(m.report), src(m.report))}`);
  L.push(`- ${F.locks}`, '', F.known, ...reservationLines(X, m, snap, person, guarded));
  const deps = [].concat(val(m.depends) ?? []).map(String).filter((x) => ID.test(x));
  if (deps.length) L.push(`- ${F.dependsOn}${F.colon}${deps.join(', ')}`);
  if (val(m.needs)) L.push(`- ${F.needs}${F.colon}${told(val(m.needs), src(m.needs))}`);
  if (val(m.next)) L.push(`- ${F.next}${F.colon}${person(m.next)}`);
  for (const d of m.disagreements ?? []) {
    const side = (v) => { const word = own(d.kind === 'status' ? X.STATUS : F.sides, v?.text); return word ? `${F.open}${word}${F.shut}${at(v?.source)}` : told(v?.text, v?.source); };
    L.push(`- ${F.disagree}${F.colon}${side(d.a)}, ${side(d.b)}`);
  }
  L.push('', F.limits, ...F.limitLines.map((x) => `- ${x}`));
  return L.join('\n');
}

/** Kind chosen beforehand, from names known exactly: the agent that holds the mission hands it to the other one, the owner to the
 *  next actor. Null when nobody can be told for sure: the owner then has to choose. */
export function defaultKind(m, ownerName) {
  const who = (f) => personOf(val(f), ownerName);
  const by = { claude: 'c2x', codex: 'x2c' }, next = { claude: 'o2c', codex: 'o2x' };
  const o = who(m?.owner);
  return o === 'owner' ? next[who(m.next)] ?? null : by[o] ?? null;
}

/** The kind and the note being prepared, one pair for each mission: what was written for one never goes to another. */
export function drafts(missions, ownerName) {
  const all = new Map();
  return (id) => {
    if (!all.has(id)) all.set(id, { kind: defaultKind(missions.find((m) => m.id === id), ownerName), note: '' });
    return all.get(id);
  };
}

/** The hand-off dialog. The preview shows exactly what is copied; the clipboard is written on the Copy click only and never
 *  read. Returns the <dialog>; focus goes back to `opener` when it closes. */
export function openHandoff({ host, t, lang = 'en', snap, missionId, opener, toast = () => {}, onClose = () => {} }) {
  const missions = snap?.missions ?? [];
  const draft = drafts(missions, snap?.config?.ownerName);
  let id = missionId, cur = draft(id);
  const mk = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
  const select = (text, value, opts, on) => {
    const label = mk('label', 'cb-field'); label.append(mk('span', '', text));
    const s = mk('select', 'cb-select');
    for (const [v, x] of opts) { const o = mk('option', '', x); o.value = v; o.selected = v === value; s.append(o); }
    s.addEventListener('change', () => { on(s.value); refresh(); });
    label.append(s);
    return [label, s];
  };
  const preview = mk('textarea'); preview.readOnly = true; preview.spellcheck = false; preview.setAttribute('aria-label', t('coord.ho.preview'));
  const refresh = () => {
    const m = missions.find((x) => x.id === id);
    preview.value = m ? composeHandoff({ kind: cur.kind, mission: m, snap, note: cur.note, lang }) : '';
    copy.disabled = !preview.value;
    need.hidden = !!cur.kind;
  };

  // another mission brings its own draft: neither the kind nor the note of the previous one stays
  const [lm] = select(t('coord.ho.mission'), id, missions.map((m) => [m.id, `${m.id} · ${val(topicOf(m)) ?? ''}`]), (v) => { id = v; cur = draft(id); kindSel.value = cur.kind ?? ''; note.value = cur.note; });
  const [lk, kindSel] = select(t('coord.ho.kind'), cur.kind ?? '', [['', t('coord.ho.choose')], ...KINDS.map((k) => [k, t(`coord.k.${k}`)])], (v) => { cur.kind = v || null; });
  const need = mk('p', 'cb-hint cb-ho-need', t('coord.ho.need')); need.setAttribute('role', 'status');
  const note = mk('textarea'); note.rows = 4; note.maxLength = 500; note.placeholder = t('coord.ho.noteP');
  note.addEventListener('input', () => { cur.note = note.value; refresh(); });
  const ln = mk('label', 'cb-field'); ln.append(mk('span', '', t('coord.ho.note')), note);
  const lp = mk('label', 'cb-field cb-prev'); lp.append(mk('span', '', t('coord.ho.preview')), preview);

  const dlg = mk('dialog', 'cb-dialog cb-ho'); dlg.setAttribute('aria-labelledby', 'cbHoTitle');
  const head = mk('header'); const title = mk('h2', '', t('coord.ho.title')); title.id = 'cbHoTitle';
  const x = mk('button', 'cb-btn cb-iconbtn', '×'); x.type = 'button'; x.setAttribute('aria-label', t('coord.close')); x.addEventListener('click', () => dlg.close());
  head.append(title, x);
  const form = mk('div', 'cb-ho-form'); const safe = mk('p', 'cb-hint', t('coord.ho.safe'));
  form.append(lm, lk, need, ln, safe);
  const grid = mk('div', 'cb-ho-grid'); grid.append(form, lp);
  const foot = mk('footer');
  const close = mk('button', 'cb-btn', t('coord.close')); close.type = 'button'; close.addEventListener('click', () => dlg.close());
  const copy = mk('button', 'cb-btn is-accent', t('coord.ho.copy')); copy.type = 'button';
  copy.addEventListener('click', async () => {
    if (!preview.value) return;
    let ok = false;
    try { await navigator.clipboard.writeText(preview.value); ok = true; } catch (_) {
      preview.focus(); preview.select();
      try { ok = document.execCommand('copy'); } catch (__) { ok = false; }
    }
    toast(t(ok ? 'coord.ho.copied' : 'coord.ho.copyFail'), !ok);
    if (!ok) { preview.focus(); preview.select(); }
  });
  foot.append(close, copy);
  dlg.append(head, grid, foot);
  dlg.addEventListener('close', () => { dlg.remove(); onClose(); opener?.focus?.(); });
  host.append(dlg);
  refresh();
  dlg.showModal();
  kindSel.focus();
  return dlg;
}
