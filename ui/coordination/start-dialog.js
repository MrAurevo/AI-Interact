// The window "Start a coordination": the project, what has to be done, the files to work with, the team. The button "Create" adds the
// project and its tile; the message for the orchestrator is in that tile. The folder given is looked at once, for files that already make
// several AIs work together: the owner then says what to do with them (existing.js). The agents described there show under their AI
// (crew.js), with nothing to add by hand. No file of the project is written from here.
import { mountFace } from '../faces/catalog.js';
import { MAX_AGENTS, absent, agentsOf, isOn, pickAgents, placesOf, standing } from './crew.js';
import { h, icon, setText } from './dom.js';
import { MAX_DIRS, MAX_FILES, addDir, choicesOf, choose, filesLeft, filesToTick, forget, hasFollowUp, isFound, samePath, takeCrew, tick, tickDir } from './existing.js';
import { KNOWN_AIS, LEVELS, addMember, baseName, cleanPath, dirsOf, isFullPath, levelOf, newDraft, problems, removeMember, suggestLevel } from './start.js';
import { askOf, tooLong } from './create.js';

/** The places and their documents, in one line; `here` names the folder itself. */
export const placesText = (seen, here) => seen.places.map((p) => `${p.sub || here} (${p.files.join(', ')})`).join(' · ');
export const rulesText = (seen, several) => seen.rules.map((r) => `${r.path} (${r.ai || several})`).join(', ');

const FACE = { Claude: 'blob', Codex: 'robot', Gemini: 'ghost', Muse: 'cat' };
/** Where the owner has to look when the app refuses: the codes of `create_coordination`. */
const REFUSED = { missing: 'path', refused: 'path', around_denied: 'path', too_many_projects: 'path', file_gone: 'reuse', file_refused: 'reuse', file_too_big: 'reuse', file_not_text: 'reuse', dir_gone: 'reuse', dir_refused: 'reuse', dir_empty: 'reuse', dir_too_many: 'reuse', too_many: null, not_saved: null, settings_invalid: null, invalid: null, busy: null };
let count = 0;

/** Opens the window on `draft` (changed in place, so that closing loses nothing). `config`: the coordination settings, or null.
 *  `onCreated({ key, id, snapshot })` once it is done. Returns the <dialog>; focus goes back to `opener` when it closes without it. */
export function openStart({ host, t, api, draft, config = null, opener, onCreated = () => {}, onClose = () => {} }) {
  const n = ++count, ids = (x) => `cbNew${n}-${x}`, tn = (k, v) => t(`coord.new.${k}`, v), x = (k, v) => t(`coord.ex.${k}`, v);
  const projects = (config?.projects ?? []).filter((p) => !p.private);   // the name of a private project is never offered
  const followed = () => (config?.projects ?? []).find((p) => samePath(p.path, draft.path));
  let faces = [], errorOn = null, busy = false, done = false;
  const button = (text, on, { cls = '', ic = null, attrs = {}, key = null } = {}) =>
    h('button', { cls: `cb-btn ${cls}`.trim(), attrs: { type: 'button', ...attrs }, dataset: key ? { fk: key } : {}, on: { click: on } }, ic ? icon(ic) : null, text);

  // ---- fields
  const input = (key, attrs = {}) => h('input', { attrs: { type: 'text', autocomplete: 'off', ...attrs }, dataset: { field: key }, on: { input: (e) => { draft[key] = e.target.value; changed(key); } } });
  const area = (key, rows, attrs = {}) => h('textarea', { attrs: { rows, ...attrs }, dataset: { field: key }, on: { input: (e) => { draft[key] = e.target.value; changed(key); } } });
  const field = (key, ctl) => h('label', { cls: 'cb-field' }, h('span', { text: tn(key) }), ctl);
  const box = (text, on, run) => { const c = h('input', { attrs: { type: 'checkbox' }, on: { change: () => { run(c.checked); changed('box'); } } }); c.checked = on; return h('label', { cls: 'cb-check cb-new-box' }, c, h('span', { text })); };
  const name = input('name', { list: projects.length ? ids('projects') : null });
  const path = input('path', { spellcheck: 'false', placeholder: tn('pathP') });
  const what = area('what', 4, { placeholder: tn('whatP') });
  const notes = area('notes', 2), limits = area('limits', 2, { placeholder: tn('limitsP') }), checks = area('checks', 2, { placeholder: tn('checksP') });
  const all = { name, path, what, notes, limits, checks };
  const secret = h('div');
  /** Asked for a new project only: the settings already say it for the others. */
  const drawSecret = () => { const on = isFullPath(cleanPath(draft.path)) && !followed(); secret.hidden = !on; if (on && !secret.firstChild) secret.append(box(tn('private'), draft.private, (v) => { draft.private = v; })); if (!on) secret.replaceChildren(); };
  // A project of the settings brings its folder along, as long as no other folder was given.
  let given = null;
  name.addEventListener('change', () => {
    const p = projects.find((q) => q.label === name.value.trim());
    if (p && (!cleanPath(draft.path) || draft.path === given)) { given = draft.path = path.value = p.path; changed('path'); look(); }
  });
  /** The project takes the name of its folder, picked or typed, until it is given another one. */
  let called = null;
  const nameIt = () => {
    const at = cleanPath(draft.path);
    if (!isFullPath(at) || (draft.name.trim() && draft.name !== called)) return;
    called = draft.name = name.value = projects.find((p) => samePath(p.path, at))?.label ?? baseName(at);
    changed('name');
  };
  const pick = button(tn('pick'), async () => {
    pick.disabled = true;
    try {
      const got = await api.chooseFolder();
      if (got) {
        draft.path = path.value = got;
        nameIt();
        changed('path');
        look();
      }
    } catch (_) { fail(tn('pickFail'), path); } finally { pick.disabled = false; }
  });

  // ---- the files to work with
  const old = h('div', { cls: 'cb-new-old', attrs: { role: 'group', 'aria-labelledby': ids('old'), hidden: true } });
  const oldSaid = h('p', { cls: 'cb-hint', attrs: { role: 'status' } });
  const say = (text) => { oldSaid.hidden = !text; setText(oldSaid, text); };
  let lookedAt = draft.seen ? cleanPath(draft.path) : null, turn = 0, looking = Promise.resolve(), unfolded = false;
  const look = () => { looking = Promise.all([looking, lookOnce()]); };
  path.addEventListener('change', () => { nameIt(); look(); });
  /** One look at the folder given. Another folder forgets what was found in the one before. */
  async function lookOnce() {
    const at = cleanPath(draft.path);
    if (at === lookedAt) return;
    const mine = ++turn;
    lookedAt = at;
    if (draft.seen || draft.reuse) { forget(draft); sought = null; crewTurn++; drawTeam(); changed('path'); }
    drawOld();
    say('');
    if (!isFullPath(at)) { say(at ? '' : x('first')); return; }
    say(x('looking'));
    let seen = null, code = null;
    try { seen = await api.look(at); } catch (e) { code = ['missing', 'refused'].includes(String(e)) ? String(e) : 'failed'; }
    // The window was closed, or another folder was given meanwhile.
    if (mine !== turn || cleanPath(draft.path) !== at || !d.isConnected) return;
    say(code ? x(code) : '');
    if (!seen) return;
    draft.seen = seen;
    takeCrew(draft, seen.crew);
    drawOld(); drawTeam(); changed('path');
    // Folders of agents given before the project count too.
    if (draft.agentDirs.length) await seek(); else sought = asked();
  }
  /** Is there already a way of working with several AIs here, or is it to be made? The three parts of it, each found or not. */
  const arch = h('div', { cls: 'cb-new-arch', attrs: { role: 'status' } }), archTitle = h('b', { attrs: { id: ids('old') } });
  function drawArch() {
    const s = standing(draft), seen = draft.seen;
    if (!s) { arch.replaceChildren(); return; }
    const own = draft.reuse?.kind === 'files', names = s.team.map((a) => (a.lead ? x('arch.lead', { name: a.name }) : a.name)).join(', ');
    const part = (on, text) => h('p', { cls: 'cb-arch-part', dataset: { on: String(!!on) }, text });
    setText(archTitle, x(s.blank ? 'arch.blank' : `arch.${s.kind}`));
    const team = s.n ? (names ? x('arch.teamN', { names, n: s.n }) : x('arch.agents', { n: s.n })) : names ? x('arch.team', { names }) : x('arch.noTeam');
    const follow = s.follow ? (seen.places.length ? x('docs', { list: placesText(seen, x('here')) }) : x('arch.follow')) : x(own ? 'arch.followOwn' : 'arch.noFollow');
    arch.replaceChildren(archTitle, part(s.who, team), part(s.rules, s.rules ? x('rules', { list: rulesText(seen, x('several')) }) : x('arch.noRules')), part(s.follow, follow),
      ...(!s.follow && !own && seen.texts?.length ? [h('p', { text: x('arch.other') })] : []));
  }
  function drawOld() {
    const seen = draft.seen;
    old.hidden = !seen;
    if (!seen) { old.replaceChildren(); return; }
    const asked = hasFollowUp(seen);
    drawArch();
    const row = (c) => {
      const m = c.mission, place = m?.sub || x('here');
      const text = m ? [m.id ? x('mission', { id: m.id }) : x('missionNoId', { place }), m.title, m.members?.length ? x('missionD', { state: t(`coord.b.st.${m.state}`), team: m.members.map((a) => a.name).join(', ') }) : m.state ? t(`coord.b.st.${m.state}`) : '']
        : [x(`${c.kind}T`), null, x(`${c.kind}D`)];
      // With nothing to go on with, new files are what happens unless the owner says otherwise.
      const on = draft.reuse ? draft.reuse.key === c.key : !asked && c.kind === 'fresh';
      const dot = h('input', { attrs: { type: 'radio', name: ids('reuse'), checked: on }, dataset: { field: 'reuse', fk: `reuse-${c.key}` }, on: { change: () => { choose(draft, c); drawOld(); old.querySelector(`[data-fk="${CSS.escape(`reuse-${c.key}`)}"]`)?.focus(); drawTeam(); changed('reuse'); seek(); } } });
      return h('label', { cls: 'cb-new-oldrow' }, dot, h('span', {}, h('b', { text: text[0] }), text[1] ? h('span', { text: text[1] }) : null, h('small', { text: text[2] })));
    };
    // A tile whose message is written again keeps the mission it was about, even when a new look would give another one.
    const choices = choicesOf(seen), kept = draft.reuse?.kind === 'mission' && !choices.some((c) => c.key === draft.reuse.key) ? [draft.reuse] : [];
    const kind = draft.reuse?.kind, m = draft.reuse?.mission;
    old.replaceChildren(...[
      arch,
      seen.closed ? h('p', { text: x('closed', { n: seen.closed }) }) : null,
      seen.more ? h('p', { text: x('more') }) : null,
      h('fieldset', { cls: 'cb-new-set' }, h('legend', { text: x('ask') }), [...kept, ...choices].map(row)),
      kind === 'files' ? files(seen) : null,
      m ? box(x('onlyM'), draft.only, (v) => { draft.only = v; }) : null,
      m && (m.members?.length || m.level) ? h('p', { cls: 'cb-hint', text: x('filled') }) : null,
    ].filter(Boolean));
  }
  /** The owner's own files: the ones found are listed, any other can be added, a whole folder too, and no name is asked of them. */
  function files(seen) {
    const list = filesLeft(draft), texts = list.filter((f) => f.kind === 'text'), ticked = (f) => draft.files.some((p) => samePath(p, f.path));
    const said = h('p', { cls: 'cb-hint', attrs: { role: 'status', hidden: true } });
    const tell = (text) => { said.hidden = !text; setText(said, text); };
    const item = (f) => {
      const c = h('input', { attrs: { type: 'checkbox' }, dataset: { fk: `file-${f.path}` }, on: { change: () => {
        if (c.checked && draft.files.length >= MAX_FILES) { c.checked = false; tell(x('tooManyFiles', { n: MAX_FILES })); return; }
        tick(draft, f.path, c.checked); tell(''); changed('reuse'); seek();
      } } });
      c.checked = ticked(f);
      return h('label', { cls: 'cb-check cb-new-box' }, c, h('span', {}, h('code', { text: f.name }), f.kind === 'rules' ? h('small', { text: ` ${x('isRules', { ai: f.ai || x('several') })}` }) : null));
    };
    const dir = (f) => {
      const c = h('input', { attrs: { type: 'checkbox' }, dataset: { fk: `dir-${f.path}` }, on: { change: () => {
        if (!tickDir(draft, f.path, c.checked)) { c.checked = false; tell(x('tooManyDirs', { n: MAX_DIRS })); return; }
        drawOld(); changed('reuse'); seek();
        [...old.querySelectorAll('[data-fk]')].find((e) => e.dataset.fk === `dir-${f.path}`)?.focus();
      } } });
      c.checked = f.on;
      return h('label', { cls: 'cb-check cb-new-box' }, c, h('span', {}, h('code', { text: f.path }), h('small', { text: ` ${x('isDir', { n: f.n })}` })));
    };
    /** After a window of Windows: the form is drawn again, and what went wrong is told in it. */
    const after = (text, key) => {
      drawOld();
      const now = old.querySelector('.cb-new-files [role="status"]');
      if (now) { now.hidden = !text; setText(now, text); }
      old.querySelector(`[data-fk="${key}"]`)?.focus();
      changed('reuse'); seek();
    };
    const addWhole = button(x('addDir'), async () => {
      addWhole.disabled = true;
      let got = null;
      try { got = await api.chooseDir(seen.folder); } catch (_) { tell(x('pickFilesFail')); addWhole.disabled = false; return; }
      if (!d.isConnected || draft.seen !== seen) return;
      if (!got) { addWhole.disabled = false; return; }
      const text = got.state !== 'ok' ? x(`dir.${got.state}`, { name: got.path }) : addDir(draft, got) ? '' : x('tooManyDirs', { n: MAX_DIRS });
      after(text, 'add-dir');
    }, { ic: 'plus', key: 'add-dir' });
    const add = button(x('addFile'), async () => {
      add.disabled = true;
      let got = [];
      try { got = await api.chooseFiles(seen.folder); } catch (_) { tell(x('pickFilesFail')); add.disabled = false; return; }
      if (!d.isConnected || draft.seen !== seen) return;
      const ok = got.filter((f) => f.state === 'ok'), bad = got.filter((f) => f.state !== 'ok');
      let full = false;
      for (const f of ok) {
        if (!filesToTick(seen, draft.added).some((o) => samePath(o.path, f.path))) draft.added.push(f.path);
        if (draft.files.some((p) => samePath(p, f.path))) continue;
        if (draft.files.length < MAX_FILES) tick(draft, f.path, true); else full = true;
      }
      unfolded ||= ok.some((f) => texts.some((o) => samePath(o.path, f.path)));
      after([...bad.map((f) => x(`file.${f.state}`, { name: baseName(f.path) })), full ? x('tooManyFiles', { n: MAX_FILES }) : null].filter(Boolean).join(' '), 'add-file');
    }, { ic: 'plus', key: 'add-file' });
    return h('fieldset', { cls: 'cb-new-set cb-new-files' }, h('legend', { text: x('yours') }), h('p', { cls: 'cb-hint', text: x('yoursHint') }),
      draft.dirs.map(dir), list.filter((f) => f.kind !== 'text').map(item),
      texts.length ? h('details', { attrs: { open: unfolded || texts.some(ticked) }, on: { toggle: (e) => { unfolded = e.target.open; } } }, h('summary', { text: x('texts', { n: texts.length }) }), h('div', { cls: 'cb-new-texts' }, texts.map(item))) : null,
      h('div', { cls: 'cb-btnrow' }, add, addWhole), said, box(x('only'), draft.only, (v) => { draft.only = v; }));
  }

  // ---- team
  const rows = h('div', { cls: 'cb-new-team' }), fromFiles = h('p', { cls: 'cb-hint', text: tn('crewFound') }), adds = h('div', { cls: 'cb-new-adds' });
  const shown = (m) => m.name.trim() || tn('unnamed'), mine = () => { draft.mine = true; changed('team'); };
  // What the files say of the team is read again each time files or folders are added to the project.
  let crewTurn = 0, sought = null, seeking = Promise.resolve();
  const also = () => { const own = draft.reuse?.kind === 'files'; return { files: own ? draft.files : [], dirs: own ? dirsOf(draft) : [], agentDirs: draft.agentDirs }; };
  const asked = () => JSON.stringify([cleanPath(draft.path), also()]);
  function seek() {
    const key = asked(), at = cleanPath(draft.path), base = isFullPath(at) ? at : '', turn = ++crewTurn;
    if (key === sought || (!base && !draft.agentDirs.length)) return seeking;
    sought = key;
    seeking = (async () => {
      let crew = null;
      try { crew = await api.lookAgents(base, also()); } catch (_) { if (turn === crewTurn) sought = null; return; }
      if (turn !== crewTurn || !d.isConnected) return;
      takeCrew(draft, crew); drawArch(); drawTeam(); changed(null);
    })();
    return seeking;
  }
  const crewSaid = h('p', { cls: 'cb-hint', attrs: { role: 'status', hidden: true } });
  const sayCrew = (text) => { crewSaid.hidden = !text; setText(crewSaid, text); };
  const agentDirs = h('div', { cls: 'cb-new-dirs' });
  /** Agents kept anywhere else on this computer. */
  const addAgents = button(tn('addAgents'), async () => {
    addAgents.disabled = true;
    try {
      const got = await api.chooseDir(draft.seen?.folder ?? cleanPath(draft.path));
      if (!got || !d.isConnected) return;
      // A folder of agents does not have to be one that could be followed: only what is out of reach is refused.
      if (['gone', 'refused'].includes(got.state)) { sayCrew(x(`dir.${got.state}`, { name: got.path })); return; }
      const before = new Set((draft.crew?.agents ?? []).map((a) => a.id)), known = draft.agentDirs.some((p) => samePath(p, got.path));
      if (!known) draft.agentDirs.push(got.path);
      await seek();
      const n = (draft.crew?.agents ?? []).filter((a) => !before.has(a.id)).length;
      if (!n && !known) { draft.agentDirs = draft.agentDirs.filter((p) => p !== got.path); sought = asked(); }
      sayCrew(tn(n ? 'agentsGot' : 'agentsNone', { n })); drawTeam();
    } catch (_) { sayCrew(x('pickFilesFail')); } finally { addAgents.disabled = false; addAgents.focus(); }
  }, { ic: 'plus', key: 'add-agents' });
  const unfoldedFor = new Set();
  /** The agents of an AI, under its row: those of the project, then those the owner has in every project, folded. */
  function agentsUnder(m) {
    const all = agentsOf(draft, m);
    if (!all.length) return null;
    const part = (list, title, key) => {
      const count = h('span'), onNow = () => list.filter((a) => isOn(draft, a)).length, every = button('', () => {
        const room = pickAgents(draft, list, onNow() < list.length);
        sayCrew(room ? '' : tn('tooManyAgents', { n: MAX_AGENTS })); drawTeam(`all-${key}-${m.id}`); changed('team');
      }, { cls: 'cb-new-every', key: `all-${key}-${m.id}` });
      const told = () => { const on = onNow(); setText(count, tn(title, { on, n: list.length })); setText(every, tn(on < list.length ? 'allOn' : 'allOff')); };
      const item = (a) => {
        const c = h('input', { attrs: { type: 'checkbox' }, dataset: { fk: `agent-${a.id}` }, on: { change: () => {
          const ok = pickAgents(draft, [a], c.checked);
          if (!ok) c.checked = false;
          sayCrew(ok ? '' : tn('tooManyAgents', { n: MAX_AGENTS })); told(); changed('team');
        } } });
        c.checked = isOn(draft, a);
        return h('label', { cls: 'cb-check cb-new-agent', attrs: { title: [a.about, a.from].filter(Boolean).join('\n') } }, c, h('span', {}, h('b', { text: a.name }), a.leads ? h('em', { text: tn('agentLeads') }) : null, a.about ? h('small', { text: a.about }) : null));
      };
      told();
      return { count, every: list.length > 1 ? every : null, grid: h('div', { cls: 'cb-new-agents', dataset: { scroll: `${key}-${m.id}` } }, list.map(item)) };
    };
    const own = all.filter((a) => a.scope !== 'user'), everywhere = all.filter((a) => a.scope === 'user'), box = h('div', { cls: 'cb-new-crew', attrs: { role: 'group', 'aria-label': tn('agentsOf', { name: shown(m) }) } });
    if (own.length) {
      const p = part(own, 'agents', 'own'), at = placesOf(own);
      box.append(h('div', { cls: 'cb-new-crewhead' }, h('span', {}, p.count, ' ', h('small', { text: tn('agentsIn', { list: [...at.slice(0, 3), ...(at.length > 3 ? ['…'] : [])].join(', ') }) })), p.every ?? ''), p.grid);
    }
    if (everywhere.length) {
      const p = part(everywhere, 'personal', 'all'), key = m.id;
      box.append(h('details', { attrs: { open: unfoldedFor.has(key) || everywhere.some((a) => isOn(draft, a)) }, on: { toggle: (e) => { if (e.target.open) unfoldedFor.add(key); else unfoldedFor.delete(key); } } }, h('summary', {}, p.count), h('div', { cls: 'cb-new-crewhead' }, h('small', { text: tn('personalHint') }), p.every ?? ''), p.grid));
    }
    return box;
  }
  function drawAdds() {
    const n = new Map(absent(draft)), others = [...new Set((draft.crew?.agents ?? []).map((a) => a.ai))].filter((a) => a && !KNOWN_AIS.includes(a));
    adds.replaceChildren(...[...KNOWN_AIS, ...others].map((a) => button(n.has(a) ? tn('withAgents', { name: a, n: n.get(a) }) : a, () => { addMember(draft, a); drawTeam(); changed('team'); }, { ic: 'plus', key: `add-${a}`, attrs: { 'aria-label': tn('add', { name: n.has(a) ? tn('withAgents', { name: a, n: n.get(a) }) : a }) } })),
      button(tn('addOther'), () => { addMember(draft); drawTeam(); changed('team'); [...rows.querySelectorAll('.cb-new-name')].pop()?.focus(); }, { ic: 'plus', key: 'add-other' }));
    agentDirs.hidden = !draft.agentDirs.length;
    agentDirs.replaceChildren(...draft.agentDirs.map((p) => h('div', {}, icon('file'), h('code', { text: p }), button('', () => { draft.agentDirs = draft.agentDirs.filter((o) => o !== p); sayCrew(''); drawTeam(); seek(); addAgents.focus(); }, { ic: 'cross', cls: 'cb-iconbtn', attrs: { 'aria-label': tn('remove', { name: p }) } }))));
  }
  function drawTeam(focus = null) {
    for (const f of faces) f.dispose();
    faces = [];
    // Drawn again while the owner is in it: the place, the selection and the scroll stay.
    const was = [rows, adds].some((e) => e.contains(document.activeElement)) ? document.activeElement : null, place = was?.type === 'text' ? [was.selectionStart, was.selectionEnd] : null;
    const tops = new Map([...rows.querySelectorAll('[data-scroll]')].map((e) => [e.dataset.scroll, e.scrollTop]));
    focus ??= was?.dataset.fk ?? null;
    fromFiles.hidden = !isFound(draft);
    drawAdds();
    rows.replaceChildren(...draft.team.flatMap((m) => {
      const face = h('div', { cls: 'cb-face', attrs: { 'aria-hidden': 'true' } });
      const f = mountFace(face, FACE[m.base] ?? 'minimal'); f.set('idle'); faces.push(f);
      const isLead = m.id === draft.lead;
      const role = h('input', { cls: 'cb-new-role', attrs: { type: 'text', autocomplete: 'off', placeholder: tn('role'), 'aria-label': tn('roleOf', { name: shown(m) }), value: m.role }, dataset: { fk: `role-${m.id}` }, on: { input: (e) => { m.role = e.target.value; mine(); } } });
      const lead = button(tn(isLead ? 'lead' : 'makeLead'), () => { draft.lead = m.id; drawTeam(`lead-${m.id}`); mine(); }, { cls: isLead ? 'is-on' : '', key: `lead-${m.id}`, attrs: { 'aria-pressed': String(isLead), 'aria-label': tn('makeLeadOf', { name: shown(m) }) } });
      const drop = button('', () => { removeMember(draft, m.id); drawTeam(`lead-${draft.lead}`); changed('team'); }, { ic: 'cross', cls: 'cb-iconbtn', attrs: { 'aria-label': tn('remove', { name: shown(m) }), disabled: draft.team.length < 2 } });
      const who = m.custom ? h('input', { cls: 'cb-new-name', attrs: { type: 'text', autocomplete: 'off', maxlength: 40, placeholder: tn('aiName'), 'aria-label': tn('aiName'), value: m.name }, dataset: { field: `ai-${m.id}`, fk: `name-${m.id}` },
        on: { change: () => drawTeam(), input: (e) => {
          m.name = e.target.value; draft.mine = true; changed(`ai-${m.id}`);
          role.setAttribute('aria-label', tn('roleOf', { name: shown(m) })); lead.setAttribute('aria-label', tn('makeLeadOf', { name: shown(m) })); drop.setAttribute('aria-label', tn('remove', { name: shown(m) }));
        } } }) : h('b', { text: m.name });
      return [h('div', { cls: 'cb-new-ai' }, face, who, role, lead, drop), agentsUnder(m)].filter(Boolean);
    }));
    for (const e of rows.querySelectorAll('[data-scroll]')) e.scrollTop = tops.get(e.dataset.scroll) ?? 0;
    const now = focus && [...form.querySelectorAll('[data-fk]')].find((e) => e.dataset.fk === focus);
    if (!now) return;
    now.focus();
    if (place && now.type === 'text') now.setSelectionRange(...place);
  }

  // ---- level
  const why = h('p', { cls: 'cb-hint', attrs: { 'aria-live': 'polite' } });
  const levels = Object.fromEntries(LEVELS.map((l) => {
    const tag = h('em', { text: tn('suggested') }), docs = h('small');
    return [l, { tag, docs, el: h('button', { cls: 'cb-new-lv', attrs: { type: 'button' }, on: { click: () => { draft.level = l; changed('level'); } } }, h('b', {}, tn(`lv.${l}`), tag), h('span', { text: tn(`lv.${l}T`) }), docs) }];
  }));

  // ---- what is said at the bottom of the window: a toast of the page stays behind a modal window
  const error = h('p', { cls: 'cb-error', attrs: { role: 'alert', id: ids('error'), hidden: true } });
  const said = h('p', { cls: 'cb-hint cb-new-kept', text: tn(draft.edit ? 'keptEdit' : 'kept') });
  const fieldOf = (key) => form.querySelector(`[data-field="${key}"]:checked`) ?? form.querySelector(`[data-field="${key}"]`) ?? (key === 'team' ? adds.querySelector('button') : null);
  function fail(text, at) {
    clearError();
    error.hidden = false; setText(error, text);
    if (at) { errorOn = at; at.setAttribute('aria-invalid', 'true'); at.setAttribute('aria-describedby', ids('error')); at.focus(); }
  }
  function clearError() { error.hidden = true; setText(error, ''); errorOn?.removeAttribute('aria-invalid'); errorOn?.removeAttribute('aria-describedby'); errorOn = null; }

  function changed(from) {
    const { level, why: reason } = suggestLevel(draft), chosen = levelOf(draft), mine = ['files', 'mission'].includes(draft.reuse?.kind);
    for (const l of LEVELS) {
      const v = levels[l];
      v.el.setAttribute('aria-pressed', String(l === chosen)); v.el.classList.toggle('is-on', l === chosen); v.tag.hidden = l !== level;
      // The number of documents follows the level only when new ones are created.
      setText(v.docs, mine ? '' : tn(`lv.${l}D`)); v.docs.hidden = mine;
    }
    setText(why, tn(`why.${reason}`));
    drawSecret();
    if (from) clearError();
  }
  function fill() { for (const [k, e] of Object.entries(all)) e.value = draft[k]; drawOld(); drawTeam(); clearError(); changed(null); }

  async function create() {
    if (busy) return;
    busy = true; go.disabled = true;
    try {
      // A folder typed just before: what it has is known first.
      look();
      await looking;
      await seeking;
      if (!d.isConnected) return;
      const [bad] = problems(draft);
      if (bad) { go.disabled = false; fail(tn(bad.key), fieldOf(bad.field)); return; }
      if (tooLong(draft)) { go.disabled = false; fail(tn('tooLong'), what); return; }
      clearError();
      const made = await api.create(askOf(draft, { root: config?.root ?? '' }));
      done = true;
      if (d.isConnected) d.close();
      onCreated(made);
    } catch (e) {
      const code = Object.hasOwn(REFUSED, String(e)) ? String(e) : 'busy';
      go.disabled = false;
      if (d.isConnected) fail(tn(`err.${code}`), REFUSED[code] && fieldOf(REFUSED[code]));
    } finally { busy = false; go.disabled = false; }
  }

  // ---- window
  const go = button(tn(draft.edit ? 'save' : 'create'), create, { cls: 'is-accent', key: 'create' });
  const form = h('div', { cls: 'cb-new-form' },
    field('name', name), projects.length ? h('datalist', { attrs: { id: ids('projects') } }, projects.map((p) => h('option', { attrs: { value: p.label } }))) : null,
    h('div', { cls: 'cb-new-path' }, field('path', path), pick), secret, oldSaid, old, field('what', what),
    h('fieldset', { cls: 'cb-new-set' }, h('legend', { text: tn('team') }), h('p', { cls: 'cb-hint', text: tn('teamHint') }), fromFiles, rows, adds, h('div', { cls: 'cb-btnrow' }, addAgents), agentDirs, crewSaid),
    h('fieldset', { cls: 'cb-new-set' }, h('legend', { text: tn('level') }), h('div', { cls: 'cb-new-lvs' }, LEVELS.map((l) => levels[l].el)), why),
    h('details', { attrs: { open: !!(draft.notes || draft.limits || draft.checks) } }, h('summary', { text: tn('more') }), field('notes', notes), field('limits', limits), field('checks', checks)));
  const d = h('dialog', { cls: 'cb-dialog cb-new', attrs: { 'aria-labelledby': ids('title') }, on: { close: () => { for (const f of faces) f.dispose(); d.remove(); onClose(); if (!done) opener?.focus?.(); } } },
    h('header', {}, h('h2', { text: draft.edit ? tn('titleEdit', { id: draft.edit.id }) : tn('title'), attrs: { id: ids('title') } }), button('', () => d.close(), { ic: 'cross', cls: 'cb-iconbtn', attrs: { 'aria-label': t('coord.close') } })),
    h('p', { cls: 'cb-hint cb-new-intro', text: tn('intro') }), form,
    h('footer', {}, error, said, button(tn('cancel'), () => d.close()),
      draft.edit ? null : button(tn('reset'), () => { Object.assign(draft, newDraft()); given = null; lookedAt = ''; turn++; crewTurn++; sought = null; unfolded = false; unfoldedFor.clear(); sayCrew(''); secret.replaceChildren(); say(x('first')); fill(); name.focus(); }), go));
  host.append(d);
  say(cleanPath(draft.path) ? '' : x('first'));
  fill();
  d.showModal();
  look();
  // A form that was kept: its agents may have changed since.
  if (draft.seen) seek();
  name.focus();
  return d;
}
