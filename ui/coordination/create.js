// The button "Create" of the form "Start a coordination": what it sends, what is kept to write the message again, and the message of
// a tile. Pure (no DOM), tested by tests/js/coordination-create.test.mjs. The app adds the project and gives the identifier; no file
// of the project is written here or there.
import { filesOf, isFollowed, samePath } from './existing.js';
import { chosenOf, standing } from './crew.js';
import { LEVELS, cleanPath, clean, composeStart, dirsOf, isGoing, isTalkAi, isTalkId, levelOf, line, member, newDraft, talkOf } from './start.js';

/** The app keeps 48 KB of a form: a longer request belongs in a file of the project. */
const MAX_BYTES = 46000;
const EMPTY = { folder: '', rules: [], places: [], texts: [], missions: [], closed: 0, projects: [], more: false };
const list = (x) => (Array.isArray(x) ? x : []);
const text = (x) => (typeof x === 'string' ? x : '');

const FROM = ['app', 'terminal', 'editor'];
/** A conversation as a tile keeps it (`{ ai, id: '' }` for a new chat), or null for anything that does not have the shape of one. */
function talkFrom(t) {
  if (!t || typeof t !== 'object' || !isTalkAi(t.ai)) return null;
  if (t.id === '') return { ai: t.ai, id: '' };
  if (!isTalkId(t.id)) return null;
  // Cut, then cleaned again: half a sign left at the end would be refused by the app.
  return { ai: t.ai, id: t.id, title: line(line(text(t.title)).slice(0, 200)) || null, lastMs: Number.isFinite(t.lastMs) ? t.lastMs : null, from: FROM.includes(t.from) ? t.from : 'terminal', sub: line(text(t.sub)) };
}

/** The form, without what only serves while it is filled. */
export function kept(draft) {
  const { name, what, level, lead, notes, limits, checks, files, added, dirs, only, reuse, seen, picked, agentDirs } = draft;
  return {
    start: isGoing(draft) ? 'go' : 'new', talk: talkFrom(talkOf(draft)),
    name: line(name), path: cleanPath(draft.path), what: clean(what), level, team: draft.team.map(({ id, base, name: n, role, custom }) => ({ id, base, name: line(n), role: line(role), custom })), lead,
    notes: clean(notes), limits: clean(limits), checks: clean(checks), files, added, dirs, only, reuse: reuse ? { key: reuse.key, kind: reuse.kind, mission: reuse.mission ?? null } : null,
    seen: seen ? { folder: seen.folder, places: seen.places, rules: seen.rules, state: standing(draft) } : null,
    // Only the agents that take part: the others are found again when the form opens.
    agents: draft.team.flatMap((m) => chosenOf(draft, m)).map(({ id, name: n, about, ai, from, scope, leads }) => ({ id, name: n, about, ai, from, scope, leads })), picked, agentDirs,
  };
}
export const tooLong = (draft) => new TextEncoder().encode(JSON.stringify(kept(draft))).length > MAX_BYTES;

/** The form again, from what was kept: whatever is missing or odd there takes its usual value. */
export function fromKept(k) {
  const d = newDraft();
  if (!k || typeof k !== 'object') return d;
  for (const f of ['name', 'path', 'what', 'notes', 'limits', 'checks']) d[f] = text(k[f]);
  // A tile made before was for a new project. The conversation only counts when a project goes on; the chosen one stays chosen.
  d.start = k.start === 'go' ? 'go' : 'new';
  const talk = d.start === 'go' ? talkFrom(k.talk) : null;
  d.talk = talk && (talk.id ? talk : 'new');
  const ids = new Map(), team = list(k.team).filter((m) => m && typeof m === 'object').map((m) => {
    const base = text(m.base), n = { ...member(base && text(m.name).startsWith(base) ? base : null, text(m.name), !!m.custom), role: text(m.role) };
    ids.set(m.id, n.id);
    return n;
  });
  if (team.length) { d.team = team; d.lead = ids.get(k.lead) ?? team[0].id; }
  if (LEVELS.includes(k.level)) d.level = k.level;
  const agents = list(k.agents).filter((a) => text(a?.id) && text(a.name)).map((a) => ({ id: a.id, name: a.name, about: text(a.about), ai: text(a.ai), from: text(a.from), scope: text(a.scope) || 'project', on: true, leads: a.leads === true }));
  if (agents.length) d.crew = { ais: [], agents, more: false };
  d.picked = Object.fromEntries(Object.entries(k.picked && typeof k.picked === 'object' ? k.picked : {}).filter(([, v]) => typeof v === 'boolean'));
  d.agentDirs = list(k.agentDirs).filter((x) => typeof x === 'string');
  // What was chosen then stays, whatever is found now.
  d.mine = true;
  d.files = list(k.files).filter((f) => typeof f === 'string'); d.added = list(k.added).filter((f) => typeof f === 'string'); d.only = k.only !== false;
  d.dirs = list(k.dirs).filter((x) => typeof x?.path === 'string').map((x) => ({ path: x.path, n: Number(x.n) || 0, on: x.on !== false }));
  if (k.seen && typeof k.seen === 'object') {
    d.seen = { ...EMPTY, folder: text(k.seen.folder), rules: list(k.seen.rules).filter((r) => typeof r?.path === 'string'),
      places: list(k.seen.places).filter((p) => typeof p?.sub === 'string').map((p) => ({ sub: p.sub, files: list(p.files).filter((f) => typeof f === 'string') })) };
    // Without it (a tile made before), the message says nothing of it rather than something wrong.
    const s = k.seen.state;
    d.seen.state = ['there', 'part', 'new'].includes(s?.kind) ? { kind: s.kind, team: [], n: 0, who: s.who === true, rules: s.rules === true, follow: s.follow === true, blank: s.blank === true } : null;
  }
  const m = k.reuse?.mission;
  if (k.reuse?.kind === 'mission' && typeof m?.sub === 'string') d.reuse = { key: text(k.reuse.key), kind: 'mission', mission: { ...m, id: text(m.id), title: text(m.title), members: list(m.members) } };
  else if (['files', 'fresh'].includes(k.reuse?.kind)) d.reuse = { key: k.reuse.kind, kind: k.reuse.kind };
  return d;
}

/** A long line, cut at a word. */
function short(s) {
  if (s.length <= 90) return s;
  const cut = s.slice(0, 89), at = cut.lastIndexOf(' ');
  return line(`${(at > 50 ? cut.slice(0, at) : cut).replace(/[\s,;:.]+$/, '')}…`);
}

/** The title of a conversation comes from a file: one line, in quotation marks it cannot close, so that it reads as a name and never as
 *  something asked when it is copied into a document for an AI. */
const named = (title) => { const s = short(line(title).replace(/["“”«»]/g, "'")); return s && `“${s}”`; };

/** What the tile says the coordination is about: the first line of the request, or else the mission that goes on, the conversation
 *  that does, or the project. */
export function titleOf(draft) {
  const first = line(clean(draft.what).split('\n').find((l) => l.trim()) ?? ''), m = draft.reuse?.mission;
  return short(first) || line(m?.title) || line(m?.id) || named(talkOf(draft)?.title) || line(draft.name);
}

/** What the app needs to create it. A mission whose documents are where the app does not look by itself is followed by its files. */
export function askOf(draft, { root = '' } = {}) {
  const kind = draft.reuse?.kind, going = kind === 'mission' ? draft.reuse.mission : null, path = cleanPath(draft.path);
  const away = going && draft.seen && !isFollowed(draft.seen, going, root);
  // The message of a tile is written again: it keeps its identifier, as long as it is about the same folder. One that came from the
  // documents of a mission stays with that mission.
  const same = draft.edit && !draft.edit.taken && samePath(draft.edit.folder, path) ? draft.edit.id : '';
  return {
    path, name: line(draft.name), private: !!draft.private, title: titleOf(draft), level: levelOf(draft),
    members: draft.team.map((m) => ({ name: line(m.name), role: line(m.role), lead: m.id === draft.lead, agents: chosenOf(draft, m).map((a) => ({ name: line(a.name), about: line(a.about) })) })),
    files: kind === 'files' ? draft.files : away ? filesOf(draft.seen, going).slice(0, 20) : [], dirs: kind === 'files' ? dirsOf(draft) : [], again: line(going?.id) || same, replaces: draft.edit?.key ?? '', draft: kept(draft),
  };
}

function liveAgain(draft) {
  if (!draft.seen) return draft;
  const { state, ...seen } = draft.seen;
  return Object.assign(draft, { seen: { ...seen, blank: !!state?.blank } });
}

/** The message of a tile, in the language of now. */
export const promptOf = (made, { ownerName = '', root = '', lang = 'en' } = {}) => composeStart(fromKept(made.draft), { ownerName, root, lang, id: made.id, project: made.project ?? '' });

/** The form of a tile, to change its message. Its agents are looked for again, so what is already there is worked out again too. */
export function draftOf(made, config) {
  const project = (config?.projects ?? []).find((p) => p.id === made.project);
  return Object.assign(liveAgain(fromKept(made.draft)), {
    // A project that left the settings no longer says it: the tile does.
    edit: { key: made.key, id: made.id, folder: made.folder, taken: !!line(made.draft?.reuse?.mission?.id) }, private: !!(project ? project.private : made.private),
  });
}
