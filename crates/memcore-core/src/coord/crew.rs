//! The team people already have: the one written in a text they use (a list, a table, headings under "Team", "Agents", "Who does
//! what"), put together with the agents that have a file (`agents`). Who leads, which AIs take part, and which agents each of them
//! has. What is not clear is offered, never taken for sure. Pure: texts in, facts out; the disk is in `src-tauri/src/coord_crew.rs`.
use super::agents::{self, ai_of, ais_in, is_role, key, labelled, leads, line_of, words, Def};
use super::folder_words as w;
use super::own::heading;
use super::privacy::Privacy;
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

const MAX_AGENTS: usize = 120;
const MAX_AIS: usize = 12;
const MAX_NAME: usize = 60;
const MAX_ABOUT: usize = 160;

/// Somebody a text speaks of.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Said {
    pub name: String,
    pub about: String,
    pub ai: Option<String>,
    /// It is the AI itself ("Codex: reviews"), not an agent of it.
    pub itself: bool,
    pub leads: bool,
    /// Nothing else can be meant.
    pub sure: bool,
    /// The file it is described in, as its text names it: its `key`.
    pub file: Option<String>,
}

struct R {
    item: Regex,
    told: Regex,
    path: Regex,
    import: Regex,
}
fn r() -> &'static R {
    static X: OnceLock<R> = OnceLock::new();
    X.get_or_init(|| {
        let re = |s: &str| Regex::new(s).unwrap();
        R {
            item: re(r"^(\s*)(?:[-*+•–]|\d{1,3}[.)])\s+(.+)$"),
            told: re(r"\b(?:tu es|vous etes|you are|you're|agis comme|act as)\s+(?:(?:un|une|le|la|the|an?|our|notre)\s+|l')?(orchestr\w+|coordinat\w+|pilote|chef|lead\b|supervis\w+)"),
            path: re(r"([\w.@~/\\-]+)\.(?:md|mdx|mdc|txt|toml|json|ya?ml)\b"),
            import: re(r"(?:^|\s)@([\w./~-]+\.(?:md|mdx|mdc|txt))\b"),
        }
    })
}

/// The other files a text asks to read with it (`@docs/team.md`), as it writes them.
pub fn imports(text: &str) -> Vec<String> {
    super::folder::lines(text).flat_map(|l| r().import.captures_iter(l).map(|c| c[1].to_string()).collect::<Vec<_>>()).take(20).collect()
}
/// A text whose name says that it holds the team.
pub fn is_team_text(stem: &str) -> bool {
    const TEAM: [&str; 20] = [
        "equipe", "equipes", "team", "agents", "agent", "subagents", "roles", "role", "personas", "crew", "participants", "intervenants", "coordination", "binome", "orchestration", "orchestrateur", "orchestrator", "organisation",
        "organization", "responsabilites",
    ];
    words(stem).iter().any(|x| TEAM.contains(&x.as_str()))
}

/// A heading that announces who takes part. "Rules for agents" speaks to them instead.
fn is_team(h: &str) -> bool {
    const TEAM: [&str; 20] = [
        "equipe", "equipes", "team", "teams", "agents", "subagents", "personas", "participants", "participantes", "intervenants", "specialistes", "specialists", "roles", "crew", "membres", "members", "droids", "ias", "ais", "assistants",
    ];
    const NOT: [&str; 31] = [
        "instructions", "regles", "regle", "rules", "rule", "guide", "guidelines", "consignes", "setup", "configuration", "config", "create", "creer", "creation", "workflow", "workflows", "permissions", "notes", "how", "comment", "md",
        "communication", "limits", "limites", "tools", "outils", "commands", "commandes", "files", "fichiers", "hooks",
    ];
    let f = words(h);
    if f.is_empty() || f.len() > 8 || f.iter().any(|x| NOT.contains(&x.as_str())) {
        return false;
    }
    if matches!(f.join(" ").as_str(), "qui fait quoi" | "who does what" | "ia" | "les ia" | "les modeles" | "modeles d ia" | "ai" | "ai models") {
        return true;
    }
    let at = f.iter().position(|x| TEAM.contains(&x.as_str()));
    at.is_some_and(|i| f[..i].iter().all(|x| !matches!(x.as_str(), "for" | "pour" | "to" | "aux" | "with" | "avec")))
}

/// Words that stand as a label or a chapter where a name could be.
fn is_label(name: &str) -> bool {
    const LABELS: [&str; 74] = [
        "role", "roles", "mission", "missions", "description", "objectif", "objectifs", "goal", "goals", "fichier", "fichiers", "file", "files", "outil", "outils", "tool", "tools", "modele", "model", "responsabilite", "responsabilites",
        "responsibility", "responsibilities", "quand", "when", "entree", "entrees", "sortie", "sorties", "input", "inputs", "output", "outputs", "regle", "regles", "rule", "rules", "workflow", "process", "processus", "communication",
        "format", "exemple", "exemples", "example", "examples", "note", "notes", "important", "attention", "warning", "usage", "overview", "setup", "installation", "commandes", "commands", "limites", "limits", "etapes", "steps", "build",
        "style", "structure", "contexte", "context", "livrable", "livrables", "ordre", "order", "priorite", "priorites", "priority", "total",
    ];
    words(name).first().is_none_or(|x| LABELS.contains(&x.as_str()))
}
/// A sentence that tells what to do, not a name.
fn is_order(name: &str) -> bool {
    const FIRST: [&str; 62] = [
        "always", "never", "use", "run", "do", "don", "keep", "follow", "write", "read", "make", "check", "ask", "avoid", "prefer", "ensure", "no", "not", "if", "before", "after", "each", "every", "all", "any", "ne", "toujours",
        "jamais", "utilise", "utiliser", "utilisez", "lance", "lancer", "lis", "lire", "ecris", "ecrire", "respecte", "respecter", "pas", "si", "avant", "apres", "chaque", "tous", "toutes", "aucun", "aucune", "verifie", "verifier",
        "demande", "demander", "evite", "eviter", "garde", "garder", "il", "on", "ce", "this", "it", "pour",
    ];
    words(name).first().is_some_and(|x| FIRST.contains(&x.as_str()))
}
/// Only the name of an AI, with what people add to it: "Claude Code", "Opus 5.6", "Codex CLI", "l'IA Gemini".
fn only_ai(s: &str) -> Option<&'static str> {
    const SMALL: [&str; 20] = ["code", "cli", "ia", "ai", "agent", "l", "la", "le", "the", "pro", "flash", "max", "mini", "high", "app", "chat", "desktop", "session", "modele", "model"];
    let ai = ai_of(s)?;
    (ais_in(s).len() == 1 && words(s).iter().all(|x| ai_of(x).is_some() || SMALL.contains(&x.as_str()) || x.chars().next().is_some_and(|c| c.is_ascii_digit()))).then_some(ai)
}
/// "Claude 2" is another session than "Claude"; "Opus 5.6" is not.
fn shown_ai(s: &str, ai: &str) -> String {
    match words(s).as_slice() {
        [n, d] if n.as_str() == ai.to_lowercase() && d.len() <= 2 && d.bytes().all(|b| b.is_ascii_digit()) => format!("{ai} {d}"),
        _ => ai.to_string(),
    }
}
/// What leads, said in the first words of a role: "orchestrateur, relit tout".
fn leads_first(about: &str) -> bool {
    let first = about.split([',', ';', '.', '(', ':']).next().unwrap_or("");
    words(first).len() <= 5 && leads(first)
}

/// A name and what follows it in a line, with whether the name stands out from the text.
fn cut(s: &str) -> (String, String, bool) {
    let s = s.trim().trim_start_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '*' | '`' | '@' | '[' | '_')).trim();
    let clean = |x: &str| x.trim().trim_matches(['*', '`', '_', ':', ' ', '"']).trim().to_string();
    let after = |x: &str| x.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '-' | '–' | '—' | '→' | '=' | '>' | '*' | '|')).trim().to_string();
    for q in ["**", "__", "`"] {
        if let Some((n, rest)) = s.strip_prefix(q).and_then(|x| x.split_once(q)) {
            // "**Dev** (front) : …": what is between brackets belongs to the name.
            let (more, rest) = match rest.trim_start().strip_prefix('(').and_then(|x| x.split_once(')')) {
                Some((p, x)) => (format!(" ({p})"), x),
                None => (String::new(), rest),
            };
            return (clean(n) + &more, after(rest), true);
        }
    }
    if let Some((n, rest)) = s.strip_prefix('[').and_then(|x| x.split_once("](")) {
        return (clean(n), after(rest.split_once(')').map_or("", |x| x.1)), true);
    }
    let tagged = s.starts_with('@');
    let s = s.trim_start_matches('@');
    let at = [": ", " — ", " – ", " - ", " → ", " -> ", " => ", " = "].iter().filter_map(|p| s.find(p).map(|i| (i, p.len()))).min();
    let (n, rest) = match at {
        Some((i, l)) => (&s[..i], &s[i + l..]),
        None => (s.strip_suffix(':').unwrap_or(s), ""),
    };
    let one = !n.trim().contains(' ') && n.contains(['-', '_']);
    (clean(n), rest.trim().to_string(), tagged || one)
}

/// Who a line, a cell or a heading speaks of. `firm`: under a heading that can only announce a team.
fn subject(s: &str, firm: bool) -> Option<Said> {
    let (raw, rest, marked) = cut(s);
    let (name, paren) = w::name_role(&raw);
    let f = w::fold(&name);
    let name = ["le ", "la ", "les ", "l'", "un ", "une ", "the ", "a ", "an "].iter().find(|a| f.starts_with(**a) && f.len() > a.len()).map_or(name.clone(), |a| name.chars().skip(a.chars().count()).collect());
    if name.is_empty() || words(&name).len() > 5 || name.chars().count() > MAX_NAME || is_label(&name) || is_order(&name) {
        return None;
    }
    let file = r().path.captures(s).map(|c| key(c[1].rsplit(['/', '\\']).next().unwrap_or("").trim_end_matches(".agent")));
    let paren_ai = paren.as_deref().and_then(only_ai);
    let about = if rest.is_empty() { paren.clone().filter(|_| paren_ai.is_none()).unwrap_or_default() } else { rest.clone() };
    let lead = leads(&name) || paren.as_deref().is_some_and(leads);
    let out = |name: String, about: &str, ai: Option<String>, itself: bool, leads: bool, sure: bool| Some(Said { name, about: line_of(about, MAX_ABOUT), ai, itself, leads, sure, file: file.clone() });
    if let Some(ai) = only_ai(&name) {
        let about = paren.clone().filter(|p| !p.is_empty() && paren_ai.is_none()).map_or(about.clone(), |p| if rest.is_empty() { p } else { format!("{p}, {rest}") });
        return out(shown_ai(&name, ai), &about, Some(ai.into()), true, lead || leads_first(&about), true);
    }
    // "Développeur : Codex", "Orchestrator → Claude (opus), plans the work".
    let first = rest.split([',', ';', '(']).next().unwrap_or("").split(". ").next().unwrap_or("").trim_end_matches('.').split(" — ").next().unwrap_or("").split(" - ").next().unwrap_or("").trim().trim_matches(['*', '`']);
    if let Some(ai) = only_ai(first) {
        return out(shown_ai(first, ai), &name, Some(ai.into()), true, lead, true);
    }
    let inner = rest.rsplit_once('(').and_then(|(_, x)| x.split_once(')')).and_then(|(x, _)| only_ai(x));
    let ai = paren_ai.or_else(|| ai_of(&name)).or(inner).map(String::from);
    let sure = ai.is_some() || lead || is_role(&name) || (firm && marked && !about.is_empty()) || (firm && is_role(about.split([',', '.', ';']).next().unwrap_or("")));
    if !sure && (!firm || about.is_empty() || words(&name).len() > 2 || !(marked || name.starts_with(char::is_uppercase))) {
        return None;
    }
    out(line_of(&name, MAX_NAME), &about, ai, false, lead, sure)
}

/// What a line under somebody adds: what it does, with which AI, in which file.
fn detail(x: &mut Said, l: &str) {
    if let Some(v) = labelled(l, &["ia", "ai", "modele", "model", "outil", "tool", "moteur", "llm"]) {
        x.ai = x.ai.take().or_else(|| ai_of(&v).map(String::from));
    } else if let Some(v) = labelled(l, &["role", "mission", "description", "objectif", "goal", "responsabilite", "responsabilites", "responsibility", "responsibilities"]) {
        x.about = line_of(&v, MAX_ABOUT);
    } else if let Some(v) = labelled(l, &["fichier", "file", "prompt", "definition", "source"]) {
        x.file = x.file.take().or_else(|| r().path.captures(&v).map(|c| key(c[1].rsplit(['/', '\\']).next().unwrap_or(""))));
    } else if x.about.is_empty() && !l.trim_start().starts_with(['|', '<']) {
        x.about = line_of(l, MAX_ABOUT);
    }
}

/// What a column of a team table holds.
fn column(head: &str) -> Option<&'static str> {
    let h = words(head).join(" ");
    let is = |l: &[&str]| l.iter().any(|x| h == *x || h.strip_prefix(x).is_some_and(|r| r.starts_with(' ') || r == "s"));
    if is(&["agent", "sous agent", "subagent", "sub agent", "persona", "droid", "specialiste", "specialist"]) {
        Some("agent")
    } else if is(&["nom", "name", "membre", "member", "qui", "who", "participant", "poste"]) {
        Some("name")
    } else if is(&["ia", "ai", "modele", "model", "llm", "moteur"]) {
        Some("ai")
    } else if is(&["role"]) {
        Some("role")
    } else if is(&["mission", "description", "responsabilite", "responsibility", "responsibilities", "fait quoi", "fonction", "specialite", "specialty", "usage", "utilite", "purpose", "quand", "when", "domaine", "domain", "travail", "does"]) {
        Some("about")
    } else if is(&["fichier", "file", "definition"]) {
        Some("file")
    } else if w::column(head).is_some_and(|c| matches!(c, "state" | "lot" | "owner" | "depends" | "check")) || is(&["tache", "task", "date", "avancement", "progress", "fait", "done"]) {
        // The tasks, and who has them: not the team.
        Some("work")
    } else {
        None
    }
}

/// Everybody a text says takes part, in its order. `ai`: the one that reads this text by itself, "" when several do.
pub fn team_in(text: &str, ai: &str) -> Vec<Said> {
    let all: Vec<&str> = super::folder::lines(text).collect();
    let mut out: Vec<Said> = Vec::new();
    // The depth of the team heading this line stands under, and of the person it speaks of.
    let (mut team, mut of) = (None::<usize>, None::<usize>);
    let (mut aside, mut last) = (false, None::<(usize, usize)>);
    let mut i = 0;
    while i < all.len() {
        let l = all[i];
        i += 1;
        if let Some((n, h)) = heading(l).filter(|_| !l.trim_start().starts_with('|')) {
            last = None;
            if team.is_none_or(|t| n <= t) {
                team = is_team(&h).then_some(n);
                (of, aside) = (None, false);
                continue;
            }
            if of.is_some() && of.is_some_and(|o| n > o) {
                continue; // a chapter about the same one
            }
            let top = team == Some(1);
            let who = subject(&h, !top).filter(|x| x.sure || (!l.trim_end().ends_with(':') && n < 8));
            // "**Dev**" under nobody is a name; "The agents:" only announces the list.
            (of, aside) = (who.as_ref().map(|_| n), who.is_none() && is_label(&h));
            out.extend(who);
            continue;
        }
        // A table: its columns say what it is, whatever stands above it.
        if l.contains('|') && all.get(i).is_some_and(|n| n.contains('-') && n.contains('|') && super::folder::is_rule(&super::folder::cells(n))) {
            let cols: Vec<Option<&'static str>> = super::folder::cells(l).iter().map(|h| column(h)).collect();
            let place = |k: &str| cols.iter().position(|c| *c == Some(k));
            i += 1;
            let from = i;
            while all.get(i).is_some_and(|l| l.contains('|') && !l.trim().is_empty()) {
                i += 1;
            }
            let about = place("about").or_else(|| place("role"));
            let named = place("agent").or_else(|| place("name").filter(|_| team.is_some())).or_else(|| place("role").filter(|r| Some(*r) != about || place("ai").is_some()));
            let fits = place("work").is_none() && (team.is_some() || place("agent").is_some() && about.is_some() || place("ai").is_some() && place("role").is_some());
            if !fits || aside {
                continue;
            }
            for row in all[from..i].iter().map(|l| super::folder::cells(l)) {
                let cell = |p: Option<usize>| p.and_then(|p| row.get(p)).map_or("", String::as_str);
                let (ia, says) = (cell(place("ai")), cell(about.filter(|a| Some(*a) != named)));
                let mut x = match named.map(|n| cell(Some(n))).filter(|n| !n.is_empty()) {
                    // A role and the AI that has it, without any name.
                    Some(n) if named == place("role") && !ia.is_empty() && !w::is_nobody(ia) => subject(&format!("{} : {}", plain(n), plain(ia)), true),
                    Some(n) => subject(n, true).or_else(|| Some(Said { name: line_of(n, MAX_NAME), ..Said::default() }).filter(|x| !key(&x.name).is_empty() && words(&x.name).len() <= 5)).map(|x| Said { sure: true, ..x }),
                    None if !w::is_nobody(ia) => subject(ia, true).filter(|x| x.itself).or_else(|| Some(Said { name: line_of(ia, 40), ai: Some(line_of(ia, 40)), itself: true, sure: true, ..Said::default() }).filter(|x| words(&x.name).len() <= 4)),
                    None => None,
                };
                if let Some(x) = x.as_mut() {
                    if !says.is_empty() && !x.itself || x.about.is_empty() {
                        x.about = line_of(says, MAX_ABOUT);
                    }
                    x.ai = x.ai.take().or_else(|| ai_of(ia).map(String::from));
                    x.leads |= x.itself && leads_first(&x.about) || leads_first(cell(place("role")));
                    x.file = x.file.take().or_else(|| Some(cell(place("file"))).filter(|f| !f.is_empty()).and_then(|f| r().path.captures(f).map(|c| key(c[1].rsplit(['/', '\\']).next().unwrap_or("")))));
                }
                out.extend(x);
            }
            continue;
        }
        // "Orchestrator: Claude. Participants: Codex (code), Gemini", wherever it is written.
        let named = w::lead(l).map(|x| w::name_role(&x)).and_then(|(n, r)| Some(Said { ai: Some(only_ai(&n)?.into()), name: shown_ai(&n, only_ai(&n)?), about: r.unwrap_or_default(), itself: true, leads: true, sure: true, file: None }));
        let others: Vec<Said> = w::team(l).into_iter().filter(|(n, _)| !w::is_nobody(n) && words(n).len() <= 3).map(|(n, role)| {
            let ai = only_ai(&n);
            Said { name: ai.map_or(n.clone(), |a| shown_ai(&n, a)), ai: Some(ai.map_or(n, String::from)), about: role.unwrap_or_default(), itself: true, leads: false, sure: true, file: None }
        }).collect();
        if named.is_some() || !others.is_empty() {
            out.extend(named.into_iter().chain(others));
            continue;
        }
        if let Some(ai) = Some(ai).filter(|a| !a.is_empty() && r().told.is_match(&w::fold(l))) {
            out.push(Said { name: ai.into(), ai: Some(ai.into()), itself: true, leads: true, sure: true, ..Said::default() });
            continue;
        }
        if team.is_none() || aside || l.trim().is_empty() {
            continue;
        }
        if of.is_some() {
            if let Some(x) = out.last_mut() {
                detail(x, l);
            }
            continue;
        }
        match r().item.captures(l) {
            Some(c) => {
                let depth = c[1].len();
                if let Some(x) = last.filter(|(d, _)| depth > *d).and_then(|(_, i)| out.get_mut(i)) {
                    detail(x, l);
                    continue;
                }
                last = subject(&c[2], team != Some(1)).map(|x| {
                    out.push(x);
                    (depth, out.len() - 1)
                });
            }
            None => {
                if let Some(x) = last.filter(|_| l.starts_with([' ', '\t'])).and_then(|(_, i)| out.get_mut(i)) {
                    detail(x, l);
                }
            }
        }
    }
    out
}
fn plain(s: &str) -> String {
    s.replace("**", "").replace('`', "").trim().to_string()
}

/// An agent that has a file: where it was found, and the AI its folder belongs to ("" = no one in particular).
pub struct Filed {
    pub def: Def,
    pub from: String,
    pub ai: String,
    /// `project`, `added` (a folder or a file the user gave) or `user` (theirs in every project).
    pub scope: &'static str,
    /// It is surely one of this project.
    pub on: bool,
}
/// What one text says.
pub struct Told {
    pub from: String,
    /// The AI that reads it by itself.
    pub ai: String,
    pub said: Vec<Said>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ai {
    pub name: String,
    pub role: Option<String>,
    pub lead: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Agent {
    /// What the page names it by: the same from one look to the next.
    pub id: String,
    pub name: String,
    pub about: String,
    /// The AI it belongs to; "" when nothing says it: the one that leads.
    pub ai: String,
    pub from: String,
    pub scope: &'static str,
    /// Ticked when it is offered.
    pub on: bool,
    /// It describes the part of the one that leads.
    pub leads: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Crew {
    /// The AIs that take part, the one that leads first. Empty when nothing says it.
    pub ais: Vec<Ai>,
    pub agents: Vec<Agent>,
    /// There was more than what is kept.
    pub more: bool,
}

/// Everything that was found, put together: each agent once, under its AI, and the AIs that take part.
pub fn gather(files: Vec<Filed>, texts: Vec<Told>, pr: &Privacy) -> Crew {
    let mut crew = Crew::default();
    for f in files {
        let (ai, k) = (Some(f.ai).filter(|a| !a.is_empty()).unwrap_or_else(|| f.def.ai.unwrap_or("").to_string()), key(&f.def.name));
        // The one of the project comes first, as in the tools themselves.
        if crew.agents.iter().any(|a| a.ai == ai && key(&a.name) == k) {
            continue;
        }
        let leads = leads(&f.def.name);
        crew.agents.push(Agent { id: String::new(), name: f.def.name, about: f.def.about, ai, from: f.from, scope: f.scope, on: f.on, leads });
    }
    let mut ais: Vec<(Said, String)> = Vec::new();
    for t in texts {
        for x in t.said {
            if x.itself {
                ais.push((x, t.from.clone()));
                continue;
            }
            let (k, ai) = (key(&x.name), x.ai.clone().unwrap_or_else(|| t.ai.clone()));
            let same = |a: &Agent| (key(&a.name) == k || x.file.as_deref().is_some_and(|f| f == key(&a.name) || a.from.rsplit(['/', '\\']).next().and_then(agents::stem_of).is_some_and(|s| key(&s) == f))) && (x.ai.is_none() || a.ai.is_empty() || Some(&a.ai) == x.ai.as_ref());
            let at = crew.agents.iter().position(|a| same(a) && a.ai == ai).or_else(|| crew.agents.iter().position(same));
            match at.map(|i| &mut crew.agents[i]) {
                Some(a) => {
                    a.on |= x.sure;
                    a.leads |= x.leads;
                    if a.about.is_empty() {
                        a.about = x.about;
                    }
                    if a.ai.is_empty() {
                        a.ai = x.ai.unwrap_or_default();
                    }
                }
                None => crew.agents.push(Agent { id: String::new(), name: x.name, about: x.about, ai, from: t.from.clone(), scope: "project", on: x.sure, leads: x.leads }),
            }
        }
    }
    // The same AI with several parts to play ("Developer: Claude", "Designer: Claude"): these are its agents.
    let mut names: Vec<String> = Vec::new();
    for (x, _) in &ais {
        if !names.contains(&x.name) {
            names.push(x.name.clone());
        }
    }
    for n in names {
        let mine: Vec<&(Said, String)> = ais.iter().filter(|(x, _)| x.name == n).collect();
        let lead = mine.iter().any(|(x, _)| x.leads);
        let mut parts: Vec<(&str, &str)> = Vec::new();
        for (x, from) in mine.iter().filter(|(x, _)| !x.about.is_empty() && !leads_first(&x.about)) {
            if !parts.iter().any(|(p, _)| key(p) == key(&x.about)) {
                parts.push((&x.about, from));
            }
        }
        // Short names only: two sentences about the same AI are not two agents.
        let many = parts.len() > 1 && parts.iter().all(|(p, _)| words(p).len() <= 4);
        let ai = mine[0].0.ai.clone().unwrap_or_else(|| n.clone());
        if many {
            for (p, from) in &parts {
                if !crew.agents.iter().any(|a| key(&a.name) == key(p) && (a.ai == ai || a.ai.is_empty())) {
                    crew.agents.push(Agent { id: String::new(), name: p.to_string(), about: String::new(), ai: ai.clone(), from: from.to_string(), scope: "project", on: true, leads: false });
                }
            }
        }
        let role = parts.first().filter(|_| !many).map(|(p, _)| p.to_string());
        crew.ais.push(Ai { name: n, role, lead });
    }
    // An AI whose agents are in the project takes part, even when no text says so.
    let of = |name: &str| ai_of(name).map_or(name.to_string(), String::from);
    for a in crew.agents.iter().filter(|a| a.on && a.scope != "user" && !a.ai.is_empty()) {
        if !crew.ais.iter().any(|x| of(&x.name) == of(&a.ai)) {
            crew.ais.push(Ai { name: a.ai.clone(), role: None, lead: false });
        }
    }
    // Who leads: the one a text names; the one that has the agent made for it; the one with the most agents; the first.
    let has = |x: &Ai, a: &Agent| a.on && a.scope != "user" && of(&x.name) == of(&a.ai);
    let first = crew.ais.iter().position(|x| x.lead).or_else(|| crew.ais.iter().position(|x| crew.agents.iter().any(|a| a.leads && has(x, a))));
    let most = || {
        let n: Vec<usize> = crew.ais.iter().map(|x| crew.agents.iter().filter(|a| has(x, a)).count()).collect();
        n.iter().max().and_then(|m| n.iter().position(|x| x == m))
    };
    if let Some(i) = first.or_else(most) {
        let mut x = crew.ais.remove(i);
        crew.ais.iter_mut().for_each(|a| a.lead = false);
        x.lead = true;
        crew.ais.insert(0, x);
    }
    crew.more = crew.agents.len() > MAX_AGENTS || crew.ais.len() > MAX_AIS;
    crew.agents.sort_by_key(|a| (a.scope == "user", !a.on, !a.leads));
    crew.agents.truncate(MAX_AGENTS);
    crew.ais.truncate(MAX_AIS);
    for a in &mut crew.agents {
        // `from` stays as it is: the message names the file. The page hides it with the rest of a private project.
        (a.name, a.about) = (pr.clean(&a.name), pr.clean(&a.about));
        a.id = format!("{}/{}", a.ai.to_lowercase(), key(&a.name));
    }
    for a in &mut crew.ais {
        (a.name, a.role) = (pr.clean(&a.name), a.role.take().map(|r| pr.clean(&r)));
    }
    crew
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(from: &str, ai: &str, text: &str) -> Told {
        Told { from: from.into(), ai: ai.into(), said: team_in(text, ai) }
    }
    fn filed(ai: &str, file: &str, text: &str) -> Filed {
        let def = agents::read(file, &agents::stem_of(file).unwrap(), text).remove(0);
        Filed { def, from: format!(".x/agents/{file}"), ai: ai.into(), scope: "project", on: true }
    }
    fn of(files: Vec<Filed>, texts: Vec<Told>) -> Crew {
        gather(files, texts, &Privacy::default())
    }
    /// "Claude* (role) [dev, qa]": the AIs, then the agents nobody has yet.
    fn short(c: &Crew) -> String {
        let of = |ai: &str| c.agents.iter().filter(|a| a.ai == ai).map(|a| format!("{}{}", a.name, if a.on { "" } else { "?" })).collect::<Vec<_>>().join(", ");
        let ais = c.ais.iter().map(|a| format!("{}{}{} [{}]", a.name, if a.lead { "*" } else { "" }, a.role.as_ref().map_or(String::new(), |r| format!(" ({r})")), of(&a.name)));
        ais.chain(Some(of("")).filter(|s| !s.is_empty())).collect::<Vec<_>>().join(" | ")
    }
    fn read(ai: &str, text: &str) -> String {
        short(&of(vec![], vec![told("x.md", ai, text)]))
    }

    #[test]
    fn one_ai_that_leads_its_agents_is_one_ai() {
        let c = of(vec![filed("Claude", "dev.md", "---\nname: dev\ndescription: Codes\n---\n"), filed("Claude", "concepteur.md", "---\nname: concepteur\ndescription: Designs\n---\n")], vec![]);
        assert_eq!(short(&c), "Claude* [dev, concepteur]");
        assert_eq!((c.agents[0].id.as_str(), c.agents[0].about.as_str()), ("claude/dev", "Codes"));
    }

    #[test]
    fn a_team_is_read_however_it_is_written() {
        for text in [
            "## Équipe\n- **Dev** : écrit le code\n- **Testeur** : vérifie\n",
            "## Mes agents\n\nVoici les agents disponibles :\n- `Dev` — écrit le code\n- `Testeur` — vérifie\n\n## Style\n- **Nommage** : anglais\n",
            "# Projet\n\n## Agents disponibles\n| Agent | Rôle |\n|---|---|\n| Dev | écrit le code |\n| Testeur | vérifie |\n",
            "## Who does what\n### Dev\nWrites the code.\n- Files: src\n### Testeur\n**Role**: checks\n### Workflow\n- Dev goes first\n## Other\n### Writer guide\n",
            "Équipe :\n1. Dev : écrit le code\n2. Testeur : vérifie\n\nRègles :\n- Français : toujours\n",
            "## L'équipe d'agents\n- [Dev](agents/dev.md) : écrit le code\n- [Testeur](agents/qa.md)\n    - Mission : vérifie\n",
            "| Sous-agent | Mission |\n|---|---|\n| Dev | écrit |\n| Testeur | vérifie |\n",
        ] {
            assert_eq!(read("Claude", text), "Claude* [Dev, Testeur]", "{text}");
        }
    }

    #[test]
    fn several_ais_with_what_each_one_does() {
        for text in [
            "## Équipe\n- Orchestrateur : Claude\n- Développeur : Codex\n- Relecteur : Gemini\n",
            "## Équipe\n- **Claude** : orchestrateur\n- **Codex** : Développeur\n- **Gemini** (Relecteur)\n",
            "Orchestrateur : Claude. Participants : Codex (Développeur), Gemini (Relecteur)\n",
            "| Rôle | IA |\n|---|---|\n| Orchestrateur | Claude (Opus) |\n| Développeur | Codex |\n| Relecteur | Gemini 2.5 Pro |\n",
            "| IA | Rôle |\n|---|---|\n| Codex | Développeur |\n| Claude | Orchestrateur |\n| Gemini | Relecteur |\n",
        ] {
            assert_eq!(read("", text), "Claude* [] | Codex (Développeur) [] | Gemini (Relecteur) []", "{text}");
        }
        assert_eq!(read("", "## Team\n- Orchestrator: Codex\n- Dev: writes the code\n- Tester (Claude): runs the tests\n"), "Codex* [] | Claude [Tester] | Dev");
    }

    #[test]
    fn many_parts_for_one_ai_are_its_agents_and_not_as_many_ais() {
        for text in [
            "## Équipe\n- Orchestrateur : Claude\n- Dev : Claude\n- Concepteur : Claude\n- Testeur : Codex\n",
            "## Équipe\n- Claude (orchestrateur)\n- Claude (Dev)\n- Claude (Concepteur)\n- Codex (Testeur)\n",
        ] {
            assert_eq!(read("", text), "Claude* [Dev, Concepteur] | Codex (Testeur) []", "{text}");
        }
        assert_eq!(read("", "## Équipe\n- Claude Dev : code\n- Claude Concepteur : écrans\n- Claude Orchestrateur : répartit\n"), "Claude* [Claude Orchestrateur, Claude Dev, Claude Concepteur]");
        // Sessions that the text numbers are kept apart.
        assert_eq!(read("", "## Équipe\n- Claude 1 : orchestrateur\n- Claude 2 : interface\n"), "Claude 1* [] | Claude 2 (interface) []");
    }

    #[test]
    fn the_one_that_leads_is_the_one_the_files_name() {
        assert_eq!(read("Gemini", "Tu es l'orchestrateur de ce projet.\n## Agents\n- dev : code\n"), "Gemini* [dev]");
        assert_eq!(read("Claude", "You are the lead developer's friend.\n"), "Claude* []");
        let c = of(vec![filed("Claude", "a.md", "---\nname: a\n---\n"), filed("Codex", "b.md", "---\nname: project-orchestrator\n---\n")], vec![]);
        assert_eq!(short(&c), "Codex* [project-orchestrator] | Claude [a]");
        let c = of(vec![filed("Codex", "a.md", "---\nname: a\n---\n"), filed("Claude", "b.md", "---\nname: b\n---\n"), filed("Claude", "c.md", "---\nname: c\n---\n")], vec![]);
        assert_eq!(short(&c), "Claude* [b, c] | Codex [a]");
    }

    #[test]
    fn a_file_and_the_text_that_speaks_of_it_are_one_agent() {
        let files = || vec![filed("Claude", "dev.md", "---\nname: dev\n---\n"), filed("Claude", "ux.md", "---\nname: ux-designer\ndescription: Screens\n---\n")];
        let c = of(files(), vec![told("CLAUDE.md", "Claude", "## Équipe\n- **Dev** : écrit le code\n- Concepteur (`.claude/agents/ux.md`) : les écrans\n- Testeur : vérifie\n")]);
        assert_eq!(short(&c), "Claude* [dev, ux-designer, Testeur]");
        assert_eq!((c.agents[0].about.as_str(), c.agents[1].about.as_str(), c.agents[2].from.as_str()), ("écrit le code", "Screens", "CLAUDE.md"));
        // One of every project that this project names is one of its own.
        let mut mine = files();
        mine[0].scope = "user";
        mine[0].on = false;
        mine[1].scope = "user";
        mine[1].on = false;
        assert_eq!(short(&of(mine, vec![told("CLAUDE.md", "Claude", "## Agents\n- dev : code\n")])), "");
    }

    #[test]
    fn what_is_not_a_team_gives_nothing() {
        for text in [
            "# AGENTS.md\n## Build\n- **Tests**: npm test\n## Code style\n- Use tabs: always\n",
            "# Agents\n## Setup\nnpm i\n## Testing instructions\n- Run tests: npm test\n",
            "## Instructions for AI agents\n- **Style** : tabs\n- Dev server: npm run dev\n",
            "## Rules for agents\n- Developer mode: off\n",
            "| Lot | Responsable | État |\n|---|---|---|\n| 1 | Codex | En cours |\n",
            "| Agent | Tâche | État |\n|---|---|---|\n| dev | x | fait |\n",
            "```\n## Team\n- Dev : code\n```\n",
            "Claude and Codex are good. The orchestrator is not written yet.\n",
            "## Équipe\n- Toujours tester : npm test\n- Ne jamais pousser : demander\n",
            "",
        ] {
            assert_eq!(read("Claude", text), "", "{text}");
        }
    }

    #[test]
    fn a_name_alone_is_offered_but_not_taken_for_sure() {
        assert_eq!(read("Claude", "## Équipe\n- Léa : les écrans\n- Dev : le code\n"), "Claude* [Dev, Léa?]");
        assert_eq!(read("Claude", "## Équipe\n- Léa : développeuse\n- Bob : testeur\n"), "Claude* [Léa, Bob]");
    }

    #[test]
    fn texts_name_other_texts_and_private_words_stay_out() {
        // Put together here: an address is not a file to read with the text.
        let address = ["someone", "notes.md"].join("@");
        assert_eq!(imports(&format!("Voir @docs/equipe.md et @AGENTS.md\n```\n @no.md\n```\n{address}")), ["docs/equipe.md", "AGENTS.md"]);
        assert!(is_team_text("Equipe IA") && is_team_text("mes-agents") && !is_team_text("notes"));
        let pr = Privacy::new(&["Secretum".to_string()]);
        let c = gather(vec![], vec![told("x.md", "Claude", "## Équipe\n- Dev : code de Secretum\n")], &pr);
        assert!(!serde_json::to_string(&c).unwrap().contains("Secretum"));
    }
}
