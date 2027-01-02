// A team found at work, on the board: one line above it to follow it, then beside its card the optional prompts and who is in the team.
// Nothing here talks to an AI or writes in a project: the app keeps the choices, and a prompt goes to the clipboard on the owner's click.
import { h, icon } from './dom.js';
import { LINES, LIVE_TABS, NOT_KEPT, proposed, sizeOf } from './live-model.js';
import { teamPrompts } from './team-prompts.js';

const NAME_MAX = 40;             // what the app keeps of a name

/** `v`: what the view lends. `b`: what the board lends (`portrait`, `stateChip`, `nameOf`, `copy`, `talk`: see talk-part.js, `show(key)` selects a card, `free()`: where to go when nothing else is left). */
export function createLivePart(v, b) {
  const { t, btn, toast } = v;
  const tm = (k, vars) => t(`coord.tm.${k}`, vars);
  let acting = null;             // the button whose choice is being kept: a second click does nothing
  let all = false;               // every line, once asked
  let editing = null;            // the member being changed, `{ at, team, member, input, was }`. The field stays the same one while the page is redrawn

  const focusFirst = (keys) => { for (const key of keys) if (document.activeElement === document.body) v.focus(key); };
  /** Keeps a choice. `then`: where to go once it is kept; refused, it is the same button, to try again. */
  async function act(at, then, what, ...args) {
    if (acting) return false;
    acting = at; v.redraw();
    const bad = await v.team(what, ...args);
    acting = null;
    if (bad) toast(tm(`fail.${NOT_KEPT.includes(bad) ? bad : 'not_saved'}`), true);
    v.redraw();
    focusFirst([...(bad ? [at] : then()), ...b.free()]);
    return !bad;
  }
  const button = (at, text, name, run, { main = false, ic = null } = {}) => btn(text, run, { cls: main ? 'is-go' : '', ic, key: at, attrs: { disabled: acting !== null, 'aria-busy': acting === at ? 'true' : null, 'aria-label': name } });

  // ---- above the board
  const whose = (team) => b.nameOf({ private: team.private, projectName: team.projectName });
  function follow(team) {
    act(`tm-follow-${team.key}`, () => { b.show(`t:${team.key}`); v.redraw(); return [`card-t:${team.key}`]; }, 'followTeam', team.key);
  }
  function ignore(team) {
    const at = proposed(v.snap()).findIndex((x) => x.key === team.key);
    // The line that takes its place, else the last one left.
    act(`tm-ignore-${team.key}`, () => { const left = proposed(v.snap()), next = left[at] ?? left.at(-1); return next ? [`tm-follow-${next.key}`, 'tm-more'] : []; }, 'ignoreTeam', team.key);
  }
  /** The sentence of a line, on one row: only the name of the project is cut when it is too long, and it is whole on hover. */
  function said(team) {
    const name = whose(team), [before, after = ''] = tm('line', { project: '\0', n: sizeOf(team) }).split('\0');
    return h('span', { cls: 'cb-teamsaid', attrs: { title: name } }, icon('eye'), h('span', { text: before }), h('b', { text: name }), h('span', { text: after }));
  }
  function lines() {
    // On a narrow screen a single line, so that the first card is still in sight.
    const thin = v.narrow(), most = thin ? 1 : LINES, list = proposed(v.snap()), shown = all ? list : list.slice(0, most);
    if (!list.length) return null;
    const more = list.length > shown.length ? btn(tm('more', { n: list.length - shown.length }), () => { all = true; v.redraw(); v.focus(`tm-follow-${list[most].key}`); }, { key: 'tm-more', cls: 'cb-teammore' }) : null;
    return h('section', { cls: 'cb-teams', attrs: { 'aria-label': tm('teams') } }, shown.map((team) => h('div', { cls: 'cb-teamline' }, said(team),
      h('div', { cls: 'cb-btnrow' }, button(`tm-follow-${team.key}`, tm('follow'), tm('followOf', { name: whose(team) }), () => follow(team), { main: true }), button(`tm-ignore-${team.key}`, tm('ignore'), tm('ignoreOf', { name: whose(team) }), () => ignore(team)), thin ? more : null))),
    thin ? null : more);
  }

  // ---- beside its card
  function prompts(c) {
    return [h('p', { cls: 'cb-hint', text: `${tm('optional')} ${tm('to', { name: c.members[0].name })}` }),
      ...teamPrompts(c.live.team, v.lang()).map((p) => h('div', { cls: 'cb-msg' },
        h('div', {}, h('b', { text: tm(`p.${p.key}`) }), btn(t('coord.b.copy'), () => b.copy(p.text), { key: `tm-copy-${p.key}`, attrs: { 'aria-label': t('coord.b.copyOf', { what: tm(`p.${p.key}`), name: '' }).trim() } })),
        h('span', { text: tm(`p.${p.key}Hint`) }),
        h('details', { dataset: { keep: `tm-${c.key}-${p.key}` } }, h('summary', { text: tm('see'), dataset: { fk: `tm-see-${p.key}` } }), h('code', { text: p.text, attrs: { tabindex: 0 }, dataset: { scroll: `tm-text-${p.key}`, fk: `tm-text-${p.key}` } })))),
      h('p', { cls: 'cb-hint', text: tm('elsewhere') })];
  }

  const isEdited = (c, m) => editing?.team === c.live.key && editing.member === m.key;
  const editKey = (m) => `tm-edit-${m.key}`;
  function edit(c, m) {
    const was = m.given;
    const input = h('input', { attrs: { type: 'text', maxlength: NAME_MAX, autocomplete: 'off', spellcheck: 'false', value: was.slice(0, NAME_MAX) }, dataset: { fk: `tm-name-${m.key}` },
      on: { keydown: (e) => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); rename(c, m); } else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); stop(m); } } } });
    editing = { team: c.live.key, member: m.key, input, was: input.value };
    v.redraw(); input.focus(); input.select();
  }
  function stop(m) { editing = null; v.redraw(); v.focus(editKey(m)); }
  async function rename(c, m) {
    const name = editing.input.value.replace(/\s+/g, ' ').trim();
    if (name === editing.was) { stop(m); return; }
    await act(`tm-save-${m.key}`, () => { editing = null; v.redraw(); return [editKey(m)]; }, 'nameTeammate', c.live.key, m.key, name);
  }
  function change(c, m) {
    const team = c.live.key, done = (next) => () => { editing = null; v.redraw(); return [next]; };
    return h('div', { cls: 'cb-teamedit' }, h('label', { cls: 'cb-field' }, h('span', { text: tm('name') }), editing.input), h('p', { cls: 'cb-hint', text: tm('nameHint') }),
      h('div', { cls: 'cb-btnrow' }, button(`tm-save-${m.key}`, tm('save'), null, () => rename(c, m), { main: true }), btn(tm('cancel'), () => stop(m), { key: `tm-cancel-${m.key}` })),
      m.lead ? null : h('div', { cls: 'cb-btnrow' }, m.sub ? null : button(`tm-lead-${m.key}`, t('coord.new.makeLead'), null, () => act(`tm-lead-${m.key}`, done(editKey(m)), 'leadTeam', team, m.key)),
        button(`tm-drop-${m.key}`, tm('drop'), null, () => act(`tm-drop-${m.key}`, done(editKey(c.members[0])), 'dropTeammate', team, m.key))));
  }
  function member(c, m) {
    const on = isEdited(c, m), told = b.talk.told(m.key);
    return h('li', {}, h('div', { cls: 'cb-teamrow' }, b.portrait(m.ai || m.name), h('span', {}, h('b', { text: m.name }), h('small', { cls: 'cb-muted', text: [m.lead && t('coord.b.lead'), m.ai, m.total ? `${m.done}/${m.total}` : null, m.archived ? t('coord.go.archived') : null].filter(Boolean).join(' · ') })), b.stateChip(m.state)),
      h('div', { cls: 'cb-btnrow cb-teamdo' }, b.talk.one(m), on ? null : btn(tm('edit'), () => edit(c, m), { key: editKey(m), attrs: { 'aria-label': tm('editOf', { name: m.name }), disabled: acting !== null } })), told, on ? change(c, m) : null);
  }
  function team(c) {
    const { key, how, others } = c.live;
    return [how === 'project' ? h('p', { cls: 'cb-hint', text: tm('pickLead') }) : null,
      h('ul', { cls: 'cb-teamlist' }, c.members.map((m) => member(c, m))),
      others.length ? h('details', { cls: 'cb-more', dataset: { keep: `tm-add-${key}` } }, h('summary', { text: tm('add', { n: others.length }), dataset: { fk: 'tm-others' } }),
        h('ul', { cls: 'cb-teamlist' }, others.map((m) => h('li', {}, h('div', { cls: 'cb-teamrow' }, b.portrait(m.ai || m.name), h('span', {}, h('b', { text: m.name }), h('small', { cls: 'cb-muted', text: [m.ai, m.lastMs ? v.when(m.lastMs) : null].filter(Boolean).join(' · ') })), b.stateChip(m.state),
          button(`tm-add-${m.key}`, tm('addOne'), tm('addOf', { name: m.name }), () => act(`tm-add-${m.key}`, () => [editKey(m), 'tm-others'], 'addTeammate', key, m.key))))))) : null,
      h('div', { cls: 'cb-more cb-teamleave' }, button('tm-leave', tm('leave'), null, () => act('tm-leave', () => [], 'leaveTeam', key)), h('span', { cls: 'cb-hint', text: tm('leaveHint') }))];
  }

  return {
    lines,
    /** The tabs of a card, and what is under the one that is open. */
    tabs: LIVE_TABS,
    tabName: (id) => tm(`tab.${id}`),
    body(c, tab) {
      // The member left while its name was being changed.
      if (editing && (editing.team !== c.live.key || !c.members.some((m) => m.key === editing.member))) editing = null;
      return (tab === 'team' ? team : prompts)(c).filter(Boolean);
    },
    sig: () => [acting, all, editing && [editing.team, editing.member]],
  };
}
