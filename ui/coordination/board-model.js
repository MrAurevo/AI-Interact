// The cards of the Coordination view: one per mission, from the coordination folders, from the missions declared in the root, and from
// what the button "Create" just prepared (`snap.made`), whose tile is there before any document is written.
// A team found at work and followed has its card too (live-model.js).
// Pure (no DOM), tested by tests/js/coordination-board.test.mjs. What the documents do not say stays unknown: no percentage, no
// presence and no reading is ever supposed. A message is proposed only when the document it names was in the last listing.
import { frameOf } from './frame-en.js';
import { groupOf, personOf, projectOf, topicOf, val } from './model.js';
import { baseName, fileName } from './start.js';
import { alertsOf } from './alerts-model.js';
import { foldersOf } from './crew.js';
import { liveCards } from './live-model.js';

export const STATES = ['ready', 'next', 'decision', 'blocked', 'changes', 'doing', 'accepted', 'review', 'delivered', 'assigned', 'waiting', 'unknown', 'validated', 'closed', 'cancelled'];
export const FILTERS = ['open', 'decision', 'reports', 'check', 'blocked', 'closed', 'all'];
export const LEVELS = ['simple', 'standard', 'advanced'];
const CLOSED = new Set(['closed', 'cancelled']);
/** What the owner said of a mission that is finished: nothing yet, wait for the next one with the same team, or file it. */
const CHOICES = new Set(['ask', 'wait', 'close']);
const FINISHED = new Set(['validated', 'closed', 'cancelled']);
const HANDED = new Set(['delivered', 'review', 'validated', 'closed']);
const OF_STATUS = { in_progress: 'doing', blocked: 'blocked', waiting_review: 'review', waiting_approval: 'decision', ready: 'assigned', planned: 'waiting', completed: 'closed', cancelled: 'cancelled' };
export const TONE = { ready: 'go', decision: 'own', blocked: 'bad', changes: 'warn', review: 'warn', delivered: 'ok', validated: 'ok', closed: 'ok', unknown: 'warn' };

const norm = (s) => String(s ?? '').trim().toLowerCase();
export const join = (...parts) => parts.filter(Boolean).map((p, i) => (i ? String(p).replace(/^[\\/]+/, '') : String(p)).replace(/[\\/]+$/, '')).join(String(parts.find(Boolean) ?? '').startsWith('/') ? '/' : '\\');

/** Which kind of AI a name is: `Claude 2` is a Claude. */
export const kindOf = (name) => norm(name).split(/[\s-]+/)[0];

/** What the name of a member says of its AI: in a team found at work the name is the one of its job. */
const aiName = (m) => m.ai ?? m.name;

/** Is a session of this kind of AI open in the project? It says nothing of which session, nor of what it read.
 *  here | elsewhere | none (the app follows this kind, and sees no session) | unknown (it cannot see this kind of AI) */
export function presenceOf(name, project, snap) {
  const kind = kindOf(name);
  const a = kind === 'claude' || kind === 'codex' ? (snap?.agents ?? []).find((x) => x.id === kind) : null;
  if (!a) return 'unknown';
  if (a.state === 'offline' || !a.sessions) return 'none';
  return project && (a.projects ?? []).includes(project) ? 'here' : 'elsewhere';
}

/** The folder of a coordination, in full: put together from the settings, the snapshot gives no path. With files of the owner's own, it
 *  is the folder of the project: the files may be anywhere. */
export function folderPath(f, snap) {
  if (f.base === 'files') return (snap?.made ?? []).find((m) => m.key === f.key)?.folder ?? null;
  const from = f.base === 'project' ? (snap?.config?.projects ?? []).find((p) => p.id === f.project)?.path : snap?.config?.root;
  return from ? join(from, f.sub) : null;
}

function ofFolder(f, snap) {
  const p = (snap?.config?.projects ?? []).find((x) => x.id === f.project) ?? null;
  return {
    key: `f:${f.key}`, docs: f.key, id: f.id, project: p?.id ?? null, private: !!p?.private, projectName: p ? p.label : f.projectName ?? null, title: f.title, level: f.level, state: f.state, updatedMs: f.updatedMs ?? null,
    members: f.members ?? [], lots: f.lots ?? [], progress: f.progress ?? null, toClose: !!f.toClose, toCheck: f.toCheck ?? 0, files: f.files ?? [], held: f.held ?? [], heldSure: f.heldSure !== false, folder: folderPath(f, snap), mission: null, after: f.after || null,
    // Files of the owner's own are followed as they are, each with its full path.
    own: f.base === 'files', made: null,
  };
}

/** A mission declared in the root with no folder of its own: what one line says, nothing more. */
function ofMission(m, snap) {
  const own = snap?.config?.ownerName ?? '', p = projectOf(m, snap), who = val(m.owner);
  const state = groupOf(m, own) === 'owner' ? 'decision' : OF_STATUS[val(m.status)] ?? 'unknown';
  const at = Date.parse(val(m.updated) ?? '');
  const isAI = who && personOf(who, own) !== 'owner';
  const name = personOf(who, own) === 'claude' ? 'Claude' : personOf(who, own) === 'codex' ? 'Codex' : who;
  const alone = isAI ? [{ key: fileName(name), name, role: null, lead: false, reviewer: false, state, from: 'mission', done: 0, total: 0, mission: null, report: null, resume: null, replaces: null, reportState: null, reportMs: null, rev: null, note: null }] : [];
  // What one line does not say comes from the mission before: the level, and the team with its agents. Only the state of its owner is known.
  const team = teamOf(m.members).map((x) => (x.key === alone[0]?.key ? { ...x, state, from: 'mission' } : x));
  return {
    key: `m:${m.id}`, docs: null, id: m.id, project: p?.id ?? null, private: !!p?.private, projectName: p ? p.label : val(m.project), title: val(topicOf(m)), level: m.level || null, state, updatedMs: Number.isNaN(at) ? null : at,
    members: team.length ? team : alone,
    lots: [], progress: null, toClose: false, toCheck: 0, files: [], folder: null, mission: m.id, own: false, made: null, after: m.after || null,
  };
}

/** Who does a task, as read on the screen and in a document: the AI, with its agents the document names. "Claude (dev, tester)". */
export const doersOf = (card, l) => l.owners.map((k) => {
  const its = (l.agents ?? []).filter((a) => a.ai === k).map((a) => a.name), name = card.members.find((m) => m.key === k)?.name ?? k;
  return its.length ? `${name} (${its.join(', ')})` : name;
}).join(', ');

/** `text` without these names and paths, however they are typed: `D:\\Work`, `d:/work/`. */
export function hide(text, secrets) {
  const all = [...new Set(secrets.filter((s) => typeof s === 'string').map((s) => s.trim().replace(/[\\/]+$/, '')).filter((s) => s.length > 1))].sort((a, b) => b.length - a.length);
  const any = all.map((s) => s.split(/[\\/]+/).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('[\\\\/]+'));
  return any.length ? text.replace(new RegExp(any.join('|'), 'gi'), '[…]') : text;
}

/** What an identifier given by the app says of a private project: `secret-004`, when it was made private later. */
const told = (c) => { const base = c.private ? /^(.+)-\d{3,4}$/.exec(c.id ?? '')?.[1] : null; return base && (c.made || !c.project || base === c.project) && !/^private(-\d+)?$/.test(base) ? base : null; };
export const idOf = (c) => (told(c) ? `[…]${c.id.slice(told(c).length)}` : c.id);
/** Where the agents of the form are, when it is not in the project. */
const placesIn = (d) => [...(Array.isArray(d?.agentDirs) ? d.agentDirs : []), ...foldersOf((Array.isArray(d?.agents) ? d.agents : []).filter((a) => typeof a?.from === 'string'))];
/** A text of a card of a private project, without its name and its folders. */
export const shielded = (c, text, label) => (c.private ? hide(text, [...(c.own ? c.files.map((f) => pathIn(c, f.name).replace(/[\\/][^\\/]*$/, '')) : []), ...(c.made?.dirs ?? []), ...placesIn(c.made?.draft), c.folder, c.made?.folder, c.made?.draft?.path, c.made?.draft?.name, c.made?.draft?.seen?.folder, label, told(c)]) : text);

/** A team as the app keeps it, without what the documents say of each one's work. */
const teamOf = (list) => (list ?? []).map((x) => ({ key: fileName(x.name), name: x.name, role: x.role || null, lead: !!x.lead, reviewer: false, agents: (x.agents ?? []).map((a) => ({ name: a.name, about: a.about ?? '', state: 'none', done: 0, total: 0 })), state: 'waiting', from: 'app', done: 0, total: 0, mission: null, report: null, resume: null, replaces: null, reportState: null, reportMs: null, rev: null, note: null }));

/** A coordination created here whose documents are not written yet: everything is known from the form. */
function ofMade(m, snap) {
  const p = (snap?.config?.projects ?? []).find((x) => x.id === m.project) ?? null;
  return {
    key: `c:${m.key}`, docs: null, id: m.id, project: p?.id ?? null, private: p ? !!p.private : !!m.private, projectName: p ? p.label : baseName(m.folder) || null, title: m.title || null, level: m.level || null, state: hasForm(m) ? 'ready' : 'waiting', updatedMs: m.createdMs || null,
    members: teamOf(m.members),
    lots: [], progress: null, toClose: false, toCheck: 0, files: [], folder: null, mission: null, own: false, made: m, after: m.after || null,
  };
}
/** A mission that waits for the next one and whose documents were tidied or deleted: the app kept what its card needs. */
function ofKept(s, snap) {
  const p = (snap?.config?.projects ?? []).find((x) => x.id === s.project) ?? null, hidden = p ? !!p.private : !!s.private;
  return {
    key: s.key, docs: null, id: s.id, project: p?.id ?? null, private: hidden, projectName: p ? p.label : null, title: hidden ? null : s.title || null, level: s.level || null, state: 'closed', updatedMs: s.sinceMs || null,
    members: teamOf(s.members), lots: [], progress: null, toClose: false, toCheck: 0, files: [], folder: null, mission: null, own: false, made: null, after: null,
  };
}
/** The card of a finished mission the owner was asked about. `said`: what its documents tell, which the choice does not change. */
function settle(c, s) {
  // Cancelled is not finished: nothing follows it.
  if (!s || !CHOICES.has(s.choice) || c.state === 'cancelled') return c;
  const over = { settled: s.choice, next: s.next || '', said: { state: c.state, members: c.members, progress: c.progress, toCheck: c.toCheck } };
  if (s.choice !== 'wait') return { ...c, ...over, state: FINISHED.has(c.state) ? c.state : 'delivered' };
  return { ...c, ...over, state: 'next', members: teamOf(s.members?.length ? s.members : c.members), level: c.level ?? (s.level || null), progress: null, toCheck: 0 };
}
/** The card as its documents tell it, whatever the owner chose: what is left to close, its tasks, its history. */
export const asSaid = (c) => (c.said ? { ...c, ...c.said, closed: CLOSED.has(c.said.state) } : c);
/** The mission that took the place of this one. */
export const heirOf = (c, cards) => cards.find((x) => x.after && x.key !== c.key && norm(x.after) === norm(c.id) && x.project === c.project) ?? null;

/** The card a coordination created here turned into, once its documents were found. */
const isOf = (c, m) => c.docs === m.key || (norm(c.id) === norm(m.id) && (!c.project || !m.project || c.project === m.project));

const waits = (c) => !c.settled && !CLOSED.has(c.state) && (c.state === 'decision' || c.members.some((m) => m.state === 'decision') || c.lots.some((l) => l.state === 'decision'));
const stuck = (c) => !c.settled && !CLOSED.has(c.state) && (c.state === 'blocked' || c.members.some((m) => m.state === 'blocked') || c.lots.some((l) => l.state === 'blocked'));
const odd = (c) => !c.settled && !CLOSED.has(c.state) && (c.toClose || c.state === 'unknown');
/** A mission that is finished stays open until the owner said what comes next. */
const closed = (c) => (c.settled ? c.settled === 'close' : CLOSED.has(c.state));
const RANK = (c) => (own(c, 'waits') ? 0 : c.state === 'ready' || c.settled === 'ask' ? 1 : own(c, 'stuck') ? 2 : closed(c) ? 5 : c.state === 'waiting' || c.state === 'rest' ? 4 : 3);

/** It is so of this mission, or of one it goes on with and that is not finished yet. */
export const own = (c, what) => !!c[what] || (c.before ?? []).some((x) => x[what]);
/** The cards, with those that are a line in the card of the mission that follows them. */
export const everyCard = (cards) => cards.flatMap((c) => [c, ...(c.before ?? [])]);

/** One card for a work that goes on: a mission still open is a line in the card of the one that follows it (`snap.continues`, said by the
 *  engine: same project, same letters, same team). Both stay cards when the one that follows is not there, or when either is closed. */
function goOn(cards, list) {
  // A card made here keeps the key of its own (`c:`) for the engine until its documents are known there.
  const at = (key) => cards.find((c) => c.key === key || (c.docs && c.docs === key)) ?? cards.find((c) => c.made && `c:${c.made.key}` === key), next = new Map();
  for (const { key, by } of list ?? []) { const a = at(key), b = at(by); if (a && b && a !== b && !a.closed && !b.closed) next.set(a, b); }
  const inside = new Map();
  for (const c of next.keys()) {
    const seen = new Set([c]);
    let top = next.get(c);
    while (next.has(top) && !seen.has(top)) { seen.add(top); top = next.get(top); }
    // Some that would follow each other: nothing is hidden.
    if (!seen.has(top)) inside.set(c, top);
  }
  return cards.filter((c) => !inside.has(c)).map((c) => { const before = cards.filter((x) => inside.get(x) === c); return before.length ? { ...c, before } : c; });
}

/** Every card, what waits for the owner first, then the newest. A mission that has its own folder is shown once, from there. */
export function cardsOf(snap) {
  const folders = (snap?.folders ?? []).map((f) => ofFolder(f, snap));
  const missions = (snap?.missions ?? []).map((m) => ofMission(m, snap))
    .filter((c) => !folders.some((f) => norm(f.id) === norm(c.id) && (!c.project || !f.project || f.project === c.project)));
  const all = [...folders, ...missions];
  for (const m of snap?.made ?? []) {
    const c = all.find((x) => x.docs === m.key) ?? all.find((x) => !x.made && isOf(x, m));
    // A private project that left the settings stays private.
    if (c) Object.assign(c, { made: m, state: c.state === 'ready' && !hasForm(m) ? 'waiting' : c.state, level: c.level ?? (m.level || null), title: c.title ?? (m.title || null), after: c.after ?? (m.after || null), private: c.private || (!c.project && !!m.private) });
    // Started, then its documents were deleted: it is over, not "ready" again.
    else if (!m.found) all.push(ofMade(m, snap));
  }
  all.push(...liveCards(snap));
  const settled = new Map((snap?.settled ?? []).map((s) => [s.key, s]));
  for (const s of settled.values()) if (s.choice === 'wait' && !all.some((c) => c.key === s.key)) all.push(ofKept(s, snap));
  // A report the owner said they looked at is no longer counted. Without alerts in the snapshot, the documents alone tell.
  const toCheck = (c) => (snap?.alerts && c.docs ? alertsOf(c, snap).filter((a) => a.kind === 'report' && !a.seen).length : c.toCheck);
  // One file may hold them all: the next mission then has the key of the last one, and what was said of that one is not about it.
  const saidOf = (c) => { const s = settled.get(c.key); return s?.id && c.id && norm(s.id) !== norm(c.id) ? undefined : s; };
  const told = all.map((c) => settle({ ...c, toCheck: toCheck(c) }, saidOf(c))).map((c) => ({ ...c, waits: waits(c), stuck: stuck(c), odd: odd(c), closed: closed(c) }));
  return goOn(told, snap?.continues)
    .sort((a, b) => RANK(a) - RANK(b) || (b.updatedMs ?? 0) - (a.updatedMs ?? 0) || String(a.id).localeCompare(String(b.id), 'en', { numeric: true }));
}

const IS = { open: (c) => !c.closed, decision: (c) => c.waits, reports: (c) => !c.closed && c.toCheck > 0, check: (c) => c.odd, blocked: (c) => c.stuck, closed: (c) => c.closed, all: () => true };
/** A card is shown for its mission, or for one that is ending in it. */
const PASS = Object.fromEntries(Object.entries(IS).map(([k, is]) => [k, (c) => everyCard([c]).some(is)]));

/** `project`: an id, or `?` for the projects that are not in the settings. `ai`: a kind of AI. */
export function pick(cards, { state = 'open', project = '', ai = '', level = '' } = {}) {
  const fits = (c) => (IS[state] ?? IS.open)(c) && (!project || (project === '?' ? !c.project : c.project === project)) && (!ai || c.members.some((m) => kindOf(aiName(m)) === ai)) && (!level || c.level === level);
  // One and the same mission has to fit: the level of one and the AI of another would show a card that has neither.
  return cards.filter((c) => everyCard([c]).some(fits));
}

export const figures = (cards) => ({
  decision: cards.filter(PASS.decision).length, reports: everyCard(cards).filter((c) => !c.closed).reduce((n, c) => n + c.toCheck, 0), check: cards.filter(PASS.check).length,
  blocked: cards.filter(PASS.blocked).length, open: cards.filter(PASS.open).length,
});

/** The kinds of AI named in the cards, for the filter: `[kind, name]`. */
export function aisOf(cards) {
  const out = new Map();
  for (const m of everyCard(cards).flatMap((c) => c.members)) { const name = aiName(m), kind = kindOf(name); if (kind && !out.has(kind)) out.set(kind, name.trim().split(/[\s-]+/)[0]); }
  return [...out].sort((a, b) => a[1].localeCompare(b[1]));
}

/** A tile the app made by itself, for a mission that follows another one in the same file, has no form: there is no starting message to
 *  write from it, nor anything to edit. */
export const hasForm = (made) => !!made && !made.inherited && !!made.draft && typeof made.draft === 'object';
/** The message for the lead is still to be given: no document says that it was. */
export const isDue = (card) => hasForm(card.made) && !card.closed && !card.settled && (card.state === 'ready' || (card.made.createdMs ?? 0) > (card.updatedMs ?? 0));

const has = (card, name) => !!name && card.files.some((f) => f.name === name);
/** The files of the owner that are for this mission: the ones chosen one by one, and in a whole folder those that name it (`about`). */
const ofOwner = (card) => card.files.filter((f) => f.state === 'ok' && f.about !== false);
/** The documents everybody shares: the files of the owner (all of a folder until one names the mission), or the one document of a small mission. */
export const commonDocs = (card) => {
  if (!card.own) return has(card, 'MISSION.md') ? ['MISSION.md'] : [];
  const mine = ofOwner(card);
  return (mine.length ? mine : card.files.filter((f) => f.state === 'ok')).map((f) => f.name);
};
/** Where to read them, for a message: a folder is named whole rather than each of its files. */
export const commonPaths = (card) => (card.own && !ofOwner(card).length && card.made?.dirs?.length ? card.made.dirs : commonDocs(card).map((n) => pathIn(card, n)));
/** The full path of a document of a card. */
export const pathIn = (card, name) => (card.own && card.files.find((f) => f.name === name)?.path) || join(card.folder, name);

/** The short messages of a card: `{ kind, to, doc, text, now }`. `to` is null when it is up to the owner to choose who takes over.
 *  `lang`: the language of the app. `now`: the documents say this one is due; the others stay available. Closed missions only keep their result. */
export function messagesOf(card, lang = 'en') {
  if (!card.folder || card.state === 'ready' || card.state === 'next') return [];
  const out = [], S = frameOf(lang).SHORT, common = commonDocs(card);
  const add = (kind, to, doc, now, text = S[kind]) => { if (has(card, doc)) out.push({ kind, to, doc, now, text: `${text}\n${pathIn(card, doc)}` }); };
  // A document several AIs share: the message says who is meant, and for which mission when the file may hold others.
  const id = card.own ? card.id : '', share = (kind, to, who, now, text) => { if (common.length) out.push({ kind, to, doc: common[0], now, who, text: [text, ...commonPaths(card)].join('\n') }); };
  const lead = card.members.find((m) => m.lead)?.name ?? null;
  // Closed in its documents, while the owner has not said yet what comes next: the same message as once it is filed.
  const over = card.closed || card.state === 'closed', ended = over || card.state === 'validated';
  if (ended && card.state !== 'cancelled' && card.own) share('validated', lead, null, true, S.validated);
  else if (ended && card.state !== 'cancelled') add('validated', lead, has(card, 'BILAN.md') ? 'BILAN.md' : 'MISSION.md', true);
  if (over) return out;
  for (const m of card.members) {
    const finished = FINISHED.has(m.state), reported = m.reportState;
    if (!m.lead && m.report) {
      // Only a report that says so is passed on as finished work.
      const kind = reported === 'blocked' || reported === 'decision' ? reported : HANDED.has(reported) ? 'done' : 'progress';
      add(kind, lead, m.report, !finished && (!reported || (m.state === reported && kind !== 'progress')));
    }
    if (m.resume) add('takeover', m.name, m.resume, !finished && !reported, S.takeover(m.replaces ?? S.anAI));
    if (m.resume && !m.lead && m.replaces) add('replaced', lead, m.resume, false, S.replaced(m.replaces, m.name));
    if (!m.lead && m.mission && !finished) {
      if (m.state === 'changes') add('changes', m.name, m.mission, true);
      else add(m.reviewer ? 'review' : 'mission', m.name, m.mission, m.state === 'assigned');
    }
    if (m.lead || !common.length || ['validated', 'cancelled'].includes(m.state)) continue;
    if (!m.report && !reported) {
      const kind = m.state === 'blocked' || m.state === 'decision' ? m.state : HANDED.has(m.state) ? 'done' : ['doing', 'accepted'].includes(m.state) ? 'progress' : null;
      if (kind) share(kind, lead, m.name, kind !== 'progress', S[{ done: 'doneBy', blocked: 'blockedBy', decision: 'decisionBy', progress: 'progressBy' }[kind]](m.name, id));
    }
    if (!m.mission && !HANDED.has(m.state)) {
      const kind = m.state === 'changes' ? 'changes' : m.reviewer ? 'review' : 'mission';
      share(kind, m.name, m.name, m.state === 'assigned' || m.state === 'changes', S[`${kind}In`](m.name, id));
    }
  }
  // The newest of the documents that say how to go on: a later one has its date in its name.
  add('resume', null, card.files.map((f) => f.name).filter((n) => /^REPRISE-\d{8}-\d{4}\.md$/.test(n)).sort().at(-1) ?? 'REPRISE.md', false);
  return out.sort((a, b) => Number(b.now) - Number(a.now));
}

/** What the documents tell, newest first: `{ ms, kind: 'report' | 'file' | 'told' | 'seen', who, state, name }`. `events`: the changes of
 *  state the app kept, `told` with the date of the document, `seen` with the moment it noticed them. A date written in a report is what
 *  the AI declared; the date of a file only says when it was last written, not by whom. */
export function historyOf(card, now = Date.now(), events = []) {
  const told = card.members.filter((m) => m.reportMs && m.reportState).map((m) => ({ ms: m.reportMs, kind: 'report', who: m.name, state: m.reportState, name: m.report }));
  const kept = events.filter((e) => `f:${e.card}` === card.key && !told.some((x) => e.declared && x.ms === e.ms && x.who === e.who && x.state === e.state))
    .map((e) => ({ ms: e.ms, kind: e.declared ? 'told' : 'seen', who: e.who ?? null, state: e.state, name: e.doc ?? null }));
  const born = card.made?.createdMs ? [{ ms: card.made.createdMs, kind: 'made' }] : [];
  return [...told, ...kept, ...born, ...card.files.filter((f) => f.ms && f.ms <= now + 60000).map((f) => ({ ms: f.ms, kind: 'file', name: f.name }))].sort((a, b) => b.ms - a.ms).slice(0, 60);
}

/** The documents an AI without access to the disk needs: its mission, its takeover when there is one, and the common rules. */
export const outsideDocs = (card, member) => (card.own ? commonDocs(card) : [member.resume, member.mission, 'REGLES.md', 'MISSION.md', 'TASKS.md'].filter((n, i, all) => has(card, n) && all.indexOf(n) === i));
/** The AIs that text can be prepared for: the ones that have instructions, in their own document or in the common one. */
export const outsideFor = (card) => (card.state === 'ready' || card.settled || card.closed ? [] : card.members.filter((m) => outsideDocs(card, m).some((n) => n === m.mission || n === m.resume) || (!m.lead && commonDocs(card).length > 0)));
/** One text with those documents in full. `docs`: `[{ name, text }]`. `part`: the common document the AI writes in, when it has no report. */
export function outsideText(member, docs, lang = 'en', part = null) {
  const F = frameOf(lang).OUTSIDE;
  return [F.intro(member.name), F.rules.map((r) => `- ${r}`).join('\n'), part ? F.backPart(member.name, part) : F.back(`RETOUR-${member.key}.md`),
    ...docs.map((d) => `===== ${F.doc(d.name)} =====\n${d.text.trim()}\n===== ${F.end(d.name)} =====`)].join('\n\n');
}

/** The common document an AI writes its part in; null when it has a report of its own. */
export const partOf = (card, member) => (card.own ? commonDocs(card)[0] ?? null : card.level === 'simple' && !member.report && !member.mission && has(card, 'MISSION.md') ? 'MISSION.md' : null);

/** The sensitive things found in several documents: `[{ kind, count, where: [{ name, lines }] }]`. */
export function foundIn(docs) {
  const out = new Map();
  for (const d of docs) for (const f of d.found ?? []) {
    const o = out.get(f.kind) ?? { kind: f.kind, count: 0, where: [] };
    o.count += f.count; o.where.push({ name: d.name, lines: f.lines ?? [] });
    out.set(f.kind, o);
  }
  return ['secret', 'private', 'email', 'path'].filter((k) => out.has(k)).map((k) => out.get(k));
}

/** The letters of a project as typed in the settings, several with a space or a comma: words that start with a letter, joined by a
 *  dash, short enough for a number to follow (an identifier has 40 characters at most). `refused`: the others, as they were typed. */
export function readPrefixes(text) {
  const prefixes = new Set(), refused = [];
  for (const typed of String(text ?? '').split(/[\s,;]+/).filter(Boolean)) {
    const p = typed.replace(/-+$/, '').toUpperCase();
    if (p.length <= 35 && /^[A-Z][A-Z\d]+(-[A-Z][A-Z\d]+)*$/.test(p)) prefixes.add(p); else refused.push(typed);
  }
  return { prefixes: [...prefixes], refused };
}

/** A new line for the settings from a folder the owner picked, or null when it is already there. */
export function newProject(path, card, config) {
  const clean = norm(String(path).replace(/[\\/]+$/, '').replace(/\//g, '\\'));
  if ((config?.projects ?? []).some((p) => norm(String(p.path).replace(/[\\/]+$/, '').replace(/\//g, '\\')) === clean)) return null;
  // Of several words, the first one.
  const prefix = /^([A-Z][A-Z\d]+)(?:-[A-Z][A-Z\d]+)*-\d/.exec(card?.id ?? '')?.[1];
  const taken = (config?.projects ?? []).some((p) => (p.prefixes ?? []).includes(prefix));
  return { label: card?.projectName && card.projectName.length <= 60 ? card.projectName : baseName(path) || path, path, prefixes: prefix && !taken ? [prefix] : [], private: false };
}
