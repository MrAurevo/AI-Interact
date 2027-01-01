// The message for the orchestrator when a mission is finished and the same team takes the next one: short, for a conversation that
// already knows the project. Pure (no DOM), tested by tests/js/coordination-next.test.mjs. What a card holds may come from files: each
// field stays on one line, and nothing of a private project's name or folders is in the message.
import { frameOf } from './frame-en.js';
import { line } from './start.js';

/** One word of letters, digits and dashes. A mission also has a number (`VIDEOS-02`, `atlas-005`): without one it could be a sentence. */
const NAME = /^(?=.{1,60}$)[\p{L}\p{N}]+([._-][\p{L}\p{N}]+)*( [A-Z])?$/u;
const nameOf = (s) => (NAME.test(line(s)) ? line(s) : '');
const idOf = (s) => (/\p{N}/u.test(nameOf(s)) ? nameOf(s) : '');
/** What comes from a file and is read as a name, never as something asked. */
const quoted = (s) => s && `“${s}”`;
/** One line, cut, without what would close a quotation or an attribute. Cleaned again: a cut may leave half a sign. */
const short = (s, n) => line(line(String(s ?? '').replace(/["“”«»<>]/g, "'")).slice(0, n));

/** A role that only says again who leads, in either language, alone or before the rest of the role. */
const LEADS = /^(?:orchestrat(?:eur|rice|or|ion)|lead|pilote?)(?:\.?$|\s*[,;:/+&]\s*|\s+[-–—]\s+|\s+(?:et|and)\s+)/iu;

export function nextMessage(card, lang = 'en') {
  const S = frameOf(lang).START, N = S.next, hidden = !!card.private;
  const members = (card.members ?? []).filter((m) => short(m?.name, 40));
  const lead = members.find((m) => m.lead) ?? members[0], name = lead ? short(lead.name, 40) : S.ai;
  const title = hidden ? '' : short(card.title, 90), next = idOf(card.next), folder = hidden ? '' : line(card.folder ?? '');
  // Of a private project, only who takes part: a role or an agent may be named after it.
  const row = (m) => {
    const said = hidden ? '' : short(m.role, 120), role = m === lead ? said.replace(LEADS, '') : said, agents = hidden ? [] : (m.agents ?? []).map((a) => short(a?.name, 60)).filter(Boolean);
    const part = [m === lead ? S.lead : '', quoted(role)].filter(Boolean).join(', ');
    return `- ${short(m.name, 40)}${part ? `${S.colon}${part}` : ''}${agents.length ? ` (${N.agents(agents.map(quoted).join(', '))})` : ''}`;
  };
  const mark = S.mark({ id: next || S.id, project: hidden ? '' : nameOf(card.project), lead: name });
  const steps = [N.ask, N.team, N.same, N.kept(folder), `${N.mark}\n   ${mark}\n   ${S.states}`, N.git, ...(members.length > 1 ? [N.blocks] : [])];
  return [
    N.you(name),
    `${N.done(idOf(card.id), quoted(title))} ${N.prepare(next)}`,
    ...(members.length ? ['', S.team, ...[lead, ...members.filter((m) => m !== lead)].map(row)] : []),
    '', S.before, ...steps.map((s, i) => `${i + 1}. ${s}`),
    '', S.safety, ...S.safetyLines.map((x) => `- ${x}`),
  ].join('\n');
}
