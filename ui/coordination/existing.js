// What a folder already has to make several AIs work together (`look_for_coordination`), and how it is taken over: in the form
// "Start a coordination" (start-dialog.js) or in the settings (view.js). Pure (no DOM), tested by tests/js/coordination-existing.test.mjs.
// Nothing is taken over by itself: the owner chooses, and no file is changed here. The files an owner already works with may have any
// name: they say which ones, and nobody asks them to rename or to split anything.
import { NONE, chosenOf, isAi, keyOf, leadOf, ownerOf, pickAgents } from './crew.js';
import { KNOWN_AIS, baseName, cleanPath, dirsOf, isGoing, join, leadAi, member, pickTalk } from './start.js';

const FOLDER = 'ai-coordination';
export const MAX_FILES = 20;
export const MAX_DIRS = 5;
const low = (s) => String(s ?? '').toLowerCase();

export const hasFollowUp = (seen) => !!seen && (seen.places.length > 0 || seen.missions.length > 0);
export const isSomething = (seen) => hasFollowUp(seen) || !!seen?.rules.length;
/** The folder `sub` of `folder`, as a full path. */
export const inside = (folder, sub) => (sub ? join(folder, sub) : folder);
const sep = (folder) => (folder.startsWith('/') ? '/' : '\\');

/** What can be chosen, in order: each open mission, the owner's own files, new ones. */
export function choicesOf(seen) {
  if (!seen) return [];
  return [...seen.missions.map((m, i) => ({ key: `mission-${i}`, kind: 'mission', mission: m })), { key: 'files', kind: 'files' }, { key: 'fresh', kind: 'fresh' }];
}
const plain = (p) => low(cleanPath(p)).replaceAll('/', '\\');
const isIn = (at, folder) => !!folder && (at === folder || at.startsWith(`${folder}\\`));
/** The documents of a mission are where the Coordination page looks: in the folder AI-Coordination of the project, or in the one of the settings. */
export function isFollowed(seen, mission, root = '') {
  const at = plain(inside(seen.folder, mission.sub)), home = plain(seen.folder);
  return isIn(at, low(baseName(home)) === FOLDER ? home : `${home}\\${FOLDER}`) || isIn(at, plain(root));
}
/** The documents of a mission, as full paths. */
export const filesOf = (seen, mission) => seen.places.filter((p) => p.sub === mission.sub).flatMap((p) => p.files.map((f) => join(inside(seen.folder, p.sub), f)));

/** Same file: Windows makes no difference between `A` and `a`, the other systems do. */
export const samePath = (a, b) => (String(a).startsWith('/') ? cleanPath(a) === cleanPath(b) : plain(a) === plain(b));

/** The files that can be ticked: `[{ path, name, kind, ai }]` with `kind` one of docs | rules | added | text. What was found with a known
 *  name comes first, then what the owner added, then the other texts of the folder. */
export function filesToTick(seen, added = []) {
  const at = (n) => join(seen.folder, n), under = (sub, f) => (sub ? `${sub}${sep(seen.folder)}${f}` : f), out = [];
  const add = (x) => { if (!out.some((o) => samePath(o.path, x.path))) out.push(x); };
  for (const p of seen.places) for (const f of p.files) add({ path: at(under(p.sub, f)), name: under(p.sub, f), kind: 'docs' });
  for (const r of seen.rules) if (!r.dir) add({ path: at(r.path), name: r.path, kind: 'rules', ai: r.ai });
  const home = `${seen.folder.replace(/[\\/]+$/, '')}${sep(seen.folder)}`;
  for (const p of added) add({ path: p, name: low(p).startsWith(low(home)) ? p.slice(home.length) : p, kind: 'added' });
  for (const n of seen.texts ?? []) add({ path: at(n), name: n, kind: 'text' });
  return out;
}
/** Ticks a file, or takes its tick off. */
export function tick(draft, path, on) {
  const left = draft.files.filter((f) => !samePath(f, path));
  draft.files = on ? [...left, path] : left;
}

/** The files still to choose one by one: those of a folder that is followed whole are not listed again, unless they were ticked. */
export const filesLeft = (draft) => filesToTick(draft.seen, draft.added).filter((f) => draft.files.some((p) => samePath(p, f.path)) || !dirsOf(draft).some((d) => isIn(plain(f.path), plain(d))));
/** A folder picked by the owner, `files`: the texts it has now. They no longer need a tick of their own. False when there is no room. */
export function addDir(draft, { path, files = [] }) {
  const old = draft.dirs.find((d) => samePath(d.path, path));
  if (!old?.on && dirsOf(draft).length >= MAX_DIRS) return false;
  if (old) Object.assign(old, { n: files.length, on: true }); else draft.dirs.push({ path, n: files.length, on: true });
  draft.files = draft.files.filter((f) => !files.some((t) => samePath(t, f)));
  return true;
}
export function tickDir(draft, path, on) {
  const dir = draft.dirs.find((d) => samePath(d.path, path));
  if (!dir || (on && !dir.on && dirsOf(draft).length >= MAX_DIRS)) return false;
  dir.on = on;
  return true;
}

const baseOf = (name) => KNOWN_AIS.find((k) => low(name) === low(k) || new RegExp(`^${k} \\d+$`, 'i').test(name)) ?? null;
/** A row of the form for an AI found in the files: its number stays, "Claude 2" is a Claude. */
const row = (name, role = '') => ({ ...member(name.replace(/ \d+$/, ''), name), role });

/** Who takes part when a folder is given without anything said: who the files speak of, or else the AIs whose rules are there. One AI
 *  alone with its agents is a team; without any, the usual ones come beside it. */
const USUAL = ['Claude', 'Codex'];
function teamOf(draft) {
  const crew = draft.crew ?? NONE;
  const rules = [...new Set((draft.seen?.rules ?? []).map((r) => r.ai).filter(Boolean))].sort((a, b) => (b === USUAL[0]) - (a === USUAL[0])).slice(0, 4);
  const team = crew.ais.length ? crew.ais.map((a) => row(a.name, a.role ?? '')) : rules.map((n) => row(n));
  const some = (m) => crew.agents.some((a) => a.on && a.scope !== 'user' && (!a.ai || isAi(m, a.ai)));
  for (const n of USUAL) if (!team.length || (team.length < 2 && !some(team[0]) && !isAi(team[0], n))) team.push(row(n));
  return { team, lead: team[Math.max(0, crew.ais.findIndex((a) => a.lead))].id };
}
/** The conversation picked by hand in which the orchestrator goes on, or null. */
const pickedTalk = (draft) => (draft.talk?.ai && draft.talk.ai === leadAi(draft) ? draft.talk : null);
/** `{ team, lead }` filled from what was found: the AI of a conversation picked by hand stays the orchestrator, with its row. */
function withTalk(draft, { team, lead }, talk) {
  const filled = { ...draft, team: [...team], lead };
  if (talk) pickTalk(filled, talk);
  return { team: filled.team, lead: filled.lead };
}
/** What was found fills the team by itself, as long as the owner did not change it. A mission that goes on keeps its own. */
export function propose(draft) {
  if (draft.mine || draft.edit || draft.reuse?.kind === 'mission') return;
  const next = withTalk(draft, teamOf(draft), pickedTalk(draft)), as = ({ team, lead }) => JSON.stringify(team.map((m) => [m.name, m.role, m.id === lead]));
  if (as(next) !== as(draft)) Object.assign(draft, next);
}
/** What the app found, or found again with the files the owner added. */
export function takeCrew(draft, crew) {
  draft.crew = crew ?? null;
  propose(draft);
}
/** The team comes from what is in the files. */
export const isFound = (draft) => !draft.mine && !draft.edit && draft.reuse?.kind !== 'mission' && !!draft.crew?.ais.length;

const sameTeam = (a, b) => a.length === b.length && a.every((m, i) => m === b[i]);

/** Another folder was given, or nothing was found: the form goes back to what it was before the takeover. */
export function forget(draft) {
  restore(draft);
  draft.seen = null; draft.reuse = null; draft.files = []; draft.added = []; draft.dirs = []; draft.crew = null; draft.picked = {}; draft.agentDirs = [];
  propose(draft);
}
function restore(draft) {
  const b = draft.before;
  draft.before = null;
  if (!b) return;
  // What the owner changed since then stays.
  if (sameTeam(draft.team, b.taken.team) && draft.lead === b.taken.lead) { draft.team = b.team; draft.lead = b.lead; }
  if (draft.level === b.taken.level) draft.level = b.level;
}

/** The owner chose: the team and the level of the mission fill the form, which stays free to change. */
export function choose(draft, choice) {
  const talk = pickedTalk(draft);
  restore(draft);
  const other = draft.reuse?.kind !== choice?.kind;
  draft.reuse = choice;
  // The documents that are there to follow the work are ticked at first; rules and other texts only when the owner says so.
  if (choice?.kind === 'files' && !draft.files.length && !draft.dirs.length) draft.files = filesToTick(draft.seen).filter((f) => f.kind === 'docs').map((f) => f.path).slice(0, MAX_FILES);
  // Files of their own: nothing else is created, unless the owner wants it.
  if (other) draft.only = choice?.kind === 'files';
  const m = choice?.mission;
  if (!m) { Object.assign(draft, withTalk(draft, draft, talk)); propose(draft); return; }
  const old = { team: draft.team, lead: draft.lead, level: draft.level };
  if (m.members.length) {
    // Its documents may name the agents one by one ("dev", "tester"): they stay under their AI.
    const agentOf = (x) => (baseOf(x.name) ? null : draft.crew?.agents.find((a) => keyOf(a.name) === keyOf(x.name)) ?? null);
    const hands = m.members.map(agentOf).filter(Boolean), ais = m.members.filter((x) => !agentOf(x));
    const team = ais.map((x) => { const base = baseOf(x.name); return { ...member(base, x.name, !base), role: x.role ?? '' }; });
    if (!team.length) team.push(...teamOf(draft).team.slice(0, 1));
    Object.assign(draft, { team, lead: team[Math.max(0, ais.findIndex((x) => x.lead))].id });
    for (const a of hands) if (!ownerOf(draft, a)) team.push(row(a.ai));
    pickAgents(draft, hands, true);
    // A mission with one name: another one of the form stays beside it, unless its agents do the work.
    if (team.length < 2 && !chosenOf(draft, leadOf(draft)).length) team.push(...old.team.filter((x) => low(x.name) !== low(team[0].name)).slice(0, 1));
  }
  Object.assign(draft, withTalk(draft, draft, talk));
  if (m.level) draft.level = m.level;
  draft.before = { ...old, taken: { team: [...draft.team], lead: draft.lead, level: draft.level } };
}

/** When a project goes on, its files are chosen without asking: the latest open mission, else the follow-up documents that are there,
 *  else new ones. Called once the folder was looked at; a choice already made stays. */
export function preselect(draft) {
  if (!isGoing(draft) || !draft.seen || draft.reuse) return;
  const kind = draft.seen.missions.length ? 'mission' : filesToTick(draft.seen).some((f) => f.kind === 'docs') ? 'files' : 'fresh';
  // The app gives the missions latest first.
  choose(draft, choicesOf(draft.seen).find((c) => c.kind === kind));
}

/** The settings that follow what was found: `{ root, projects: [{ label, path }] }`, only what is not set yet. */
export function settingsFrom(seen, { root = '', projects = [] } = {}) {
  const self = low(baseName(seen.folder)) === FOLDER, at = (sub) => inside(seen.folder, sub);
  // The folder of a mission kept in AI-Coordination is not the folder of them all.
  const rank = (p) => (low(p.sub) === FOLDER ? 0 : low(p.sub.split(/[\\/]/)[0]) === FOLDER ? 1 : p.sub === '' ? 2 : seen.missions.some((m) => m.sub === p.sub) ? 3 : 4);
  const [best] = [...seen.places].sort((a, b) => rank(a) - rank(b));
  let found = null;
  if (self) found = seen.folder;
  else if (best) found = at(rank(best) === 1 ? best.sub.split(/[\\/]/)[0] : best.sub);
  else if (seen.projects.length) found = inside(at(seen.projects[0]), 'AI-Coordination');
  const list = seen.projects.map((p) => ({ label: p, path: at(p) }));
  // The folder itself is a project when its documents are in it, unless it gathers projects or is the coordination folder.
  if (!self && !list.length && best) list.push({ label: baseName(seen.folder), path: seen.folder });
  const known = new Set(projects.map((p) => low(cleanPath(p.path))));
  return { root: cleanPath(root) ? null : found, projects: list.filter((p) => !known.has(low(p.path))) };
}
