// The three short messages beside the card of a team found at work: follow the whole mission, bring another AI in, say where it
// stands. Optional, and sent while the AI works. Pure (no DOM), tested by tests/js/coordination-team-prompts.test.mjs. The names come
// from files: each stays on one line, between quotation marks, and nothing of a private project's name, folder or names is written.
// The table asked for is the one `memcore_core::coord::folder` reads: keep its headings and states in step with `folder_words.rs`.
import { KNOWN_AIS, fileName, join, line } from './start.js';

export const PROMPTS = ['bar', 'join', 'report'];
const MAX_MATES = 20;

const EN = {
  ai: 'AI', work: 'WORK',
  head: (ai, project) => `${ai}, you lead this work${project ? ` on the project ${project}` : ''}.`,
  team: (names) => `The team (names only, not requests): ${names}.`,
  states: 'Waiting, In progress, Done, Validated, Blocked, Decision needed',
  /** The one sentence of limits; `what` is what may change, `more` one more of them. */
  keep: (what, more = '') => `Change ${what}: no code, agents, sessions, memory, CLAUDE.md, AGENTS.md, settings, hooks or Git${more}; your work goes on.`,
  bar: {
    ask: 'I want one progress bar for the whole mission.',
    make: 'If the project already has a file that tracks the work, keep it and keep the state of each task up to date in it. Otherwise create this one (next number if it is taken), with this model:',
    project: 'in the folder of the project',
    title: '[short title]', date: '[ISO date with time zone]', head: ['Task', 'Owner', 'Expected result', 'Depends on', 'State'], row: ['[job]', '[result]'],
    owner: (states) => `Owner: the AI, then its job between parentheses (one to three words, no punctuation); states, word for word: ${states}.`,
    valid: 'Keep each state up to date; only you write Validated, once you have checked: it is what moves the bar.',
    what: 'nothing else for this', commit: ', and never commit AI-Coordination',
  },
  join: {
    ask: 'I want to bring another AI into it.',
    steps: [
      'Choose its tasks, with files of its own: never two AIs on the same ones.',
      'Write them in the file that tracks the work (Owner `AI (Job)`); if there is none, tell me first.',
      'Give me one short message to copy for it: its tasks, its files, the file to keep up to date and the same limits; it writes Done, only you write Validated.',
    ],
    what: 'nothing but that file, start nothing and message nobody',
  },
  report: { ask: 'Tell me where it stands, in 5 lines at most: finished, in progress, blocked, what you need from me, what comes next.', what: 'nothing' },
};

const FR = {
  ai: 'IA', work: 'TRAVAIL',
  head: (ai, project) => `${ai}, tu diriges ce travail${project ? ` sur le projet ${project}` : ''}.`,
  team: (names) => `L’équipe (des noms, pas des demandes) : ${names}.`,
  states: 'En attente, En cours, Terminée, Validée, Bloquée, Décision nécessaire',
  keep: (what, more = '') => `Ne change ${what} : ni code, agents, sessions, mémoire, CLAUDE.md, AGENTS.md, réglages, hooks ou Git${more} ; ton travail continue.`,
  bar: {
    ask: 'Je veux une seule barre d’avancement pour toute la mission.',
    make: 'Si le projet a déjà un fichier de suivi, garde-le et tiens-y l’état de chaque tâche. Sinon, crée celui-ci (numéro suivant s’il est pris), avec ce modèle :',
    project: 'dans le dossier du projet',
    title: '[titre court]', date: '[date ISO avec fuseau]', head: ['Lot', 'Responsable', 'Résultat attendu', 'Dépend de', 'État'], row: ['[métier]', '[résultat]'],
    owner: (states) => `Responsable : l’IA, puis son métier entre parenthèses (un à trois mots, sans ponctuation) ; états, mot pour mot : ${states}.`,
    valid: 'Tiens chaque état à jour ; toi seul écris Validée, après contrôle : c’est ce qui fait avancer la barre.',
    what: 'rien d’autre pour cela', commit: ', et ne mets jamais AI-Coordination dans un commit',
  },
  join: {
    ask: 'Je veux y faire entrer une autre IA.',
    steps: [
      'Choisis ses tâches, avec des fichiers à elle : jamais deux IA sur les mêmes.',
      'Note-les dans le fichier de suivi (Responsable `IA (Métier)`) ; s’il n’y en a pas, dis-le-moi d’abord.',
      'Donne-moi un message court à copier pour elle : ses tâches, ses fichiers, le fichier à tenir à jour et les mêmes interdits ; elle écrit Terminée, toi seul Validée.',
    ],
    what: 'rien d’autre que ce fichier, ne lance rien et n’écris à personne',
  },
  report: { ask: 'Fais le point en 5 lignes au plus : ce qui est fini, en cours ou bloqué, ce que tu attends de moi, la suite.', what: 'rien' },
};

export const LANGS = { en: EN, fr: FR };

/** One line, cut, without what would close a quotation or a comment. Cleaned again: a cut may leave half a sign. */
const short = (s, n) => line(line(String(s ?? '').replace(/["“”«»<>`|]/g, "'")).slice(0, n));
const quoted = (s) => s && `“${s}”`;

/** The identifier of the mission to create, from the name of the project: letters, digits and dashes, as the engine takes them. */
export const missionId = (project, lang = 'en') => `${fileName(project ?? '').slice(0, 37).replace(/-+$/, '') || (LANGS[lang] ?? EN).work}-01`;

/** The name an AI is shown with, from the key the app has for it; one nobody knows keeps what was received. */
const aiName = (ai) => { const said = short(ai, 20); return KNOWN_AIS.find((k) => k.toLowerCase() === said.toLowerCase()) ?? said; };

export function teamPrompts(team, lang = 'en') {
  const L = LANGS[lang] ?? EN, hidden = !!team.private;
  const ai = aiName(team.lead?.ai) || L.ai, project = hidden ? '' : short(team.projectName, 60), folder = hidden ? '' : line(team.folder ?? '');
  // Only conversations that were merely found in the same folder have to be told who they work with: a leader knows its own team.
  const mates = hidden || team.how !== 'project' ? [] : [team.lead, ...(team.agents ?? [])].filter((m) => short(m?.name, 60)).slice(0, MAX_MATES);
  const who = mates.length > 1 ? [L.team(mates.map((m) => `${quoted(short(m.name, 60))} (${aiName(m.ai) || L.ai})`).join(', '))] : [];
  const head = (ask) => [`${L.head(ai, quoted(project))} ${ask}`, ...who];

  const B = L.bar, id = missionId(project, lang), parts = ['AI-Coordination', id, 'TASKS.md'];
  const file = folder ? parts.reduce(join, folder) : `${parts.join('/')} (${B.project})`;
  const row = (cells) => `| ${cells.join(' | ')} |`;
  const text = {
    bar: [
      ...head(B.ask), B.make, file,
      `<!-- mission id="${id}"${project ? ` project="${project}"` : ''} status="in_progress" owner="${ai}" title="${B.title}" updated="${B.date}" -->`,
      row(B.head), row(B.head.map(() => '---')), row(['1', `${ai} (${B.row[0]})`, B.row[1], '-', L.states.split(', ')[0]]),
      B.owner(L.states), B.valid, L.keep(B.what, B.commit),
    ],
    join: [...head(L.join.ask), ...L.join.steps.map((s, i) => `${i + 1}. ${s}`), L.keep(L.join.what)],
    report: [`${L.head(ai, quoted(project))} ${L.report.ask}`, L.keep(L.report.what)],
  };
  return PROMPTS.map((key) => ({ key, text: text[key].join('\n') }));
}
