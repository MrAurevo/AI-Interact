// "Start a coordination": the draft of a mission for several AIs, the suggested level and the first message for the one that leads,
// which the texts call the orchestrator.
// Pure (no DOM), tested by tests/js/coordination-start.test.mjs. Nothing here creates a file: the orchestrator does, once the owner
// has pasted the message. The message is in the language of the app (frame-en.js, frame-fr.js). What the button "Create" sends, and
// the draft it keeps for the tile, are in create.js.
import { agentsOf, chosenOf, isAi, leadOf, standing } from './crew.js';
import { frameOf } from './frame-en.js';
import { SIZE_WORDS } from './frame-fr.js';

export const LEVELS = ['simple', 'standard', 'advanced'];
/** Offered by name; any other AI is typed in. None is tied to a vendor or needs to be installed. */
export const KNOWN_AIS = ['Claude', 'Codex', 'Gemini', 'Muse', 'ChatGPT', 'Copilot', 'Cursor'];
const LONG = 600, MEDIUM = 160;   // characters of a request

let lastId = 0;
export const member = (base, name, custom = false) => ({ id: ++lastId, base, name, role: '', custom });

/** An empty form: Claude leads, Codex helps, the level follows the suggestion until one is chosen. `seen`: what the folder already has;
 *  `reuse`: what the owner chose to do with it, and `before`: the form as it was until then (existing.js). `files`: the full paths of
 *  the owner's own files, when they work with those, `added`: the ones picked by hand, `dirs`: the folders picked to be followed whole
 *  (`{ path, n, on }`: how many texts it had, and whether it is ticked), and `only`: no other document is created.
 *  `edit`: the tile whose message is written again, `{ key, id, folder }`. `crew`: the AIs and the agents already there (crew.js),
 *  `picked`: the agents the owner ticked or not (`{ id: true | false }`), `agentDirs`: the folders given because they hold agents, and
 *  `mine`: the owner changed the team, so nothing found changes it again. `start`: null on the first screen, 'new' for a new project,
 *  'go' to continue one. `talks`: what `list_coordination_talks` last gave for this folder, never kept in a tile. `talk`: the
 *  conversation to go on with, as the owner chose it: null (the suggested one), 'new' or one of the list. */
export function newDraft() {
  const team = [member('Claude', 'Claude'), member('Codex', 'Codex')];
  return { name: '', path: '', what: '', level: null, team, lead: team[0].id, notes: '', limits: '', checks: '', private: false, seen: null, reuse: null, before: null, files: [], added: [], dirs: [], only: true, edit: null, crew: null, picked: {}, agentDirs: [], mine: false, start: null, talks: null, talk: null };
}
/** The folders of the owner that are followed whole, as full paths. */
export const dirsOf = (draft) => draft.dirs.filter((d) => d.on).map((d) => d.path);

/** Adds an AI. The second one of a kind numbers both: "Claude" becomes "Claude 1" and "Claude 2". Without a name: a custom one. */
export function addMember(draft, base = null) {
  draft.mine = true;
  if (!base) { draft.team.push(member(null, '', true)); return; }
  const same = draft.team.filter((m) => m.base === base);
  if (same.length === 1) same[0].name = `${base} 1`;
  const top = Math.max(0, ...same.map((m) => Number(m.name.slice(base.length)) || 0));
  draft.team.push(member(base, same.length ? `${base} ${top + 1}` : base));
}

/** Removes an AI; the first one left leads when the lead goes, and the last of a kind loses its number. */
export function removeMember(draft, id) {
  const gone = draft.team.find((m) => m.id === id);
  if (!gone || draft.team.length < 2) return;
  draft.mine = true;
  draft.team = draft.team.filter((m) => m !== gone);
  if (draft.lead === id) draft.lead = draft.team[0].id;
  const same = gone.base ? draft.team.filter((m) => m.base === gone.base) : [];
  if (same.length === 1) same[0].name = gone.base;
}

const plain = (s) => String(s ?? '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
// Invisible and control characters never reach the message; a field of one line keeps one line.
export const clean = (s) => String(s ?? '').replace(/\r\n?|[\u2028\u2029]/g, '\n').replace(/[^\P{C}\n\t]/gu, '').replace(/\n{3,}/g, '\n\n').trim();
export const line = (s) => clean(s).replace(/\s+/g, ' ');

/** The name of an AI in a file name: capitals, digits and dashes only. */
export const fileName = (name) => plain(name).toUpperCase().replace(/[^A-Z0-9]+/g, '-').replace(/^-+|-+$/g, '');

/** A folder as typed, pasted ("Copy as path" adds quotes) or chosen. */
export function cleanPath(raw) {
  const p = line(raw).replace(/^"(.*)"$/, '$1').trim();
  return /^([a-z]:)?[\\/]$/i.test(p) ? p : p.replace(/[\\/]+$/, '');
}
export const isFullPath = (p) => /^[a-z]:[\\/]/i.test(p) || /^\\\\[^\\]+\\[^\\]+/.test(p) || /^\/[^/]/.test(p);
export const baseName = (p) => (/^[a-z]:[\\/]?$/i.test(p) ? '' : p.split(/[\\/]/).filter(Boolean).pop() ?? '');
export const join = (folder, name) => `${folder}${/[\\/]$/.test(folder) ? '' : /^\//.test(folder) ? '/' : '\\'}${name}`;

/** The level that fits the request, and why: `{ level, why }` with `why` one of phases | team | long | short | parts. A suggestion only. */
export function suggestLevel(draft) {
  const words = plain([draft.what, draft.notes, draft.limits].join('\n')), size = clean(draft.what).length, n = draft.team.length;
  if (SIZE_WORDS.advanced.test(words)) return { level: 'advanced', why: 'phases' };
  if (n > 4) return { level: 'advanced', why: 'team' };
  if (size > LONG) return { level: 'advanced', why: 'long' };
  if (size > MEDIUM) return { level: 'standard', why: 'parts' };
  if (size && SIZE_WORDS.simple.test(words)) return { level: 'simple', why: 'short' };
  return { level: 'standard', why: 'parts' };
}
export const levelOf = (draft) => draft.level ?? suggestLevel(draft).level;

/** The AIs whose conversations the app lists and opens. */
const TALK_AIS = ['Claude', 'Codex'];
export const isTalkAi = (ai) => TALK_AIS.includes(ai);
/** `8-4-4-4-12` hexadecimal digits and nothing else, as in the app: an identifier goes into a link and on a command line. */
export const isTalkId = (id) => typeof id === 'string' && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(id);

export const isGoing = (draft) => draft.start === 'go';
/** The AI of the orchestrator when its conversations can be opened: 'Claude', 'Codex' or ''. */
export function leadAi(draft) {
  const lead = leadOf(draft);
  return TALK_AIS.find((ai) => isAi(lead, ai)) ?? '';
}
/** The latest conversation of the AI that leads where nobody is at work, or null. A busy one can still be chosen. */
export function bestTalk(draft) {
  const ai = leadAi(draft);
  return (draft.talks?.talks ?? []).filter((t) => t.ai === ai && !t.busy).reduce((best, t) => (!best || t.lastMs > best.lastMs ? t : best), null);
}
/** The conversation the orchestrator goes on in: one of the list, or `{ ai, id: '' }` for a new chat. Null when its AI has none to
 *  open. A new project and a private one always start in a new chat: nothing of the conversations of a private project is used. */
export function talkOf(draft) {
  const ai = leadAi(draft);
  if (!ai) return null;
  const fresh = { ai, id: '' };
  if (!isGoing(draft) || draft.private || draft.talks?.private || draft.talk === 'new') return fresh;
  // A chosen one stays chosen when the list no longer shows it; the list has its title of now.
  const chosen = draft.talk?.ai === ai ? draft.talk : null;
  if (chosen) return draft.talks?.talks.find((t) => t.ai === ai && t.id === chosen.id) ?? chosen;
  return bestTalk(draft) ?? fresh;
}
/** The owner chose a conversation, or 'new'. One of another AI makes that AI the orchestrator, with a row of its own when it has none. */
export function pickTalk(draft, talk) {
  if (talk === 'new') { draft.talk = 'new'; return; }
  if (!isTalkAi(talk?.ai)) return;
  draft.talk = talk;
  if (leadAi(draft) === talk.ai) return;
  if (!draft.team.some((m) => isAi(m, talk.ai))) addMember(draft, talk.ai);
  draft.lead = draft.team.find((m) => isAi(m, talk.ai)).id;
  draft.mine = true;
}
/** Another folder: its conversations are not these. */
export function forgetTalks(draft) { draft.talks = null; draft.talk = null; }

/** What is missing before the coordination can be created, in the order of the form: `[{ field, key }]`. */
export function problems(draft) {
  const out = [], path = cleanPath(draft.path);
  if (!line(draft.name)) out.push({ field: 'name', key: 'needName' });
  if (!isFullPath(path)) out.push({ field: 'path', key: path ? 'badPath' : 'needPath' });
  const kind = draft.reuse?.kind;
  if (!kind && (draft.seen?.places.length || draft.seen?.missions.length)) out.push({ field: 'reuse', key: 'needChoice' });
  if (kind === 'files' && !draft.files.length && !dirsOf(draft).length) out.push({ field: 'reuse', key: 'needFiles' });
  // A mission that goes on already has its request, and a project that goes on may have none: the orchestrator then says where it is.
  if (!clean(draft.what) && kind !== 'mission' && !isGoing(draft)) out.push({ field: 'what', key: 'needWhat' });
  // One AI with agents of its own is already several at work. The one that only says how to orchestrate is its own part.
  const works = (list) => list.some((a) => !a.leads), [one] = draft.team;
  if (draft.team.length < 2 && !(one && works(chosenOf(draft, one)))) out.push({ field: 'team', key: one && works(agentsOf(draft, one)) ? 'needAgent' : 'needTeam' });
  const seen = new Set();
  for (const m of draft.team) {
    const f = fileName(m.name);
    if (!f) out.push({ field: `ai-${m.id}`, key: 'needAi' });
    else if (seen.has(f)) out.push({ field: `ai-${m.id}`, key: 'sameAi' });
    seen.add(f);
  }
  return out;
}

const listed = (F, names) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} ${F.and} ${names.at(-1)}`);

/** The agents of an AI, in TEAM: who they are, and the file to read before giving them work. */
const crewLines = (F, agents) => (agents.length ? [`  ${F.crew.has(agents.length)}`, ...agents.map((a) => `  - ${line(a.name)}${line(a.about) ? `${F.colon}${line(a.about)}` : ''} (${line(a.from)})`)] : []);
/** A few names, then how many more. */
const some = (F, agents) => (agents.length > 9 ? listed(F, [...agents.slice(0, 8).map((a) => line(a.name)), F.crew.more(agents.length - 8)]) : listed(F, agents.map((a) => line(a.name))));

/** The documents of a new mission: one for a small one, a report per partner beside it, and a document per subject for a large one.
 *  `alone`: one AI with its agents, which has no report to wait for. */
function documents(F, level, others, alone) {
  const each = others.map((m) => [fileName(m.name) || F.ai, line(m.name) || F.other]), reports = each.map(([f, n]) => [`RETOUR-${f}.md`, F.back(n)]);
  if (alone && level !== 'advanced') return [F.docs.simple, `- MISSION.md${F.colon}${F.crew.mission}`];
  const list = level === 'simple' ? [['MISSION.md', F.mission]] : level === 'standard' ? [['MISSION.md', F.shared], ...reports]
    : [['REGLES.md', F.rules], ['TASKS.md', F.tasks], ['LOCKS.json', F.locks], ...each.flatMap(([f, n], i) => [[`MISSION-${f}.md`, F.brief(n)], reports[i]]), ['BILAN.md', F.report]];
  return [F.docs[level], ...list.map(([n, what]) => `- ${n}${F.colon}${what}`), ...(level === 'advanced' ? [`- ${F.extra}`] : [])];
}

/** What the folder already has, for the message: what is there and what is to be made, where each thing is, and nothing of what is written
 *  in it. With files of their own, or a mission that goes on, the owner has already said where the work is followed. */
function already(F, draft, path, going) {
  const A = F.again, seen = draft.seen;
  if (!seen) return [];
  const mine = new Set(draft.reuse?.kind === 'files' ? draft.files.map((f) => f.toLowerCase()) : []);
  const docs = (going ? seen.places.filter((p) => p.sub === going.sub) : []).map((p) => `- ${p.sub ? join(path, line(p.sub)) : path}${F.colon}${p.files.map(line).join(', ')}`);
  const rules = seen.rules.filter((r) => !mine.has(join(seen.folder ?? '', r.path).toLowerCase())).map((r) => `- ${line(r.path)} (${r.ai || A.several})`);
  const s = draft.reuse && draft.reuse.kind !== 'fresh' ? null : standing(draft);
  const found = s ? listed(F, [s.who && A.parts.team, s.rules && A.parts.rules, s.follow && A.parts.follow].filter(Boolean)) : '';
  const state = s ? A.state({ blank: s.blank, follow: s.follow, found }) : [];
  if (!docs.length && !rules.length && !state.length) return [];
  return ['', A.title, ...state, ...(docs.length ? [A.docs, ...docs] : []), ...(rules.length ? [A.rules, ...rules] : [])];
}

/** The document each partner reads in a mission that goes on: its own when there is one, or else the common one. */
function docIn(files, name) {
  const mine = `MISSION-${fileName(name)}.md`;
  return files.includes(mine) ? { doc: mine, own: true } : { doc: ['MISSION.md', 'TASKS.md'].find((n) => files.includes(n)) ?? files[0] ?? 'MISSION.md', own: false };
}

/** The whole first message. `id`: the identifier the app gave, `project`: its project in the settings; `root`: the folder of the
 *  central follow-up, when one is set up; `lang`: the language of the app. A missing field shows as such. */
export function composeStart(draft, { ownerName = '', root = '', lang = 'en', id = '', project = '' } = {}) {
  const F = frameOf(lang).START, kind = draft.reuse?.kind;
  const lead = draft.team.find((m) => m.id === draft.lead) ?? draft.team[0], others = draft.team.filter((m) => m !== lead);
  const nameOf = (m) => line(m.name) || F.other, level = levelOf(draft), path = cleanPath(draft.path) || F.todo;
  const going = kind === 'mission' ? draft.reuse.mission : null, files = kind === 'files' ? draft.files.map(line) : null, dirs = files ? dirsOf(draft).map(line) : [];
  // The coordination folder itself may have been given as the folder of the project: the one of the settings can have any name.
  const flat = (p) => p.replaceAll('/', '\\').toLowerCase(), here = baseName(path).toLowerCase() === 'ai-coordination' || (!!cleanPath(root) && flat(cleanPath(root)) === flat(path));
  const own = here ? path : join(path, 'AI-Coordination'), called = line(id) || line(going?.id) || F.id;
  const folder = going ? (going.sub ? join(path, line(going.sub)) : path) : join(own, called);
  const central = files ? '' : cleanPath(root), owner = line(ownerName);
  const mates = new Map(draft.team.map((m) => [m, chosenOf(draft, m)])), hands = mates.get(lead), alone = !others.length && hands.length > 0;
  const by = (m, a) => `${nameOf(m)} (${line(a.name)})`, worker = hands.find((a) => !a.leads) ?? hands[0];
  const bullets = (list) => list.map((x) => `- ${x}`), block = (title, text) => (clean(text) ? ['', title, clean(text)] : []);
  const args = { own, folder, level, id: called, named: !!line(going?.id), project: line(project), lead: nameOf(lead), central: central && join(central, 'TASKS.md'),
    alone, many: (files?.length ?? 0) > 1 || dirs.length > 0, whole: dirs.length > 0, md: dirs.length > 0 || !!files?.some((f) => /\.(md|markdown|mdc)$/i.test(f)), partner: others.length ? nameOf(others[0]) : worker ? by(lead, worker) : nameOf(lead) };
  const there = going ? draft.seen?.places.find((p) => p.sub === going.sub)?.files ?? [] : [];
  /** What the lead passes on to a partner: one sentence, and where to read. */
  const pass = (m) => {
    // In a whole folder, only the orchestrator knows which file it wrote the instructions in.
    if (files) return [F.shortIn(nameOf(m), called), ...(dirs.length ? [F.mine.which] : files)];
    if (going) { const d = docIn(there, m.name); return [d.own ? F.short : F.shortIn(nameOf(m)), join(folder, d.doc)]; }
    return level === 'advanced' ? [F.short, join(folder, `MISSION-${fileName(m.name) || F.ai}.md`)] : [F.shortIn(nameOf(m)), join(folder, 'MISSION.md')];
  };
  // A project that goes on may have no request yet: the orchestrator then says where it stands and waits. In a conversation of its
  // own it already knows the project, so the message only says what working with the others takes.
  const on = isGoing(draft), more = !!talkOf(draft)?.id, wait = on && !clean(draft.what);
  const asked = clean(draft.what) || (wait ? F.go.ask : going ? F.again.request(line(going.id)) : F.todo);
  const long = going ? F.again.goOn : files ? F.mine.steps : F.steps, short = going ? F.go.goOn : files ? F.go.mine : F.go.steps;
  const steps = [...(wait ? [F.go.wait] : []), ...(more ? short : long)(args)];
  const reports = alone ? F.reportIn.alone : files || (!going && level === 'simple') ? F.reportIn.shared : going ? F.reportIn.either : F.reportIn.own;
  const workers = hands.filter((a) => !a.leads);
  const [owner1, first] = [...mates].flatMap(([m, list]) => list.filter((a) => !a.leads || list.length === 1).map((a) => [m, a]))[0] ?? [];
  const crew = first ? ['', F.crew.title, ...bullets(F.crew.lines({ role: hands.filter((a) => a.leads).map((a) => line(a.name)).join(', '), example: by(owner1, first), partners: others.some((m) => mates.get(m).length) }))] : [];
  return [
    more ? F.go.you(nameOf(lead)) : F.you(nameOf(lead)),
    '', F.project, line(draft.name) || F.todo, ...(more ? [] : [path, ...(on ? [F.go.old] : [])]),
    '', `${F.request}${owner ? ` (${owner})` : ''}`, asked,
    ...(files ? ['', F.mine.title, draft.only ? F.mine.only : dirs.length ? F.mine.moreIn : F.mine.more, ...bullets([...files, ...dirs.map(F.mine.whole)])] : []),
    ...(more ? [] : already(F, draft, path, going)),
    '', F.team, ...[lead, ...others].flatMap((m) => [`- ${nameOf(m)}${F.colon}${m === lead ? `${F.lead}${line(m.role) ? `, ${line(m.role)}` : ''}` : line(m.role) || F.free}`, ...crewLines(F, mates.get(m))]),
    ...crew,
    ...block(F.notes, draft.notes), ...block(F.limits, draft.limits), ...block(F.checks, draft.checks),
    '', `${F.level}${F.colon}${F.levels[level][0]}`, F.levels[level][1], ...(files ? [] : going ? [draft.only ? F.again.only : F.again.keep] : documents(F, level, others, alone)),
    '', F.before, ...steps.map((s, i) => `${i + 1}. ${s}`),
    ...others.map((m) => pass(m).map((l) => `   ${l}`).join('\n')),
    // With no other AI, there is no message to carry from one to the other.
    '', F.during, ...bullets([F.duringLines[0], reports, ...(alone || more ? [F.duringLines[2]] : F.duringLines.slice(1))]), '', F.safety, ...bullets(F.safetyLines), '', F.end, ...bullets(F.endLines),
    ...(central ? ['', F.full(join(central, 'BINOME.md'))] : []),
    // The team comes last, on purpose: it is what the AI has read most recently when it starts.
    ...(more ? [] : ['', F.start, F.you(nameOf(lead)), ...(others.length ? [F.withWhom(listed(F, others.map(nameOf)))] : []), ...(workers.length ? [F.crew[alone ? 'alone' : 'yours'](some(F, workers))] : [])]),
    ...(wait ? ['', F.go.first] : []),
  ].join('\n');
}
