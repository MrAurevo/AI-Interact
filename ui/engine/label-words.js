// Words written on the map: project labels, context gauge and scan results. English by default; the page gives the ones of the user's language.
export const WORDS = {
  mems: (n) => `${n} ${n === 1 ? 'memory' : 'memories'}`,
  sessions: (n) => `${n} ${n === 1 ? 'session' : 'sessions'}`,
  none: 'no memories',
  gone: 'folder gone',
  scratch: 'Sessions without folder',
  context: (agent) => `${agent ? `${agent} ` : ''}CONTEXT`,   // `agent`: its name in capitals, when several are live
  noSession: 'no session',
  compacted: 'COMPACTED',
  scan: {
    findings: (tools, n) => `${tools.join(', ')}: ${n} ${n === 1 ? 'finding' : 'findings'}`,
    clean: (tools) => `${tools.join(', ')}: clean`,
  },
};

/** Second line of a project label: "3 memories", "no memories", then whether its folder is gone from disk. */
export const countLine = (g, w = WORDS) => (g.empty ? w.none : w.mems(g.count)) + (g.missing ? ` · ${w.gone}` : '');
