// A team found at work (`snap.teams`): what its line and its card need. Nothing was asked from the AIs and no document tells it: the
// names come from their apps, the steps from the list each one keeps for the request it is on. Pure (no DOM), tested by
// tests/js/coordination-live.test.mjs. Without a list of steps there is no percentage: none is ever supposed.
import { KNOWN_AIS, line } from './start.js';

/** Lines shown at once above the board: the others are counted. */
export const LINES = 3;
export const TALKS = 5;             // conversations listed before "and n more"
/** Members shown on a card: the others are counted. */
export const MATES = 12;
export const LIVE_TABS = ['prompts', 'team'];
/** Why a choice about a team was not kept: the codes of its commands. */
export const NOT_KEPT = ['gone', 'full', 'refused', 'not_saved'];
/** Its states, in the words of the other cards. At rest is not waiting: nothing says that something is expected. */
const STATE = { doing: 'doing', decision: 'decision', done: 'delivered', rest: 'rest' };
const stateOf = (s) => (Object.hasOwn(STATE, s) ? STATE[s] : 'unknown');
const count = (n) => (Number.isInteger(n) && n > 0 ? n : 0);

/** The engine gives the key of an AI (`claude`), shown by its name; one that is not known is shown as it came. */
const aiOf = (m) => { const key = line(m.ai); return KNOWN_AIS.find((k) => k.toLowerCase() === key.toLowerCase()) ?? key; };
function mateOf(m, lead, hidden, how) {
  // `given`: the name the engine has for it. Of a private project, it only has the ones the owner gave.
  const total = count(m.total), given = hidden ? '' : line(m.name);
  return { key: m.key, ai: aiOf(m), name: given || aiOf(m) || '?', given, role: null, lead, reviewer: false, agents: [], state: stateOf(m.state), from: 'live', done: Math.min(count(m.done), total), total, lastMs: m.lastMs || null,
    // A sub-agent lives inside the conversation that leads: nothing can be sent to it, so it cannot lead.
    sub: !lead && (m.sub ?? how === 'agents'), archived: m.archived === true,
    mission: null, report: null, resume: null, replaces: null, reportState: null, reportMs: null, rev: null, note: null };
}

/** The teams to propose, in the order of the engine. */
export const proposed = (snap) => (snap?.teams ?? []).filter((t) => !t.followed);
export const sizeOf = (team) => 1 + (team.agents ?? []).length;

/** The card of a team that is followed. The bar is the steps of the one who leads, and it is full only once they are all done. */
export function ofTeam(team, snap) {
  const p = (snap?.config?.projects ?? []).find((x) => x.id === team.project) ?? null, hidden = !!team.private || !!p?.private;
  // Made private since the last reading: what the engine still said of it is not shown.
  const late = hidden && !team.private;
  const members = [mateOf(team.lead, true, late, team.how), ...(team.agents ?? []).map((m) => mateOf(m, false, late, team.how))], [{ done, total }] = members;
  return {
    key: `t:${team.key}`, docs: null, id: '', project: p?.id ?? null, private: hidden, projectName: hidden ? null : p?.label ?? team.projectName ?? null, title: hidden ? null : team.title || null, level: null, state: stateOf(team.state), updatedMs: team.updatedMs || null,
    members, lots: [], progress: total ? { done, total, percent: Math.floor((100 * done) / total), weighted: false } : null, toClose: false, toCheck: 0, files: [], folder: null, mission: null, own: false, made: null, after: null,
    live: { key: team.key, how: team.how, team: { ...team, private: hidden, projectName: hidden ? null : p?.label ?? team.projectName ?? null }, others: (team.others ?? []).map((m) => mateOf(m, false, late)) },
  };
}
export const liveCards = (snap) => (snap?.teams ?? []).filter((t) => t.followed).map((t) => ofTeam(t, snap));

/** The conversation of a card, as the engine found it: `{ card, talk, others, chosen, likely }`, `talk` null when it is not sure. `likely`:
 *  something ties the first of the others to the card. Null when the engine says nothing of it. The names of a private project are left out.
 *  It says nothing of a team: its conversation is the one who leads, and another is picked by changing who leads. */
export function talkFor(c, snap) {
  const e = (snap?.talks ?? []).find((x) => x.card === c.key || (c.docs && x.card === c.docs)) ?? (c.made ? (snap?.talks ?? []).find((x) => x.card === `c:${c.made.key}`) : null);
  const mate = (m) => mateOf(m, false, c.private, null);
  if (e) return { card: e.card, talk: e.talk ? mate(e.talk) : null, others: (e.others ?? []).map(mate), chosen: e.chosen === true, likely: e.likely === true };
  return c.live ? { card: c.key, talk: c.members[0], others: [], chosen: false, likely: false } : null;
}

/** The engine has at least one conversation for this card. */
export const hasTalk = (c, snap) => { const e = talkFor(c, snap); return !!e && (!!e.talk || e.others.length > 0); };

/** The members drawn on a card: the one who leads, then those at work or that wait, when they are too many. */
export function shownMates(members) {
  if (members.length <= MATES) return members;
  const [lead, ...rest] = members, busy = (m) => m.state === 'doing' || m.state === 'decision';
  return [lead, ...rest.filter(busy), ...rest.filter((m) => !busy(m))].slice(0, MATES);
}
