// The conversation behind a card: the button at the top of its detail that opens it in the app of its AI, and the short list to pick it
// when the engine is not sure. The page only sends back a key of the snapshot: never a link, a path or an identifier. Nothing is written
// in the conversation, and nothing is copied.
import { h, icon } from './dom.js';
import { TALKS, talkFor } from './live-model.js';

/** Why a conversation did not open, or a choice was not kept: the codes of `open_talk` and `choose_talk`. */
const FAILS = ['gone', 'no_app', 'not_in_app', 'not_saved'];

/** `v`: what the view lends. `portrait`: the face of an AI. */
export function createTalkPart(v, { portrait }) {
  const { t, btn, api } = v;
  const tk = (k, vars) => t(`coord.tk.${k}`, vars);
  let busy = null;               // the button at work: a second click does nothing
  let said = null;               // what came of the last one, `{ at, text, bad }`, shown beside its button until the next
  let open = null, whole = false; // the card whose list is unfolded, and all of its rows

  const button = (at, text, run, { label = null, title = null, main = false, ic = null, more = {} } = {}) => btn(text, run, { cls: main ? 'is-go' : '', ic, key: at, attrs: { disabled: busy !== null, 'aria-busy': busy === at ? 'true' : null, 'aria-label': label, title, ...more } });
  const told = (place) => (said?.at === place ? h('p', { cls: `cb-tk-said${said.bad ? ' is-bad' : ''}`, attrs: { role: 'status' } }, icon(said.bad ? 'warn' : 'check'), h('span', { text: said.text })) : null);
  const failed = (e) => tk(`fail.${FAILS.includes(String(e)) ? String(e) : 'failed'}`);
  const focusLost = (key) => { if (document.activeElement === document.body) v.focus(key); };

  async function show(at, place, m) {
    if (busy) return;
    busy = at; said = null; v.redraw();
    try {
      const got = await api.showTalk(m.key);
      said = { at: place, text: tk('opened', { name: m.ai || m.name }) + (got?.archived === true ? ` ${tk('archived')}` : ''), bad: false };
    } catch (e) { said = { at: place, text: failed(e), bad: true }; }
    busy = null; v.redraw(); focusLost(at);
  }
  async function choose(c, card, key, at) {
    if (busy) return;
    busy = at; said = null; v.redraw();
    const bad = await v.team('pickTalk', card, key);
    busy = null;
    if (bad) said = { at: c.key, text: tk(`fail.${bad === 'gone' ? 'gone' : 'not_saved'}`), bad: true }; else open = null;
    v.redraw();
    for (const k of bad ? [at, 'tk-pick'] : ['tk-open', 'tk-pick']) focusLost(k);
  }
  function unfold(c) { open = open === c.key ? null : c.key; whole = false; v.redraw(); v.focus('tk-pick'); }

  function list(c, { card, talk, others, chosen, likely: tied }) {
    const shown = whole ? others : others.slice(0, TALKS);
    return h('div', { cls: 'cb-tk-list', attrs: { role: 'group', 'aria-label': tk('list') } }, h('p', { cls: 'cb-hint', text: tk('listHint') }),
      shown.map((m, i) => {
        const about = [m.name === m.ai ? null : m.ai, m.lastMs ? v.when(m.lastMs) : null, m.archived ? t('coord.go.archived') : null].filter(Boolean), likely = tied && !talk && !i && others.length > 1 ? tk('likely') : null, at = `tk-pick-${m.key}`;
        return h('button', { cls: 'cb-go-row', attrs: { type: 'button', disabled: busy !== null, 'aria-busy': busy === at ? 'true' : null, 'aria-label': [tk('pickOf', { name: m.name }), ...about, likely].filter(Boolean).join(', ') }, dataset: { fk: at }, on: { click: () => choose(c, card, m.key, at) } },
          portrait(m.ai || m.name), h('span', {}, h('b', { text: m.name }), h('small', { text: about.join(' · ') })), likely ? h('em', { text: likely }) : null);
      }),
      others.length > shown.length || chosen ? h('div', { cls: 'cb-btnrow' },
        others.length > shown.length ? btn(t('coord.tm.more', { n: others.length - shown.length }), () => { whole = true; v.redraw(); v.focus(`tk-pick-${others[TALKS].key}`); }, { key: 'tk-more' }) : null,
        chosen ? button('tk-auto', tk('auto'), () => choose(c, card, null, 'tk-auto')) : null) : null);
  }

  return {
    /** At the top of the detail of a card. Nothing when the engine says nothing of it: closed, or in a forbidden folder. */
    head(c) {
      const e = talkFor(c, v.snap());
      if (!e) return null;
      const { talk, others, chosen } = e, on = open === c.key && (others.length > 0 || chosen), can = others.length > 0 || chosen;
      const pick = (k) => button('tk-pick', tk(k), () => unfold(c), { ic: null, more: { 'aria-expanded': String(on) } });
      // Escape closes the list, from the button as from its rows, and nothing else.
      const close = (ev) => { if (on && ev.key === 'Escape') { ev.preventDefault(); ev.stopPropagation(); unfold(c); } };
      return h('div', { cls: 'cb-tk', on: { keydown: close } },
        talk ? [h('div', { cls: 'cb-btnrow' }, button('tk-open', tk('open'), () => show('tk-open', c.key, talk), { main: true, ic: 'out' }), can ? pick('change') : null),
          h('p', { cls: 'cb-talk' }, h('span', { text: tk('is', { name: [talk.name, talk.name === talk.ai ? null : talk.ai].filter(Boolean).join(' · ') }) })),
          talk.archived && said?.at !== c.key ? h('p', { cls: 'cb-hint', text: tk('archived') }) : null]
          : can ? h('div', { cls: 'cb-btnrow' }, pick('choose')) : h('p', { cls: 'cb-hint', text: tk('none') }),
        told(c.key), on ? list(c, e) : null);
    },
    /** The same for one member of a team, and what came of it, to put under its row. */
    one: (m) => button(`tk-one-${m.key}`, tk('openOne'), () => show(`tk-one-${m.key}`, m.key, m), { label: tk(m.sub ? 'openSub' : 'openOf', { name: m.name }), title: m.sub ? tk('openSub', { name: m.name }) : null }),
    told,
    sig: () => [busy, said, open, whole],
  };
}
