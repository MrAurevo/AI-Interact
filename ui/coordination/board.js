// The board: one card per coordination, its team, what the documents say of the progress, and the messages to copy. A coordination
// created here has its card at once, with the whole message for the orchestrator: that one is written from the form kept by the app.
// A message goes to the clipboard on the owner's click only, nothing is sent and no document is changed. The same click can open the
// conversation the message is for, in the app of its AI: the owner still sends it. Two windows act on the folder,
// on the owner's click too (care-dialog.js): a new takeover document, and the Recycle Bin once the mission is closed.
import { FACES, mountFace } from '../faces/catalog.js';
import { FILTERS, LEVELS, STATES, TONE, aisOf, asSaid, cardsOf, commonDocs, doersOf, everyCard, figures, hasForm, heirOf, historyOf, idOf, isDue, kindOf, messagesOf, outsideFor, own as ownOrBefore, pick, presenceOf, shielded } from './board-model.js';
import { LISTS, alertsOf, cardOf, countAlerts, inList, sentenceOf } from './alerts-model.js';
import { openDoc, openOutside } from './doc-dialog.js';
import { openResume, openTidy } from './care-dialog.js';
import { canResume, closeMessage, closingOf } from './resume.js';
import { fromKept, promptOf } from './create.js';
import { createLivePart } from './live-part.js';
import { LIVE_TABS, hasTalk, shownMates } from './live-model.js';
import { nextMessage } from './next.js';
import { talkOf } from './start.js';
import { createTalkPart } from './talk-part.js';
import { h, icon } from './dom.js';
import { visibleAlerts } from './model.js';

const FACE = { claude: 'blob', codex: 'robot', gemini: 'ghost', muse: 'cat' };
const TABS = ['messages', 'lots', 'docs', 'history', 'closing'];
/** Why a conversation did not open: the codes of `open_coordination_talk`. */
const NOT_OPEN = ['private', 'gone', 'no_app', 'not_in_app', 'missing', 'failed'];
/** Why a choice on a finished mission was not kept: the codes of `settle_coordination`. */
const NOT_SETTLED = ['gone', 'not_finished', 'not_saved'];
const PAGE = 30;                 // cards drawn at once: a long list stays quick
const CREW = 12;                 // agents shown under an AI on a card, the others are counted
/** A role that only says again that this AI is the orchestrator. */
const SAYS_LEAD = /^(?:lead|pilote?|(?:orchestrat|coordinat)(?:or|eur|rice))$/i;
const portraits = new Map();

/** A still picture of a face: dozens of moving ones would keep the processor busy for nothing. */
function portrait(name) {
  const key = FACE[kindOf(name)];
  const box = h('span', { cls: 'cb-pic', attrs: { 'aria-hidden': 'true' } });
  if (!key || !Object.hasOwn(FACES, key)) { box.textContent = [...String(name).trim()][0]?.toUpperCase() ?? '?'; return box; }
  if (!portraits.has(key)) {
    const host = document.createElement('div'), f = mountFace(host, key), c = host.querySelector('canvas');
    portraits.set(key, c ? c.toDataURL() : ''); f.dispose();
  }
  if (portraits.get(key)) box.append(h('img', { attrs: { src: portraits.get(key), alt: '' } }));
  return box;
}

export async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch (_) { return false; }
}

/** `v`: what the view lends (texts, dates, dialogs). `screen()` gives the nodes, `sig()` what they depend on beside the snapshot. */
export function createBoard(v) {
  const { t, btn, api, toast } = v;
  const tb = (k, vars) => t(`coord.b.${k}`, vars);
  const filter = { state: 'open', project: '', ai: '', level: '' };
  let sel = null, tab = 'messages', shown = PAGE, picked = false, dialog = null, cards = [];
  let listing = null;              // the alerts in place of the cards: 'todo' | 'seen' | 'info'
  let want = null, selMade = null; // the coordination to select once its card is known, and the one behind the selected card
  let asking = null;               // the one the owner is asked about before it is taken off the list

  let opening = null;              // the tile whose conversation is being opened: a second click does nothing
  let opened = null;               // what came of the last one, `{ key, talk, text, after, bad, command }`: it stays until the next. `after`: once it is out of the archived ones

  const archived = new Map();      // the conversations of the tiles, `key:id` -> archived in the Claude app or not
  const looked = new Map();        // the ones asked about since the card was selected, `key:id` -> `{ key, n }`: see `lookAgain`
  let asks = 0;                    // the number of the last question: an older answer that comes late is not kept

  let settling = null;             // the finished mission whose choice is being kept
  let front = null;                // the card whose detail is shown
  let last = null;                 // the card that was selected: the mission that follows takes its place, selection included

  let within = null;               // the mission that is a line in the selected card, when its detail is the one shown
  let known = new Set();           // the cards of the last drawing: the one of a mission file that just appeared takes the place of its team

  const redraw = () => v.redraw();
  const nameOf = (c) => (c.private ? t('coord.privateProject') : c.projectName || tb('noProject'));
  /** At rest is said of a team found at work only: no document has that word. */
  const stateText = (s) => (s === 'rest' ? t('coord.tm.rest') : tb(`st.${STATES.includes(s) ? s : 'unknown'}`));
  const stateChip = (s) => h('span', { cls: `cb-st${TONE[s] ? ` is-${TONE[s]}` : ''}`, text: stateText(s) });
  const when = (ms) => (ms ? tb('updated', { when: v.when(ms) }) : tb('noDate'));
  const setFilter = (change) => { Object.assign(filter, change); shown = PAGE; redraw(); };

  function select(key, name, list, value) {
    return h('select', { cls: 'cb-select', attrs: { 'aria-label': name }, dataset: { fk: `board-${key}` }, on: { change: (e) => setFilter({ [key]: e.target.value }) } },
      list.map(([id, text]) => h('option', { text, attrs: { value: id, selected: id === value } })));
  }
  function filters() {
    const projects = (v.snap().config?.projects ?? []).filter((p) => cards.some((c) => c.project === p.id));
    const list = [['', t('coord.allProjects')], ...projects.map((p) => [p.id, p.private ? t('coord.privateProject') : p.label])];
    if (cards.some((c) => !c.project)) list.push(['?', tb('untracked')]);
    return h('div', { cls: 'cb-bfilters', attrs: { role: 'group', 'aria-label': tb('filters') } },
      select('state', tb('byState'), FILTERS.map((k) => [k, tb(`flt.${k}`)]), filter.state), select('project', t('coord.project'), list, filter.project),
      select('ai', tb('byAi'), [['', tb('allAis')], ...aisOf(cards)], filter.ai), select('level', tb('byLevel'), [['', tb('allLevels')], ...LEVELS.map((l) => [l, tb(`lv.${l}`)])], filter.level));
  }

  function strip() {
    const f = figures(cards), files = visibleAlerts(v.snap().changes, v.seen()).length;
    const item = (key, n, on, cls = '', pressed = null) => h('button', { cls: `cb-kpi${n && cls ? ` ${cls}` : ''}`, attrs: { type: 'button', 'aria-pressed': on ? pressed === null ? null : String(pressed) : String(!listing && filter.state === key) }, dataset: { fk: `bkpi-${key}` },
      on: { click: on ?? (() => { listing = null; setFilter({ state: key, project: '', ai: '', level: '' }); }) } }, h('b', { text: String(n) }), h('span', { text: tb(`kpi.${key}`, { n }) }));
    return h('div', { cls: 'cb-strip', attrs: { role: 'group', 'aria-label': t('coord.stripLabel') } },
      item('decision', f.decision, null, 'is-owner'), item('reports', f.reports), item('blocked', f.blocked, null, 'is-bad'), v.snap().alerts ? item('alerts', countAlerts(v.snap()).todo, () => { listing = listing ? null : 'todo'; redraw(); }, 'is-warn', listing !== null) : item('check', f.check, null, 'is-warn'), item('open', f.open),
      files ? item('files', files, v.showFiles, 'is-warn') : null);
  }

  /** What the owner has to know about the places read: a folder that would leave with the project comes first. */
  function notes() {
    const s = v.snap(), out = [], name = (id) => (id ? v.projectLabel(id) : tb('root'));
    for (const p of s.places ?? []) {
      if (p.exposed) out.push(['warn', tb('exposed', { name: name(p.project) })]);
      if (p.state === 'refused' || p.state === 'missing') out.push(['warn', tb(`place.${p.state}`, { name: name(p.project) })]);
      if (p.more) out.push(['warn', tb('tooMany', { name: name(p.project) })]);
    }
    return out.length ? h('div', { cls: 'cb-banner is-warn', attrs: { role: 'status' } }, icon('warn'), h('ul', {}, out.map(([, text]) => h('li', { text })))) : null;
  }

  function progressText(c) {
    if (c.progress) return `${c.progress.percent} %`;
    if (c.live) return '';
    return c.closed || c.settled || c.state === 'ready' ? '' : tb(c.state === 'doing' || c.state === 'accepted' ? 'running' : 'noProgress');
  }
  function flags(c) {
    const out = [];
    if (c.after && !(c.before ?? []).some((x) => x.id === c.after)) out.push(['', followsText(c)]);
    if (c.waits && c.state !== 'decision') out.push(['own', tb('flag.decision')]);
    if (c.stuck && c.state !== 'blocked') out.push(['bad', tb('flag.blocked')]);
    if (!c.closed && c.toCheck) out.push(['', tb('flag.reports', { n: c.toCheck })]);
    if (c.toClose && !c.closed && !c.settled) out.push(['warn', tb('flag.toClose')]);
    if (c.state === 'unknown') out.push(['warn', tb('flag.unknown')]);
    if (c.files.some((f) => !['ok', 'more', 'empty'].includes(f.state))) out.push(['warn', tb('flag.unread')]);
    if (!c.project && !c.live) out.push(['', tb('untracked')]);
    return out.length ? h('span', { cls: 'cb-flags' }, out.map(([k, text]) => h('span', { cls: k ? `is-${k}` : '', text }))) : null;
  }
  /** The agents of an AI, in short under its line: with what each one has done of its tasks, once the documents say it. */
  function crew(c, m) {
    const all = m.agents ?? [], busy = (a) => a.state !== 'none';
    if (!all.length) return null;
    const list = all.length > CREW ? [...all.filter(busy), ...all.filter((a) => !busy(a))].slice(0, CREW) : all;
    return h('span', { cls: 'cb-crew' }, list.map((a) => h('span', { cls: `cb-hand${TONE[a.state] ? ` is-${TONE[a.state]}` : ''}`, attrs: { title: [busy(a) && c.state !== 'ready' ? tb(`st.${STATES.includes(a.state) ? a.state : 'unknown'}`) : null, a.about].filter(Boolean).join('\n') || null } }, a.name, a.total ? h('small', { text: ` ${a.done}/${a.total}` }) : null)),
      all.length > list.length ? h('span', { cls: 'cb-hand is-more', text: tb('moreAgents', { n: all.length - list.length }), attrs: { title: all.filter((a) => !list.includes(a)).map((a) => a.name).join(', ') } }) : null);
  }
  const followsText = (c) => t('coord.n.after', { id: idOf({ ...c, id: c.after }) });
  /** What the owner says of a finished mission. Nothing is written in the project, and each choice can be changed afterwards. */
  async function settle(c, choice, at) {
    if (settling) return;
    settling = c.key; redraw();
    const bad = await v.settle(c.key, choice);
    settling = null;
    if (bad) toast(t(`coord.n.fail.${NOT_SETTLED.includes(bad) ? bad : 'not_saved'}`), true);
    redraw();
    // Refused: the same button, to try again. Kept: the card, never the other choice, as Enter pressed twice would make it. On a narrow
    // screen the detail hides the list: the way back to it.
    for (const key of [...(bad ? [`${at}-${choice}-${c.key}`] : []), `card-${c.key}`, 'board-back', `card-${front}`, 'board-state']) if (document.activeElement === document.body) v.focus(key);
  }
  const settleButton = (c, choice, at, main = false) => btn(t(`coord.n.${choice}`), () => settle(c, choice, at), { cls: main ? 'is-go' : '', key: `${at}-${choice}-${c.key}`, attrs: { disabled: settling !== null, 'aria-busy': settling === c.key ? 'true' : null, title: t(`coord.n.${choice}Hint`) } });
  /** Under a card: the question of a finished mission, or the message of the one that waits. */
  function foot(c) {
    if (c.closed || !c.settled) return null;
    const ask = c.settled === 'ask', text = t(ask ? 'coord.n.done' : 'coord.n.waiting');
    return h('div', { cls: 'cb-cardfoot', attrs: { role: 'group', 'aria-label': `${nameOf(c)}, ${idOf(c)}` } }, h('span', { text }),
      h('div', { cls: 'cb-btnrow' }, ask ? settleButton(c, 'wait', 'card', true) : nextCopy(c, 'card', false), settleButton(c, 'close', 'card')));
  }
  /** A mission that is ending, in the card of the one that goes on with the same team: it opens its own detail. */
  function beforeLine(c, x) {
    const { done, total } = x.progress ?? {}, id = idOf(x), on = within === x.key && sel === c.key;
    return h('button', { cls: `cb-cardfoot cb-before${on ? ' is-on' : ''}`, attrs: { type: 'button', 'aria-pressed': String(on) }, dataset: { fk: `before-${x.key}` }, on: { click: () => choose(x.key) } },
      h('span', { text: total ? t('coord.tm.ending', { id, done, all: total }) : t('coord.tm.endingOnly', { id }) }), x.waits ? stateChip('decision') : null, x.stuck ? stateChip('blocked') : null, icon('on'));
  }
  function card(c, on) {
    const under = [...(c.before ?? []).map((x) => beforeLine(c, x)), foot(c)].filter(Boolean), body = cardBody(c, on);
    return under.length ? h('div', { cls: `cb-cardbox${on ? ' is-selected' : ''}${c.settled === 'ask' ? ' is-ask' : ''}${ownOrBefore(c, 'waits') ? ' is-owner' : ''}` }, body, under) : body;
  }
  function cardBody(c, on) {
    const pct = progressText(c), lots = c.progress?.total ? (c.live ? `${t('coord.tm.steps')} · ${c.progress.done}/${c.progress.total}` : tb('lots', { n: c.progress.done, all: c.progress.total })) : null;
    return h('button', { cls: `cb-card${ownOrBefore(c, 'waits') ? ' is-owner' : ''}${on ? ' is-selected' : ''}`, dataset: { fk: `card-${c.key}` },
      attrs: { type: 'button', 'aria-pressed': String(on), 'aria-label': [nameOf(c), c.title, stateText(c.state), pct, lots, c.after && followsText(c)].filter(Boolean).join(', ') }, on: { click: () => choose(c.key) } },
      h('span', { cls: 'cb-card-head' }, h('b', { text: nameOf(c) }), h('span', { cls: 'cb-muted cb-card-title', text: c.title ?? '' }), h('span', { cls: `cb-pct${c.progress ? '' : ' is-none'}`, text: pct })),
      c.progress ? h('span', { cls: 'cb-track' }, h('i', { attrs: { style: `width:${Math.max(0, Math.min(100, c.progress.percent))}%` } })) : null,
      h('span', { cls: 'cb-muted cb-card-sub' }, stateChip(c.state), c.live && !lots ? null : h('span', { text: [c.level && tb(`lv.${c.level}`), idOf(c), lots].filter(Boolean).join(' · ') }), h('span', { dataset: c.state === 'ready' ? {} : { when: c.updatedMs ?? '' }, text: c.state === 'ready' ? tb('toGive', { name: leadOf(c) }) : when(c.updatedMs) })),
      c.live ? mates(c) : c.members.length ? h('span', { cls: 'cb-team' }, c.members.flatMap((m) => [h('span', { cls: 'cb-mate' }, portrait(m.name), h('b', { text: m.name }),
        h('span', { cls: 'cb-muted', text: [m.lead && tb('lead'), m.role && !(m.lead && SAYS_LEAD.test(m.role.trim())) ? m.role : null].filter(Boolean).join(', ') }), c.state === 'ready' || c.state === 'next' || m.from === 'app' || m.state === 'ready' ? null : stateChip(m.state)), crew(c, m)])) : null,
      flags(c));
  }
  /** The members of a team found at work: each one has the name of its job, its AI, and its own steps when it has a list. */
  function mates(c) {
    const list = shownMates(c.members);
    return h('span', { cls: 'cb-team' }, list.map((m) => h('span', { cls: 'cb-mate is-live' }, portrait(m.ai || m.name), h('b', { text: m.name, attrs: { title: m.name } }), h('span', { cls: 'cb-muted', text: [m.ai, m.lead && tb('lead')].filter(Boolean).join(', ') }),
      h('span', { cls: 'cb-steps', text: m.total ? `${m.done}/${m.total}` : '' }), stateChip(m.state))), c.members.length > list.length ? h('span', { cls: 'cb-muted cb-matesmore', text: tb('moreAgents', { n: c.members.length - list.length }) }) : null);
  }
  // ---- alerts
  const doc = (c, name, opener) => { dialog = openDoc({ t, api, toast, card: c, name, opener, onClose: () => { dialog = null; } }); };
  function alertRow(a, inCard = null) {
    const c = inCard ?? cardOf(a, everyCard(cards)), s = sentenceOf(a, { name: v.person, state: (x) => tb(`st.${STATES.includes(x) ? x : 'unknown'}`) });
    const where = [c ? nameOf(c) : a.project ? v.projectLabel(a.project) : null, [a.mission, a.also].filter(Boolean).join(' + '), c?.title].filter(Boolean).join(' · ');
    const kind = a.info ? 'info' : a.sure ? 'sure' : 'maybe';
    return h('li', { cls: `cb-al is-${kind}` },
      h('div', { cls: 'cb-al-head' }, h('span', { cls: `cb-chip${kind === 'sure' ? ' is-warn' : ''}`, text: t(`coord.a.${kind}`) }), h('b', { text: t(s.key, s.vars) }), a.ms ? h('time', { cls: 'cb-muted', text: v.moment(a.ms) }) : null),
      inCard || !where ? null : h('span', { cls: 'cb-muted', text: where }),
      s.files.length ? h('span', { cls: 'cb-al-files' }, s.files.map((f) => h('code', { text: f })), a.more ? h('span', { cls: 'cb-muted', text: t('coord.a.more', { n: a.more }) }) : null) : null,
      h('span', { text: t(s.advice) }),
      h('div', { cls: 'cb-btnrow' }, c && !inCard ? btn(t('coord.a.open'), () => { listing = null; Object.assign(filter, { state: 'all', project: '', ai: '', level: '' }); choose(c.key); }, { key: `al-open-${a.id}` }) : null,
        c && a.doc && c.files.some((f) => f.name === a.doc) ? btn(a.doc, (e) => doc(c, a.doc, e.currentTarget), { ic: 'doc', key: `al-doc-${a.id}` }) : null,
        btn(t(a.seen ? 'coord.a.unsee' : 'coord.a.see'), () => v.mark([a.id], !a.seen), { ic: a.seen ? null : 'check', key: `al-see-${a.id}` })));
  }
  function alertsScreen() {
    const n = countAlerts(v.snap()), list = inList(v.snap(), listing);
    return h('section', { cls: 'cb-scroll cb-als', dataset: { scroll: `alerts-${listing}` }, attrs: { 'aria-label': t('coord.a.title') } },
      h('div', { cls: 'cb-btnrow' }, btn(t('coord.a.back'), () => { listing = null; redraw(); v.focus('bkpi-alerts'); }, { ic: 'back', key: 'al-back' }),
        h('div', { cls: 'cb-btnrow', attrs: { role: 'tablist' } }, LISTS.map((l) => btn(`${t(`coord.a.list.${l}`)} (${n[l]})`, () => { listing = l; shown = PAGE; redraw(); }, { cls: l === listing ? 'is-on' : '', key: `al-tab-${l}`, attrs: { role: 'tab', 'aria-selected': String(l === listing) } }))),
        h('span', { cls: 'cb-grow' }), list.length > 1 && listing !== 'seen' ? btn(t('coord.a.seeAll'), () => v.mark(list.map((a) => a.id), true), { ic: 'check', key: 'al-all' }) : null),
      h('p', { cls: 'cb-hint', text: t(list.length ? `coord.a.hint.${listing}` : 'coord.a.none') }),
      list.length ? h('ul', { cls: 'cb-allist' }, list.slice(0, shown).map((a) => alertRow(a))) : null,
      list.length > shown ? btn(tb('more', { n: list.length - shown }), () => { shown += PAGE; redraw(); }, { key: 'al-more' }) : null);
  }
  function choose(key) {
    looked.clear();
    sel = key; within = null; picked = true; tab = 'messages'; asking = null; redraw();
    if (v.narrow()) v.focus(within ? 'before-back' : 'board-back');
  }

  // ---- detail
  async function copy(text) { toast(tb((await copyText(text)) ? 'copied' : 'copyFail')); }
  /** A private project keeps its folder off the screen: the message copied still holds it, the note says so. */
  const mask = (c, text) => shielded(c, text, (v.snap().config?.projects ?? []).find((p) => p.id === c.project)?.label);
  const shownText = (c, m) => mask(c, m.text);
  const leadOf = (c) => c.members.find((m) => m.lead)?.name ?? tb('theLead');

  // ---- a coordination created here
  /** An archived conversation opens with no place to write in: that is said before it is opened. Asked once for each look at its tile. */
  function isArchived(c, talk) {
    const at = `${c.made.key}:${talk.id}`;
    if (talk.ai !== 'Claude' || !talk.id || c.private) return false;
    if (!looked.has(at) && !c.folded) askArchived(at, c.made.key);
    return archived.get(at) === true;
  }
  function askArchived(at, key) {
    const n = ++asks;
    looked.set(at, { key, n });
    api.talkArchived(key).then((yes) => {
      if (looked.get(at)?.n !== n || (archived.get(at) === true) === yes) return;
      archived.set(at, yes);
      // What was said when it was opened no longer holds.
      if (!yes && opened?.key === key && opened.after) opened = { ...opened, text: opened.after, after: null };
      redraw();
    }, () => {});
  }
  /** A tile that folds: its conversation is looked at when it opens, and no more once it is closed. Each look reads all the files of Claude. */
  function unfold(c, open) {
    const talk = talkOf(fromKept(c.made.draft));
    if (talk && open) isArchived({ ...c, folded: false }, talk); else if (talk) looked.delete(`${c.made.key}:${talk.id}`);
  }
  /** Copies the message, then opens the conversation it is for. Copied first: once the other app is in front, this one may not write there. */
  async function openFor(c, talk, text) {
    const key = c.made.key;
    if (opening) return;
    opening = key; opened = null; redraw();
    const copied = await copyText(text);
    let said, after = null, bad = null, command = null;
    try {
      const got = await api.openTalk(key, { ai: talk.ai, id: talk.id, text: talk.id ? '' : text });
      archived.set(`${key}:${talk.id}`, got.archived === true); looked.set(`${key}:${talk.id}`, { key, n: ++asks });
      const how = got.filled ? 'openedFilled' : got.archived ? 'openedArchived' : talk.id ? 'openedTalk' : 'openedPaste';
      said = copied ? tb(how) : tb('copyFail') + (got.archived ? ` ${tb('unarchive')}` : '');
      if (got.archived) after = tb(copied ? 'openedTalk' : 'copyFail');
    } catch (e) { bad = NOT_OPEN.includes(String(e)) ? String(e) : 'failed'; said = tb(`openFail.${bad}`) + (copied ? '' : ` ${tb('copyFail')}`); }
    // The app could not show the conversation: its terminal still can, with the line the backend gives. '' when the program is not there.
    if (talk.id && ['not_in_app', 'no_app'].includes(bad)) { try { command = (await api.talkCommand(key, { ai: talk.ai, id: talk.id })).command || ''; } catch (_) { command = ''; } }
    opening = null;
    opened = { key, talk: `${talk.ai}:${talk.id}`, text: said, after, bad, command };
    redraw(); toast(said, !!bad);
    if (document.activeElement === document.body) v.focus(`talk-${key}`);
  }
  /** The conversation is no longer there: the way out stands right under those words, and only there, even once the message was given. */
  const isGone = (c) => opened?.key === c.made.key && opened.bad === 'gone';
  /** The conversation of a tile, and the button that opens it. Nothing for an AI whose conversations the app cannot open. `up`: it is at the
   *  top of the detail, and the message keeps its own Copy. */
  function opener(c, text, due, up = false) {
    const talk = talkOf(fromKept(c.made.draft)), key = c.made.key;
    if (!talk) return null;
    const was = opened?.key === key && opened.talk === `${talk.ai}:${talk.id}` ? opened : null, title = talk.title, away = isArchived(c, talk);
    return [talk.id && !c.private ? h('p', { cls: 'cb-talk' }, h('span', { text: tb('talkIs', { title: title || t('coord.go.untitled') }) }), away ? h('em', { text: t('coord.go.archived') }) : null) : null,
      h('div', { cls: 'cb-btnrow' }, btn(tb(talk.id ? 'openTalk' : 'openNew'), () => openFor(c, talk, text), { cls: due ? 'is-go' : '', ic: 'play', key: `talk-${key}`, attrs: { disabled: opening !== null, 'aria-busy': opening === key ? 'true' : null } }), up ? null : copyButton(c, text, false)),
      was ? h('div', { cls: `cb-opened${was.bad ? ' is-bad' : ''}` }, h('p', {}, icon(was.bad ? 'warn' : 'check'), h('span', { text: was.text })), isGone(c) ? h('div', { cls: 'cb-btnrow' }, editButton(c)) : null,
        was.command ? [h('span', { cls: 'cb-hint', text: tb('command') }), h('code', { text: was.command, attrs: { tabindex: 0 } }), h('div', { cls: 'cb-btnrow' }, btn(tb('copyCommand'), () => copy(was.command), { key: `command-${key}` }))] : was.command === '' ? h('span', { cls: 'cb-hint', text: tb('noCommand') }) : null)
        : due ? h('p', { cls: 'cb-hint', text: tb(talk.id ? 'openTalkHint' : 'openNewHint', { name: talk.ai }) + (away ? ` ${tb('unarchive')}` : '') }) : null];
  }
  const copyButton = (c, text, main) => btn(tb('copyPrompt'), () => copy(text), { cls: main ? 'is-go' : '', key: `prompt-${c.made.key}`, attrs: { 'aria-label': tb('copyOf', { what: tb('prompt', { name: leadOf(c) }), name: idOf(c) }) } });
  const promptFor = (c) => { const { ownerName = '', root = '' } = v.snap().config ?? {}; return promptOf(c.made, { ownerName, root, lang: v.lang() }); };
  /** One button for the conversation, at the top of the detail. While the message of a tile is still to be given, it is the one that copies
   *  it and opens the conversation it was written for; afterwards, the one that only opens. */
  const isTile = (c) => !!c.made && hasForm(c.made) && !c.closed && !c.settled && !!talkOf(fromKept(c.made.draft)) && (isDue(c) || !hasTalk(c, v.snap()));
  function talkTop(c) {
    if (!isTile(c)) return talk.head(c);
    return h('div', { cls: 'cb-tk' }, opener(c, promptFor(c), isDue(c), true));
  }
  /** The whole message for the orchestrator, and what can be done with the coordination. `due`: nothing says yet that it was given. */
  function start(c, due, hint = 'promptHint') {
    const up = !c.folded, text = promptFor(c), name = leadOf(c), open = up ? null : opener(c, text, due);
    return h('div', { cls: `cb-msg cb-prompt${due ? ' is-now' : ''}` },
      h('div', {}, h('b', { text: tb('prompt', { name }) }), open ? null : copyButton(c, text, due && !isTile(c))),
      open,
      due && ((!open && !(up && isTile(c))) || hint !== 'promptHint') ? h('p', { cls: 'cb-hint', text: tb(hint, { name }) }) : null,
      h('code', { text: mask(c, text), attrs: { tabindex: 0 }, dataset: { scroll: `prompt-${c.made.key}` } }));
  }
  const editButton = (c) => btn(tb('edit'), () => v.editMade(c.made), { key: `edit-${c.made.key}` });
  /** Changing the message, and taking the tile off: neither touches a file of the project. */
  function handle(c) {
    const key = c.made.key;
    if (asking === key) return h('div', { cls: 'cb-msg', attrs: { role: 'group', 'aria-label': tb('drop') } }, h('span', { text: tb('dropAsk', { id: idOf(c) }) }),
      h('div', { cls: 'cb-btnrow' }, btn(tb('dropYes'), async () => { asking = null; await v.forget(key); }, { cls: 'is-danger', key: `drop-yes-${key}` }), btn(tb('dropNo'), () => { asking = null; redraw(); v.focus(`drop-${key}`); }, { key: `drop-no-${key}` })));
    return h('div', { cls: 'cb-btnrow' }, isDue(c) && !isGone(c) ? editButton(c) : null,
      btn(tb('drop'), () => { asking = key; redraw(); v.focus(`drop-no-${key}`); }, { key: `drop-${key}` }));
  }
  // ---- the next mission, with the same team
  const nextCopy = (c, at, main) => btn(tb(at === 'card' ? 'copyPrompt' : 'copy'), () => copy(nextMessage(c, v.lang())), { cls: main ? 'is-go' : '', key: `${at}-next-${c.key}`, attrs: { 'aria-label': tb('copyOf', { what: t('coord.n.message', { name: leadOf(c) }), name: idOf(c) }) } });
  const nextDue = (c) => h('div', { cls: 'cb-msg is-now' }, h('div', {}, h('b', { text: t('coord.n.message', { name: leadOf(c) }) }), nextCopy(c, 'msg', true)),
    h('code', { text: mask(c, nextMessage(c, v.lang())), attrs: { tabindex: 0 }, dataset: { scroll: `next-${c.key}` } }));
  /** At the top of the detail: what the app asks, what it waits for, or the way back for a mission that was filed. */
  function settled(c) {
    if (!c.settled) return null;
    const row = (choice, main) => h('div', { cls: 'cb-choice' }, settleButton(c, choice, 'detail', main), h('span', { cls: 'cb-hint', text: t(`coord.n.${choice}Hint`) }));
    if (c.settled === 'ask') return h('div', { cls: 'cb-msg cb-settle', attrs: { role: 'group', 'aria-label': t('coord.n.done') } }, h('b', { text: t('coord.n.done') }), row('wait', true), row('close', false));
    if (c.settled === 'wait') return h('div', { cls: 'cb-msg cb-settle', attrs: { role: 'group', 'aria-label': t('coord.n.waiting') } }, h('b', { text: t('coord.n.waiting') }),
      h('span', { text: c.next ? t('coord.n.waitingHint', { next: idOf({ ...c, id: c.next }) }) : t('coord.n.waitingAny') }), row('close', false));
    // Once another mission follows it, there is nothing left to wait for.
    return heirOf(c, cards) ? null : h('div', { cls: 'cb-settle' }, row('wait', false));
  }
  function message(c, m) {
    return h('div', { cls: `cb-msg${m.now ? ' is-now' : ''}` },
      h('div', {}, h('b', { text: m.to ? tb('msgTo', { what: tb(`msg.${m.kind}`), name: m.to }) : tb(`msg.${m.kind}`) }), btn(tb('copy'), () => copy(m.text), { cls: m.now ? 'is-go' : '', key: `msg-${m.kind}-${m.who ?? ''}-${m.doc}`, attrs: { 'aria-label': tb('copyOf', { what: tb(`msg.${m.kind}`), name: m.to ?? '' }) } })),
      h('code', { text: shownText(c, m) }));
  }
  function messages(c) {
    const due = isDue(c), lock = c.private ? h('p', { cls: 'cb-hint' }, icon('lock'), tb('privatePath')) : null;
    if (c.state === 'ready' && hasForm(c.made)) return [start(c, true), lock, handle(c)];
    if (c.state === 'next') return [nextDue(c), lock];
    // Filed while its documents still say it is open: what is left is to ask the lead to close it there.
    const left = c.settled === 'close' ? closeMessage(asSaid(c), v.snap(), v.lang()) : null;
    if (left) return [message(c, left), lock, c.own ? handle(c) : null];
    if (!c.folder) return [due ? start(c, true) : null, h('p', { cls: 'cb-hint', text: tb('noFolder') }), hasForm(c.made) && !due ? start(c, false) : null, c.made ? handle(c) : null];
    const all = messagesOf(c, v.lang()), now = all.filter((m) => m.now), rest = all.filter((m) => !m.now), old = hasForm(c.made) && !due && !c.closed && c.state !== 'closed';
    const outside = outsideFor(c);
    return [
      due ? start(c, true) : null,
      now.length || due ? null : h('p', { cls: 'cb-hint', text: tb(all.length ? 'nothingDue' : 'noMessage') }), ...now.map((m) => message(c, m)),
      rest.length || old ? h('details', { cls: 'cb-more', dataset: { keep: 'rest' } }, h('summary', { text: tb('others', { n: rest.length + (old ? 1 : 0) }), dataset: { fk: 'msg-rest' } }), rest.map((m) => message(c, m)), old ? start(c, false) : null) : null,
      outside.length ? h('details', { cls: 'cb-more', dataset: { keep: 'outside' } }, h('summary', { text: tb('outside'), dataset: { fk: 'msg-outside' } }), h('p', { cls: 'cb-hint', text: tb('outsideHint') }),
        h('div', { cls: 'cb-btnrow' }, outside.map((m) => btn(tb('outsideFor', { name: m.name }), (e) => { dialog = openOutside({ t, api, lang: v.lang, toast, card: c, member: m, opener: e.currentTarget, onClose: () => { dialog = null; } }); }, { key: `outside-${m.key}` })))) : null,
      lock, c.own ? handle(c) : null,
    ];
  }
  function lots(c) {
    if (!c.lots.length) return [h('p', { cls: 'cb-hint', text: tb(c.state === 'ready' ? 'notYet' : c.own ? 'noLotsOwn' : 'noLots', { name: leadOf(c) }) })];
    return [c.progress?.weighted ? h('p', { cls: 'cb-hint', text: tb('weighted') }) : null, h('ul', { cls: 'cb-lots' }, c.lots.map((l) => h('li', {},
      h('div', {}, h('code', { text: l.id }), h('b', { text: doersOf(c, l) || tb('nobody') }), stateChip(l.state)),
      l.result ? h('span', { text: l.result }) : null, l.raw ? h('span', { cls: 'cb-muted', text: tb('written', { text: l.raw }) }) : null, l.depends ? h('span', { cls: 'cb-muted', text: tb('after', { list: l.depends }) }) : null,
      l.reported ? h('span', { cls: 'cb-muted', text: tb('reported') }) : null)))];
  }
  function docs(c) {
    if (!c.files.length) return [h('p', { cls: 'cb-hint', text: tb(c.state === 'ready' ? 'notYet' : 'noFolder', { name: leadOf(c) }) })];
    return [c.own ? h('p', { cls: 'cb-hint', text: tb('ownFiles') }) : null, h('ul', { cls: 'cb-docs' }, c.files.map((f) => h('li', {},
      // What is said of a whole folder is not a document to open.
      ['more', 'empty'].includes(f.state) ? h('code', { text: f.name }) : btn(f.name, (e) => doc(c, f.name, e.currentTarget), { ic: 'doc', key: `doc-${f.name}` }),
      h('span', { cls: 'cb-muted', text: f.ms ? v.moment(f.ms) : '' }), f.state === 'ok' ? null : h('span', { cls: 'cb-chip is-warn', text: tb(`file.${f.state}`) })))),
    btn(tb('showFolder'), () => api.showDoc(c.docs, null).catch(() => toast(tb('showFail'), true)), { ic: 'file', key: 'doc-folder' })];
  }
  function history(c) {
    const list = historyOf(c, v.now(), v.snap().history ?? []);
    if (!list.length) return [h('p', { cls: 'cb-hint', text: tb('noHistory') })];
    return [h('ol', { cls: 'cb-hist' }, list.map((e) => h('li', {}, h('time', { text: v.moment(e.ms) }),
      h('span', { text: e.kind === 'file' ? tb('h.file', { name: e.name }) : e.kind === 'made' ? tb('h.made') : tb(e.kind === 'seen' ? (e.who ? 'h.seen' : 'h.seenAll') : e.who ? 'h.report' : 'h.told', { name: e.who, state: tb(`st.${STATES.includes(e.state) ? e.state : 'unknown'}`) }) })))), h('p', { cls: 'cb-hint', text: tb('historyHint') })];
  }
  const care = (open, c, e) => { dialog = open({ t, api, card: c, snap: v.snap(), lang: v.lang, copy: copyText, opener: e.currentTarget, onClose: () => { dialog = null; redraw(); } }); };
  function closing(c) {
    if (!c.folder || c.state === 'ready') return [h('p', { cls: 'cb-hint', text: tb(c.state === 'ready' ? 'notYet' : 'noFolder', { name: leadOf(c) }) })];
    if (c.closed && c.own) return [h('p', { cls: 'cb-hint', text: t(c.state === 'cancelled' ? 'coord.c.cancelled' : 'coord.c.closed') }), h('p', { cls: 'cb-hint', text: tb('ownKept') }), handle(c)];
    if (c.closed) return [h('p', { cls: 'cb-hint', text: t(c.state === 'cancelled' ? 'coord.c.cancelled' : 'coord.c.closed') }), h('div', { cls: 'cb-btnrow' }, btn(t('coord.c.open'), (e) => care(openTidy, c, e), { key: 'tidy' })), h('p', { cls: 'cb-hint', text: t('coord.c.never') })];
    const list = closingOf(c, v.snap()), m = closeMessage(c, v.snap(), v.lang()), kind = (x) => (x.ok === null ? 'unknown' : x.ok ? 'yes' : 'no');
    return [h('p', { cls: 'cb-hint', text: t(list.every((x) => x.ok !== false) ? 'coord.k.ready' : 'coord.k.notYet') }),
      h('ul', { cls: 'cb-checks' }, list.map((x) => h('li', { cls: `is-${kind(x)}` }, icon(x.ok === null ? 'help' : x.ok ? 'check' : 'cross'), h('span', {}, h('span', { cls: 'cb-sr', text: `${t(`coord.k.${kind(x)}`)} : ` }), t(`coord.k.${x.key}`), x.list.length ? h('span', { cls: 'cb-muted', text: ` ${x.list.join(', ')}` }) : null)))),
      m ? message(c, m) : null, h('p', { cls: 'cb-hint', text: t('coord.k.hint') })];
  }
  function presence(c) {
    const by = Map.groupBy(c.members, (m) => presenceOf(m.name, c.project, v.snap()));
    return h('ul', { cls: 'cb-plain cb-presence' }, ['here', 'elsewhere', 'none', 'unknown'].filter((k) => by.has(k)).map((k) => h('li', { cls: `is-${k}`, text: tb(`pr.${k}`, { list: [...new Set(by.get(k).map((m) => m.name))].join(', ') }) })));
  }
  const listOf = (names) => names.slice(0, 4).join(', ') + (names.length > 4 ? '…' : '');
  /** Beside the card of a team found at work: no document, so none of what documents tell. */
  function liveDetail(c) {
    const at = LIVE_TABS.includes(tab) ? tab : LIVE_TABS[0], asks = c.members.filter((m) => m.state === 'decision');
    const seg = (id) => btn(live.tabName(id), () => { tab = id; redraw(); }, { cls: at === id ? 'is-on' : '', key: `btab-${id}`, attrs: { role: 'tab', 'aria-selected': String(at === id) } });
    return [back(c), h('header', {}, h('h2', { text: nameOf(c) }), c.title ? h('p', { cls: 'cb-muted', text: c.title }) : null), talk.head(c),
      asks.length || c.state === 'decision' ? h('div', { cls: 'cb-ask is-own' }, h('b', { text: tb('yourCall') }), asks.length ? h('span', { text: asks.map((m) => m.name).join(', ') }) : null) : null,
      h('div', { cls: 'cb-btnrow', attrs: { role: 'tablist' } }, LIVE_TABS.map(seg)), h('div', { cls: 'cb-tabbody', attrs: { role: 'tabpanel', 'aria-label': live.tabName(at) } }, live.body(c, at))];
  }
  const back = (c) => btn(t('coord.back'), () => { picked = false; redraw(); v.focus(`card-${c.key}`); }, { ic: 'back', cls: 'cb-back', key: 'board-back' });
  const mainDoc = (c) => ['TASKS.md', 'MISSION.md'].find((n) => !c.own && c.files.some((f) => f.name === n)) ?? (c.own && c.files.length ? listOf(commonDocs(c)) : 'TASKS.md');
  /** Out of the detail of a mission that is ending, back to the one of its card. */
  function leaveBefore() { const was = within; within = null; tab = 'messages'; asking = null; redraw(); v.focus(v.narrow() ? 'board-back' : `before-${was}`); }
  function detail(c, host = null) {
    if (!c) return h('p', { cls: 'cb-hint', text: tb('pick') });
    if (c.live) return liveDetail(c);
    const own = c.lots.filter((l) => !l.owners.length && (l.state === 'decision' || l.state === 'blocked') && !c.closed && !c.settled);
    // Its documents are gone while it waits: only the message is left to show.
    const bare = c.state === 'next' && !c.docs && !c.mission, shownTab = TABS.includes(tab) ? tab : TABS[0], at = bare ? 'messages' : shownTab;
    // What the two frames above and the reports tab already say is not said twice.
    const news = alertsOf(c, v.snap()).filter((a) => !a.seen && !a.info && !['decision', 'blocked', ...(c.settled ? ['close'] : [])].includes(a.kind));
    const asks = c.members.filter((m) => (m.state === 'decision' || m.state === 'blocked') && !c.closed && !c.settled);
    const seg = (id) => btn(tb(`tab.${id}`), () => { tab = id; redraw(); }, { cls: shownTab === id ? 'is-on' : '', key: `btab-${id}`, attrs: { role: 'tab', 'aria-selected': String(shownTab === id) } });
    return [host ? btn(t('coord.tm.backTo', { id: idOf(host) }), leaveBefore, { ic: 'back', cls: 'cb-beforeback', key: 'before-back' }) : back(c),
      h('header', {}, h('h2', { text: nameOf(c) }), h('p', { cls: 'cb-muted', text: [idOf(c), c.title].filter(Boolean).join(' · ') }), c.after ? h('p', { cls: 'cb-muted', text: followsText(c) }) : null),
      talkTop(c), settled(c),
      c.state === 'decision' && !asks.length && !own.length ? h('div', { cls: 'cb-ask is-own' }, h('b', { text: tb('yourCall') }), h('span', { text: tb('yourCallHint') })) : null,
      asks.map((m) => h('div', { cls: `cb-ask is-${m.state === 'decision' ? 'own' : 'bad'}` }, h('b', { text: tb(m.state === 'decision' ? 'yourCall' : 'isBlocked', { name: m.name }) }), m.note ? h('span', { text: m.note }) : null,
        h('span', { cls: 'cb-muted', text: tb('saidBy', { name: m.name, doc: m.from === 'report' && m.report ? m.report : mainDoc(c) }) }))),
      own.map((l) => h('div', { cls: `cb-ask is-${l.state === 'decision' ? 'own' : 'bad'}` }, h('b', { text: tb(l.state === 'decision' ? 'yourCall' : 'lotBlocked') }), h('span', { text: [l.id, l.result].filter(Boolean).join(' · ') }), h('span', { cls: 'cb-muted', text: tb('inTable') }))),
      news.length ? h('ul', { cls: 'cb-allist' }, news.slice(0, 6).map((a) => alertRow(a, c))) : null,
      (!c.settled || c.settled === 'ask') && canResume(asSaid(c)) ? h('div', { cls: 'cb-btnrow' }, btn(t('coord.r.open'), (e) => care(openResume, c, e), { ic: 'play', key: 'resume' })) : null,
      c.mission ? h('div', { cls: 'cb-btnrow' }, btn(tb('openMission'), () => v.showMission(c.mission), { key: 'open-mission' })) : null,
      c.project ? null : h('div', { cls: 'cb-msg' }, h('span', { text: tb('untrackedHint') }), h('div', {}, btn(tb('addThis'), () => v.addProject(c), { ic: 'plus', key: 'add-this' }))),
      bare ? null : h('div', { cls: 'cb-btnrow', attrs: { role: 'tablist' } }, TABS.map(seg)),
      h('div', { cls: 'cb-tabbody', attrs: { role: bare ? null : 'tabpanel', 'aria-label': tb(`tab.${at}`) } }, { messages, lots, docs, history, closing }[at](at === 'messages' ? c : asSaid(c))),
      c.members.length ? [h('h3', { text: tb('presence') }), presence(c)] : null].flat();
  }

  const talk = createTalkPart(v, { portrait });
  const live = createLivePart(v, { portrait, stateChip, nameOf, copy, talk, free: () => [`card-${front}`, 'board-back', 'board-state'],
    show: (key) => { sel = key; within = null; picked = false; tab = LIVE_TABS[0]; asking = null; listing = null; Object.assign(filter, { state: 'open', project: '', ai: '', level: '' }); shown = PAGE; } });

  return {
    /** Selects the card of a coordination that was just created, whatever was shown before. */
    show(key) { want = key; listing = null; asking = null; Object.assign(filter, { state: 'open', project: '', ai: '', level: '' }); shown = PAGE; },
    /** What was created here, when the documents are not read (view off, settings to complete): the messages can be given all the same. */
    prepared() {
      const list = cardsOf({ config: v.snap()?.config, made: v.snap()?.made?.filter(hasForm) }).map((c) => ({ ...c, folded: true }));
      if (!list.length) return null;
      return h('section', { cls: 'cb-prepared', attrs: { 'aria-label': tb('prepared') } }, h('h2', { text: tb('prepared') }), list.map((c, i) => h('details', { cls: 'cb-prep', attrs: { open: want ? c.made.key === want : i === 0 }, dataset: { keep: `prep-${c.made.key}` }, on: { toggle: (e) => unfold(c, e.target.open) } },
        h('summary', { dataset: { fk: `prep-${c.made.key}` } }, h('b', { text: nameOf(c) }), h('span', { cls: 'cb-muted', text: [idOf(c), c.title].filter(Boolean).join(' · ') })),
        start(c, true, 'promptHintOff'), c.private ? h('p', { cls: 'cb-hint' }, icon('lock'), tb('privatePath')) : null, handle(c))));
    },
    screen() {
      cards = cardsOf(v.snap());
      const every = everyCard(cards), at = want ? every.find((c) => c.made?.key === want) : every.some((c) => c.key === sel) ? null : selMade && every.find((c) => c.made?.key === selMade);
      if (at) { sel = at.key; if (want) { picked = true; tab = 'messages'; } }
      want = null;
      // The selected one is a line in the card of the mission that follows it: that card, with the detail that was asked for.
      const host = cards.find((c) => c.before?.some((x) => x.key === sel));
      if (host) { within = sel; sel = host.key; }
      const list = pick(cards, filter);
      const heir = last && last.key === sel && !list.some((c) => c.key === sel) ? (last.live ? list.find((c) => c.docs && !known.has(c.key) && last.project && c.project === last.project) : heirOf(last, list)) : null;
      if (heir) sel = heir.key;
      known = new Set(cards.map((c) => c.key));
      const cur = list.find((c) => c.key === sel) ?? (v.narrow() ? null : list[0]) ?? null;
      front = cur?.key ?? null;
      const old = cur && cur.key === sel ? cur.before?.find((x) => x.key === within) ?? null : null;
      within = old?.key ?? null;
      last = cur && cur.key === sel ? { key: cur.key, id: cur.id, project: cur.project, live: !!cur.live } : cards.find((c) => c.key === sel) ?? null;
      selMade = cards.find((c) => c.key === sel)?.made?.key ?? null;
      // Its card left the list: on a narrow screen the list shows, and no detail opens by itself later.
      if (cards.length && !list.some((c) => c.key === sel)) picked = false;
      const onDetail = v.narrow() && picked && cur;
      if (listing && !v.snap().alerts) listing = null;
      if (listing) return [notes(), strip(), alertsScreen()].filter(Boolean);
      const add = btn(tb('add'), () => v.addProject(null), { ic: 'plus', key: 'board-add' });
      return [notes(), onDetail ? null : live.lines(), strip(), h('div', { cls: 'cb-btools' }, filters(), h('span', { cls: 'cb-grow' }), add),
        h('div', { cls: `cb-board${onDetail ? ' is-detail' : ''}` },
          h('section', { cls: 'cb-scroll cb-cards', dataset: { scroll: 'board' }, attrs: { 'aria-label': tb('title') } },
            list.length ? list.slice(0, shown).map((c) => card(c, c === cur)) : h('p', { cls: 'cb-hint', text: tb(cards.length ? 'noResult' : 'empty') }),
            list.length > shown ? btn(tb('more', { n: list.length - shown }), () => { shown += PAGE; redraw(); }, { key: 'board-more' }) : null),
          h('aside', { cls: 'cb-scroll cb-bdetail', dataset: { scroll: 'board-detail' }, attrs: { 'aria-label': t('coord.detail') } }, old ? detail(old, cur) : detail(cur)))].filter(Boolean);
    },
    /** The window is back in front: the conversation may have been taken out of the archived ones meanwhile. */
    lookAgain() { [...looked].forEach(([at, { key }]) => askArchived(at, key)); },
    sig: () => JSON.stringify([filter, sel, tab, shown, picked, listing, asking, want, opening, opened, settling, within, live.sig(), talk.sig()]),
    place: () => ({ key: within ?? sel, tab, picked, listing, filter: { ...filter } }),
    goBack(p) { sel = p.key ?? null; tab = [...TABS, ...LIVE_TABS].includes(p.tab) ? p.tab : tab; picked = !!p.picked; listing = LISTS.includes(p.listing) ? p.listing : null; Object.assign(filter, p.filter); },
    escape() { if (dialog) return true; if (within && !listing && (!v.narrow() || picked)) { leaveBefore(); return true; } if (listing) { listing = null; redraw(); v.focus('bkpi-alerts'); return true; } if (v.narrow() && picked) { picked = false; redraw(); return true; } return false; },
    close() { dialog?.close?.(); },
  };
}
