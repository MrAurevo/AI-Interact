// The agents people already have, in their files (`.claude/agents`, `AGENTS.md`...), as the app finds them: each goes under the AI it
// belongs to, and never is one more AI to add. Pure (no DOM, no import), tested by tests/js/coordination-crew.test.mjs.
// `crew`: `{ ais: [{ name, role, lead }], agents: [{ id, name, about, ai, from, scope, on, leads }], more }`, from `look_for_coordination`.

/** Agents one AI can be given: the same number as in the app (`made.rs`). */
export const MAX_AGENTS = 40;
export const NONE = { ais: [], agents: [], more: false };

const words = (s) => String(s ?? '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
/** The same agent, however its name is typed: `Code Reviewer`, `code-reviewer`, `agent code_reviewer`. Like `agents::key` in the app. */
export function keyOf(name) {
  const w = words(name);
  return (w.length > 1 && ['agent', 'subagent'].includes(w[0]) ? w.slice(1) : w).join('-');
}

/** Is this row of the form the AI `ai`? "Claude 2" is a Claude. */
export function isAi(m, ai) {
  const n = words(m?.base || m?.name).join(' '), a = words(ai).join(' ');
  return !!a && (n === a || n.startsWith(`${a} `));
}
export const leadOf = (draft) => draft.team.find((m) => m.id === draft.lead) ?? draft.team[0];

/** The row an agent goes under: its AI, the one that leads when there are several of them or when nothing says whose it is. */
export function ownerOf(draft, agent) {
  const lead = leadOf(draft);
  return !agent.ai || isAi(lead, agent.ai) ? lead : draft.team.find((m) => isAi(m, agent.ai)) ?? null;
}
export const isOn = (draft, agent) => (Object.hasOwn(draft.picked, agent.id) ? draft.picked[agent.id] : agent.on);

/** The agents found for a row, and the ones of them that take part. */
export const agentsOf = (draft, m) => (draft.crew?.agents ?? []).filter((a) => ownerOf(draft, a) === m);
export const chosenOf = (draft, m) => agentsOf(draft, m).filter((a) => isOn(draft, a)).slice(0, MAX_AGENTS);

/** Ticks agents, or takes their tick off. False when one AI cannot have as many. */
export function pickAgents(draft, agents, on) {
  let room = true;
  for (const a of agents) {
    const m = ownerOf(draft, a);
    if (on && !isOn(draft, a) && m && chosenOf(draft, m).length >= MAX_AGENTS) { room = false; continue; }
    draft.picked[a.id] = on;
  }
  return room;
}

/** The AIs that have agents here without being in the team, with how many: `[[name, n]]`. Those of every project do not count. */
export function absent(draft) {
  const n = new Map();
  for (const a of draft.crew?.agents ?? []) if (a.scope !== 'user' && !ownerOf(draft, a)) n.set(a.ai, (n.get(a.ai) ?? 0) + 1);
  return [...n];
}

/** Is a way of working with several AIs already there, or is it still to be made? It has three parts: who takes part, the rules they read
 *  and where the work is followed. `{ kind, team, n, who, rules, follow, blank }` with `kind` one of there | part | new, `team` the AIs
 *  found (`[{ name, lead }]`), `n` their agents, `who` when there is one or the other, and `blank` for a folder with nothing in it. Null
 *  when no folder was looked at. A tile keeps what was seen when it was created (`seen.state`, create.js). */
export function standing(draft) {
  const seen = draft.seen;
  if (!seen || seen.state !== undefined) return seen?.state ?? null;
  const crew = draft.crew ?? NONE, n = crew.agents.filter((a) => a.scope !== 'user' && a.on).length;
  // Without a word on the team anywhere else, the documents of a mission still say who was in it.
  const team = (crew.ais.length ? crew.ais : seen.missions.find((m) => m.members?.length)?.members ?? []).map((a) => ({ name: a.name, lead: !!a.lead }));
  const rules = seen.rules.length > 0, follow = seen.places.length > 0 || seen.missions.length > 0, who = team.length > 0 || n > 0;
  const kind = who && follow ? 'there' : who || rules || follow ? 'part' : 'new';
  return { kind, team, n, who, rules, follow, blank: kind === 'new' && !!seen.blank };
}

const folderOf = (from) => from.replace(/[\\/][^\\/]*$/, '');
/** Where agents were found, in short: the folder they share, or the text that speaks of several. */
export function placesOf(agents) {
  const n = new Map();
  for (const a of agents) n.set(a.from, (n.get(a.from) ?? 0) + 1);
  return [...new Set(agents.map((a) => (n.get(a.from) > 1 ? a.from : folderOf(a.from))))];
}
/** The folders outside of the project that the names of these files would show. */
export const foldersOf = (agents) => [...new Set(agents.map((a) => a.from).filter((f) => /^([a-z]:)?[\\/]/i.test(f)).map(folderOf))];
