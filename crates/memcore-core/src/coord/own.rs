//! The files people already use to share a work between AIs, whatever their names and their form: one file for everything is enough.
//! The tasks are looked for as a table, as boxes to tick, as lists under "To do / Done", or as headings with a status line; the
//! progress comes from them. No particular document is needed, and nothing is asked of the form. Pure: texts in, facts out.
use super::folder::{self, finish, mark, state_of, Coordination, Lot, Mark, Parts, Progress, Team, Who, DONE};
use super::folder_words as w;
use super::made::{Mate, Over};
use super::next;
use super::privacy::Privacy;
use regex::Regex;
use std::sync::OnceLock;

const MAX_LOTS: usize = 200;
const MAX_TEXT: usize = 300;
/// AIs whose name is recognised in a heading even when the form did not list them.
const KNOWN: [&str; 14] = ["claude", "codex", "gemini", "muse", "copilot", "cursor", "chatgpt", "grok", "mistral", "deepseek", "qwen", "kimi", "windsurf", "antigravity"];

#[derive(Clone, Copy, Default)]
pub struct Own<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub level: Option<&'static str>,
    /// As chosen in the form, with the agents of each.
    pub members: &'a [Mate],
    /// When the coordination was made, and the newest date of its files: nothing was written since while they agree.
    pub since: i64,
    pub files_ms: Option<i64>,
    /// What was finished in these files before it was made (`finished`): the work of before is not the progress of this one.
    pub old: &'a [u32],
    /// It follows another mission in the same files (`Made::inherited`, `Made::past`).
    pub inherited: bool,
    pub past: &'a [String],
    /// It is over and another one goes on there (`Made::over`).
    pub over: Option<&'a Over>,
}

/// The text of a file, whatever Windows program wrote it: UTF-8, UTF-16 with its mark, or the older one-byte text.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |b: &[u8], of: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| of([c[0], c[1]])).collect::<Vec<_>>());
    match bytes {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
            // A letter that is not UTF-8: Windows' western page, whose letters are those of Latin-1.
            Err(_) => bytes.iter().map(|&b| match b { 0x80 => '€', 0x85 => '…', 0x91 | 0x92 => '’', 0x93 | 0x94 => '"', 0x96 => '–', 0x97 => '—', 0x9c => 'œ', 0x8c => 'Œ', b => b as char }).collect(),
        },
    }
}
/// A picture, a program, an office document: not a text to read line by line.
pub fn is_binary(bytes: &[u8]) -> bool {
    !matches!(bytes, [0xff, 0xfe, ..] | [0xfe, 0xff, ..]) && bytes.iter().take(8192).any(|b| *b == 0)
}

struct R {
    item: Regex,
    tick: Regex,
    status: Regex,
    percent: Regex,
    share: Regex,
    part: Regex,
    unless: Regex,
    frame: Regex,
}
fn r() -> &'static R {
    static X: OnceLock<R> = OnceLock::new();
    X.get_or_init(|| {
        let re = |s: &str| Regex::new(s).unwrap();
        R {
            item: re(r"^(\s*)(?:[-*+•–]|\d{1,3}[.)])\s+(.+)$"),
            tick: re(r"^(\s*)(?:(?:[-*+•–]|\d{1,3}[.)])\s+)?\[\s*([xX✓✔~/>!-]?)\s*\]\s*(.+)$"),
            status: re(r"(?i)^[\s>*+•_-]*(?:statut|[ée]tat|status|state)[\s*_]*[:=][\s*_]*(.+)$"),
            percent: re(r"(?i)\b(?:avancement|progression|progress|completion)\b[^\d\n]{0,12}(\d{1,3})\s*%"),
            share: re(r"^(\d{1,3})\s*%"),
            part: re(r"(\d{1,3})\s*%"),
            unless: re(r"\b(?:mais|but|restent?|manquent?|missing|remaining|sauf|hors|except|moitie|en partie|partiel\w*|presque|almost|partly|partial\w*|half)\b|\bpas (?:encore|test|fini|termin|complet|verif|relu|valid|fait|tout|au |sur |pour )|\bnot (?:yet|test|finish|complet|check|verif|review|done|all|every|on )"),
            frame: re(r"^\s*(?:[=\-_~*#]{2,}\s*)?([^=~|]{1,60}?)\s*(?:[=\-_~*#]{2,})?\s*:?\s*$"),
        }
    })
}

/// What a cell or the end of a line says: a state, whether it is the last word on it, and how much is done.
struct Said {
    state: &'static str,
    done: bool,
    part: u32,
}
impl Said {
    fn of(state: &'static str) -> Said {
        Said { state, done: DONE.contains(&state), part: 0 }
    }
}

fn by_sign(s: &str) -> Option<Said> {
    let has = |l: &[char]| s.contains(l);
    if has(&['✅', '✔', '☑', '✓', '💯']) {
        Some(Said { done: true, ..Said::of("delivered") })
    } else if has(&['⛔', '🛑', '🔴', '🚫']) {
        Some(Said::of("blocked"))
    } else if has(&['🔄', '🚧', '⏳', '⌛', '🟡', '🟠', '🔨', '🏗', '🔁']) {
        Some(Said::of("doing"))
    } else if has(&['👀', '🔍', '🔎']) {
        Some(Said::of("review"))
    } else if has(&['⬜', '☐', '🔲', '⚪', '◻', '❌', '✗', '✘']) {
        Some(Said::of("waiting"))
    } else {
        None
    }
}

/// What takes "done" back in the same words: "at 50 %", "but not tested". How much is done then, when it says so.
fn held_back(f: &str) -> Option<u32> {
    let part = r().part.captures(f).and_then(|c| c[1].parse::<u32>().ok()).filter(|n| *n < 100);
    part.or_else(|| r().unless.is_match(f).then_some(0))
}

/// Words that say a state at the beginning of `s`: the rest is a comment ("Terminé le 12", "en attente de Claude").
fn by_words(s: &str) -> Option<Said> {
    let f = w::fold(s);
    let f = f.trim_start_matches(|c: char| !c.is_alphanumeric());
    let held = held_back(f);
    let checked = ["a controler", "a verifier", "a relire", "a valider", "to be checked", "to check", "to review", "to be reviewed"].iter().any(|p| f.contains(p));
    let ends: Vec<usize> = f.char_indices().filter(|(_, c)| !c.is_alphanumeric() && *c != '_').map(|(i, _)| i).chain([f.len()]).take(6).collect();
    for end in ends.iter().rev() {
        let state = one_state(&f[..*end]);
        if state == "unknown" {
            continue;
        }
        if let Some(part) = held.filter(|_| matches!(state, "delivered" | "validated" | "doing")) {
            return Some(Said { part, ..Said::of("doing") });
        }
        return Some(Said { done: DONE.contains(&state) || (state == "delivered" && !checked), ..Said::of(state) });
    }
    None
}

/// The state these words are, for one thing or for several ("terminée", "terminées").
fn one_state(f: &str) -> &'static str {
    match w::lot_state(f) {
        "unknown" => f.strip_suffix('s').map_or("unknown", w::lot_state),
        s => s,
    }
}

/// Short words people put in a column of their own, where nothing else can be meant.
fn by_short(s: &str) -> Option<Said> {
    let f = w::fold(s);
    let f = f.trim_matches(|c: char| !c.is_alphanumeric() && c != '%');
    if let Some(n) = r().share.captures(f).and_then(|c| c[1].parse::<u32>().ok()).filter(|n| *n <= 100) {
        return Some(match n {
            100 => Said { done: true, ..Said::of("delivered") },
            0 => Said::of("waiting"),
            n => Said { part: n, ..Said::of("doing") },
        });
    }
    let first = f.split(|c: char| matches!(c, ',' | ';' | '(' | ':' | '.')).next().unwrap_or("").trim();
    let state = short_state(first).or_else(|| {
        // "Fait le 12", "started on Monday": the state, then a comment.
        LONG.iter().filter(|(_, _, more)| *more).flat_map(|(state, words, _)| words.iter().map(move |x| (*state, *x))).find(|(_, x)| f.strip_prefix(x).is_some_and(|r| r.starts_with(' '))).map(|x| x.0)
    })?;
    Some(match (state, held_back(f)) {
        ("delivered" | "doing", Some(part)) => Said { part, ..Said::of("doing") },
        ("delivered", None) => Said { done: true, ..Said::of("delivered") },
        (s, _) => Said::of(s),
    })
}

/// State, words that say it, and whether a comment may follow without any sign between them.
const LONG: [(&str, &[&str], bool); 11] = [
    ("delivered", &["fait", "faite", "fini", "finie", "livre", "livree", "fusionne", "fusionnee", "merged", "shipped", "resolu", "resolue", "resolved", "solved", "fixed", "corrige", "corrigee", "regle", "reglee", "realise", "realisee", "effectue", "effectuee", "accompli", "accomplie", "acheve", "achevee", "completed", "implemented", "implemente", "implementee", "publie", "publiee", "published", "deploye", "deployee", "deployed"], true),
    ("delivered", &["ok", "oui", "yes", "x", "complet", "complete", "reussi", "reussie", "passed", "clos", "close"], false),
    ("doing", &["commence", "commencee", "started", "wip", "working", "en progres", "encours", "entame", "entamee", "demarre", "demarree", "en train", "en developpement", "in development"], true),
    ("doing", &["ongoing", "doing", "actif", "active"], false),
    ("review", &["a relire", "a verifier", "a controler", "a valider", "to review", "to check", "en test", "testing", "a tester", "to test"], true),
    ("review", &["review", "relecture"], false),
    ("blocked", &["bloquant", "stuck", "ko", "en panne"], false),
    ("cancelled", &["abandonne", "abandonnee", "abandoned", "dropped", "rejete", "rejetee", "rejected", "supprime", "supprimee"], true),
    ("waiting", &["a faire", "todo", "to do", "pas commence", "pas commencee", "non commence", "non commencee", "pas fait", "pas faite", "not started", "not done", "prevu", "prevue", "planifie", "planifiee", "a commencer", "a demarrer", "en pause", "paused", "reporte", "reportee"], true),
    ("waiting", &["", "a venir", "non", "no", "open", "ouvert", "ouverte", "nouveau", "new", "backlog", "pending", "libre", "next", "plus tard", "later"], false),
    ("delivered", &["tout est fait", "all done"], true),
];
/// The state these short words are, for one thing or for several.
fn short_state(f: &str) -> Option<&'static str> {
    let of = |x: &str| LONG.iter().find(|(_, words, _)| words.contains(&x)).map(|(s, _, _)| *s);
    of(f).or_else(|| f.strip_suffix('s').filter(|x| !x.is_empty()).and_then(of))
}

/// A heading that is only a state: "À faire", "Tâches terminées (3)", "Done". "Done when" announces something else.
fn heading_state(h: &str) -> Option<Said> {
    const SMALL: [&str; 24] = ["tache", "taches", "task", "tasks", "item", "items", "point", "points", "chose", "choses", "liste", "list", "travail", "travaux", "work", "les", "the", "deja", "already", "encore", "still", "par", "by", "pour"];
    let f = w::fold(h);
    let f = f.split(['(', ':', ',', ';', '—', '–', '|']).next().unwrap_or("");
    let words: Vec<&str> = f.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|x| !x.is_empty() && !SMALL.contains(x) && !x.bytes().all(|b| b.is_ascii_digit())).collect();
    let x = words.join(" ");
    let state = Some(one_state(&x)).filter(|s| *s != "unknown").or_else(|| short_state(&x)).filter(|_| !x.is_empty());
    state.map(|s| Said { done: s == "delivered" || DONE.contains(&s), ..Said::of(s) }).or_else(|| by_sign(h))
}
/// A cell of a state column. An empty one was not started.
fn cell_state(s: &str) -> Option<Said> {
    by_words(s).or_else(|| by_short(s).filter(|_| by_sign(s).is_none() || s.chars().any(char::is_alphanumeric))).or_else(|| by_sign(s))
}

/// What a column holds: the words of this app, then those anybody would use.
fn column(head: &str) -> Option<&'static str> {
    let h = w::fold(head);
    let h = h.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '#' | '%'));
    let is = |l: &[&str]| l.iter().any(|x| h == *x || h.strip_prefix(x).is_some_and(|r| r.starts_with([' ', 's', '(', '/'])));
    // "Fait par", "Terminé le": a name or a date, not a state.
    let after = h.split_once(' ').map_or("", |x| x.1).split(' ').next().unwrap_or("");
    let done = is(&["fait", "faite", "done", "ok", "fini", "finie", "termine", "terminee", "finished", "completed", "avancement", "progression", "progress", "%"]);
    if done {
        match after {
            "par" | "by" => Some("owner"),
            "le" | "la" | "on" | "at" | "date" | "quand" | "when" | "avant" | "before" | "depuis" | "since" => None,
            // Kept for tables without a column that says "state".
            _ => Some("tick"),
        }
    } else if matches!(h, "#" | "n°" | "no" | "n" | "id" | "num" | "numero" | "ref") {
        Some("num")
    } else if is(&["tache", "task", "todo", "a faire", "action", "item", "sujet", "objectif", "travail", "quoi", "what", "feature", "fonction", "fonctionnalite", "description", "ticket", "besoin"]) {
        Some("task")
    } else if is(&["qui", "who", "ia", "ai", "agent", "par", "by", "assigne", "attribue", "attribution", "assigned to", "pris par", "modele", "model"]) {
        Some("owner")
    } else {
        w::column(head)
    }
}

/// A line that stands as a heading, and its depth: `## Codex`, `**Codex**`, `=== Codex ===`, `Codex :`.
pub(super) fn heading(l: &str) -> Option<(usize, String)> {
    let t = l.trim();
    if t.starts_with('#') {
        let n = t.len() - t.trim_start_matches('#').len();
        let x = t.trim_matches('#').trim();
        return (n <= 6 && !x.is_empty()).then(|| (n, x.to_string()));
    }
    let framed = t.len() > 4 && ((t.starts_with("**") && t.trim_end_matches(':').trim_end().ends_with("**")) || (t.starts_with("==") && t.ends_with("==")) || (t.starts_with("--") && t.ends_with("--")));
    let named = t.ends_with(':') && !t.starts_with(['-', '*', '+', '•', '|', '>']) && t.chars().count() <= 60;
    if !framed && !named {
        return None;
    }
    let x = r().frame.captures(t)?[1].trim().trim_matches('*').trim().to_string();
    (x.chars().any(char::is_alphanumeric)).then_some((7, x))
}

/// The first AI of `names` written in `text` as a whole word, the longest name first at the same place.
fn who(text: &str, names: &[String]) -> Option<usize> {
    let f = w::fold(text);
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    names
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.is_empty())
        .filter_map(|(i, n)| f.match_indices(n.as_str()).find(|(at, _)| edge(f[..*at].chars().next_back()) && edge(f[at + n.len()..].chars().next())).map(|(at, _)| (at, std::cmp::Reverse(n.len()), i)))
        .min()
        .map(|x| x.2)
}

/// `text` carries this identifier, on its own.
pub fn names_id(text: &str, id: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '-');
    let (low, id) = (text.to_lowercase(), id.to_lowercase());
    !id.is_empty() && low.match_indices(&id).any(|(at, _)| edge(low[..at].chars().next_back()) && edge(low[at + id.len()..].chars().next()))
}
/// `text` carries the identifier of another coordination of the same project: `atlas-003` beside `atlas-004`.
fn names_other(text: &str, id: &str) -> bool {
    let (low, id) = (text.to_lowercase(), id.to_lowercase());
    let Some((base, ours)) = id.rsplit_once('-').filter(|(b, _)| !b.is_empty()) else { return false };
    low.match_indices(base).filter(|(at, _)| !low[..*at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '-')).any(|(at, _)| {
        let n: String = low[at + base.len()..].strip_prefix('-').map(|r| r.chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
        !n.is_empty() && n != ours && !low[at + base.len() + 1 + n.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '-')
    })
}

/// The part of a text that is about this coordination: what stands under the headings that carry its identifier, or after its line
/// when no heading does.
struct Section<'a> {
    lines: Vec<&'a str>,
    titled: bool,
}
fn section<'a>(all: &[&'a str], id: &str, names: &[String]) -> Section<'a> {
    let mut out = Section { lines: Vec::new(), titled: false };
    // The depth of the heading it stands under. A plain text has no levels: `=== X ===` is above `--- X ---`, then comes the rest.
    let (mut inside, mut under) = (None::<usize>, 0);
    for l in all {
        if let Some((n, h)) = heading(l) {
            let n = if n < 7 { n } else { 7 + ["=", "-"].iter().position(|c| l.trim_start().starts_with(c)).unwrap_or(2) };
            if n < 7 {
                under = n;
            }
            let same = |top: usize| n == top && (top < 7 || (top < 9 && who(&h, names).is_none() && heading_state(&h).is_none()));
            if names_id(&h, id) {
                if inside.is_none_or(|top| n <= top) {
                    inside = Some(n);
                }
                out.titled = true;
            } else if inside.is_some_and(|top| n < top || same(top) || ((top == 0 || top > 6) && names_other(&h, id))) {
                inside = None;
            }
        } else if let Some(m) = mark(l, "mission").filter(|m| !m.get("id").is_empty()) {
            if !m.get("id").eq_ignore_ascii_case(id) {
                inside = None;
            } else if inside.is_none() {
                inside = Some(under);
            }
        }
        if inside.is_some() {
            out.lines.push(*l);
        }
    }
    out
}

/// A short number for a text, the same from one run to the next.
fn print_of(s: &str) -> u32 {
    w::fold(s).bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn short(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}
/// The text of a task, without the marks of the page.
fn plain(s: &str) -> String {
    short(s.replace("**", "").replace("__", "").replace('`', "").trim().trim_end_matches(['—', '–', '-', ':', '|']).trim())
}

struct Reader<'a, 'b> {
    team: &'b mut Team<'a>,
    /// Folded names of `team.list`, in the same order.
    names: Vec<String>,
    lots: Vec<Lot>,
    /// What each task is known by (`print_of`), in the same order.
    prints: Vec<u32>,
    cut: bool,
    /// What an AI, one of its agents, or the whole mission, says under its own heading.
    said: Vec<(Option<Who>, Said)>,
}
impl Reader<'_, '_> {
    fn sync(&mut self) {
        self.names = names_in(self.team);
    }
    /// The AIs named in a cell, each with its agent when that is who does it.
    fn owners(&mut self, cell: &str) -> Vec<Who> {
        let f = w::fold(cell);
        if matches!(f.as_str(), "les deux" | "les 2" | "both" | "les ia" | "all" | "tous" | "toutes" | "ensemble" | "equipe" | "team") {
            return (0..self.team.list.len()).map(|i| (i, None)).collect();
        }
        let out = w::split_flat(cell).iter().filter_map(|n| self.team.doer(n, |t, n| who(n, &names_in(t)))).collect();
        self.sync();
        out
    }
    /// Somebody of the team, when the text is only their name: an AI, one of its agents, or both.
    fn known(&mut self, text: &str) -> Option<Who> {
        let bare = w::fold(text).trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        if let Some(i) = self.names.iter().position(|x| *x == bare) {
            return Some((i, None));
        }
        if let Some(x) = self.team.hand(text, None).or_else(|| self.team.both(text)) {
            return Some(x);
        }
        let (name, more) = w::name_role(text);
        let (name, more) = (w::fold(&name).trim_matches(|c: char| !c.is_alphanumeric()).to_string(), more?);
        match self.names.iter().position(|x| *x == name) {
            Some(i) => self.team.hand(&more, Some(i)),
            None => who(&more, &self.names).and_then(|i| self.team.hand(&name, Some(i))),
        }
    }
    /// The agent a line names with a sign of its own: "@dev the engine", "[dev] the engine", "the engine (dev)".
    fn tagged(&mut self, text: &str) -> Option<(Who, String)> {
        let t = text.trim();
        let first = match t.chars().next()? {
            '@' => t[1..].split_once(char::is_whitespace),
            '[' => t[1..].split_once(']'),
            _ => None,
        };
        if let Some((n, rest)) = first {
            if let Some(x) = self.team.hand(n.trim_end_matches([':', ',']), None) {
                return Some((x, rest.trim_start_matches([':', ' ', '-', '—', '–']).to_string()));
            }
        }
        let said: Vec<&str> = t.split('(').skip(1).filter_map(|x| x.split_once(')')).map(|x| x.0).collect();
        said.iter().rev().find_map(|s| self.known(s).filter(|x| x.1.is_some())).map(|x| (x, text.to_string()))
    }
    fn push(&mut self, id: Option<String>, text: &str, owners: Vec<Who>, said: Option<Said>, raw: &str) {
        if self.lots.len() >= MAX_LOTS {
            self.cut = true;
            return;
        }
        let pr = self.team.pr;
        let known = said.is_some();
        let s = said.unwrap_or_else(|| Said::of("unknown"));
        // Not started, and somebody has it.
        let state = if s.state == "waiting" && !owners.is_empty() && !w::fold(raw).contains("attente") && !w::fold(raw).contains("waiting") { "assigned" } else { s.state };
        self.prints.push(print_of(&plain(text)));
        let (owners, agents) = self.team.owners(&owners);
        self.lots.push(Lot {
            agents,
            id: id.map_or_else(|| (self.lots.len() + 1).to_string(), |x| pr.clean(&x)), owners, result: pr.clean_path(&plain(text)), files: String::new(), depends: String::new(), check: String::new(), phase: String::new(),
            state, raw: (!known).then(|| pr.clean(&short(raw))), reported: false, paths: Vec::new(), joins: w::is_join(text), builds: w::is_build(text), weight: None, finished: s.done, part: s.part,
        });
    }

    /// Tables with a column for the state, and one for the task or its number.
    fn tables(&mut self, all: &[&str]) {
        let mut at = Path::default();
        let mut i = 0;
        while i < all.len() {
            at.step(self, all[i]);
            let head = all[i];
            let rule = all.get(i + 1).filter(|n| head.contains('|') && n.contains('-') && n.contains('|')).map(|n| folder::cells(n));
            if !rule.is_some_and(|r| folder::is_rule(&r)) {
                i += 1;
                continue;
            }
            let cols: Vec<Option<&'static str>> = folder::cells(head).iter().map(|h| column(h)).collect();
            let place = |k: &str| cols.iter().position(|c| *c == Some(k));
            let state = place("state").or_else(|| place("tick"));
            let task = place("task").or_else(|| place("result")).or_else(|| place("lot")).or_else(|| place("phase"));
            // "AI | State", without any task: what each of them says.
            let owner = place("owner").or_else(|| place("ai"));
            i += 2;
            while let Some(l) = all.get(i).filter(|l| l.contains('|') && !l.trim().is_empty()) {
                i += 1;
                let Some(st) = state else { continue };
                let row = folder::cells(l);
                let cell = |p: Option<usize>| p.and_then(|p| row.get(p)).map_or("", String::as_str);
                if row.iter().all(|c| c.is_empty()) {
                    continue;
                }
                let mut owners = self.owners(cell(owner));
                if owners.is_empty() {
                    owners = at.member.into_iter().collect();
                }
                let said = cell_state(cell(Some(st)));
                let Some(t) = task else {
                    // A list of reserved files says nothing of the tasks, nor of who works.
                    if let (Some(x), Some(s), None) = (owners.first(), said, place("files")) {
                        self.said.push((Some(*x), s));
                    }
                    continue;
                };
                let id = place("num").or_else(|| place("lot").filter(|p| *p != t)).map(|p| plain(cell(Some(p)))).filter(|x| !x.is_empty() && x.chars().count() <= 20);
                let n = self.lots.len();
                self.push(id, cell(Some(t)), owners, said, cell(Some(st)));
                if self.lots.len() > n {
                    let pr = self.team.pr;
                    let more = |k: &str| place(k).filter(|p| *p != t).map_or(String::new(), |p| pr.clean_path(&plain(cell(Some(p)))));
                    let (files, depends, check) = (more("files"), more("depends"), more("check"));
                    let weight = cell(place("weight")).replace(',', ".").trim().parse::<f64>().ok().filter(|x| *x > 0.0 && *x <= 1000.0).map(|x| (x * 100.0).round() as u32);
                    let lot = &mut self.lots[n];
                    (lot.files, lot.depends, lot.check, lot.weight) = (files, depends, check, weight);
                    lot.paths = w::paths(cell(place("files")));
                }
            }
        }
    }

    /// Boxes to tick, with the AI named in the line or above it.
    fn boxes(&mut self, all: &[&str]) {
        let mut at = Path::default();
        let ticks: Vec<Option<(usize, String, String)>> = all.iter().map(|l| r().tick.captures(l).map(|c| (c[1].len(), c[2].to_string(), c[3].to_string()))).collect();
        for (i, l) in all.iter().enumerate() {
            let Some((depth, sign, text)) = &ticks[i] else {
                at.step(self, l);
                continue;
            };
            // A box that holds others is their sum: only those are counted.
            let next = ticks[i + 1..].iter().zip(&all[i + 1..]).find(|(t, l)| t.is_some() || heading(l).is_some()).and_then(|(t, _)| t.as_ref());
            if next.is_some_and(|n| n.0 > *depth) {
                continue;
            }
            let said = match sign.as_str() {
                "x" | "X" | "✓" | "✔" => Said { done: true, ..Said::of("delivered") },
                "~" | "/" | ">" | "-" => Said::of("doing"),
                _ => tail(text).or(at.state.map(Said::of)).filter(|s| !s.done && s.state != "delivered").unwrap_or_else(|| Said::of("waiting")),
            };
            let (owners, text) = self.named(text, at.member);
            self.push(None, &text, owners, Some(said), "");
        }
    }

    /// Lists under "To do", "In progress", "Done", or lines that end with their state.
    fn lists(&mut self, all: &[&str]) {
        let mut at = Path::default();
        for l in all {
            let Some(c) = r().item.captures(l).filter(|_| r().status.captures(l).is_none()) else {
                at.step(self, l);
                continue;
            };
            let (depth, text) = (c[1].len(), c[2].to_string());
            let under = at.state.filter(|_| depth < 2).map(|s| Said { done: at.done, ..Said::of(s) });
            let Some(said) = tail(&text).or_else(|| by_sign(&text)).or(under) else { continue };
            let (owners, text) = self.named(&text, at.member);
            self.push(None, &text, owners, Some(said), "");
        }
    }

    /// Headings with a status line of their own: one task each.
    fn headings(&mut self, all: &[&str], id: &str) {
        let mut at = Path::default();
        let mut last: Option<(usize, String)> = None;
        for l in all {
            if let Some((n, h)) = heading(l) {
                at.step(self, l);
                last = (n > 1 && !h.to_lowercase().contains(&id.to_lowercase()) && at.own != Some(true)).then_some((n, h));
                continue;
            }
            let Some(s) = r().status.captures(l).and_then(|c| cell_state(&c[1])) else { continue };
            if let Some((_, h)) = last.take() {
                let (owners, text) = self.named(&h, at.member);
                self.push(None, &text, owners, Some(s), "");
            }
        }
    }

    /// Who a line is for, and its text without the name when it only says that: "Codex : the engine".
    fn named(&mut self, text: &str, above: Option<Who>) -> (Vec<Who>, String) {
        if let Some((n, rest)) = text.split_once([':', '|', '—', '–']).filter(|(n, _)| n.chars().count() <= 40) {
            if let Some(x) = self.known(n) {
                return (vec![x], rest.trim().to_string());
            }
        }
        if let Some((x, rest)) = self.tagged(text) {
            return (vec![x], rest);
        }
        // Under the heading of an agent, a line that names its AI is still its work.
        let said = who(text, &self.names).map(|i| above.filter(|a| a.0 == i).unwrap_or((i, None)));
        (said.or(above).into_iter().collect(), text.to_string())
    }
}

/// A state at the end of a line: "the engine (in progress)", "the engine — done".
fn tail(text: &str) -> Option<Said> {
    let t = text.trim().trim_end_matches(['.', '*', '_']);
    let end = match t.strip_suffix(')') {
        Some(x) => x.rsplit_once('(')?.1,
        None => [" — ", " – ", " - ", " : ", ": ", " | ", " → ", " -> ", " => "].iter().filter_map(|s| t.rsplit_once(s)).min_by_key(|(_, e)| e.len())?.1,
    };
    if end.split_whitespace().count() > 6 {
        return None;
    }
    by_words(end)
}

/// A heading that only says whose part it is: "Codex", "Part of Claude 2 (lead)". "The engine (Codex)" names a task.
fn only_name(h: &str, name: &str) -> bool {
    const SMALL: [&str; 24] = ["code", "cli", "partie", "part", "section", "de", "d", "du", "of", "for", "pour", "par", "by", "ia", "ai", "agent", "lead", "pilote", "taches", "tasks", "travail", "work", "the", "s"];
    w::fold(h).replace(name, " ").split(|c: char| !c.is_alphanumeric()).all(|x| x.is_empty() || SMALL.contains(&x) || x.bytes().all(|b| b.is_ascii_digit()))
}

/// The headings above a line: whose part it is, and the state they give ("Done").
#[derive(Default)]
struct Path {
    stack: Vec<(usize, Option<Who>, Option<(&'static str, bool)>)>,
    member: Option<Who>,
    state: Option<&'static str>,
    done: bool,
    /// The last heading is the name of an AI.
    own: Option<bool>,
}
impl Path {
    fn step(&mut self, rd: &mut Reader, l: &str) {
        let Some((n, h)) = heading(l) else {
            return;
        };
        while self.stack.last().is_some_and(|x| x.0 >= n) {
            self.stack.pop();
        }
        // "Dev", "Claude (dev)", "Dev: in progress": an agent. "The page (dev)" is a task of an agent.
        let label = h.split([':', '—', '–', '|']).next().unwrap_or("").trim().to_string();
        let whole = rd.known(&label).filter(|x| x.1.is_some());
        let hand = whole.or_else(|| rd.tagged(&h).map(|x| x.0));
        let mut m = who(&h, &rd.names).filter(|_| hand.is_none());
        if m.is_none() && hand.is_none() {
            let known: Vec<String> = KNOWN.iter().map(|s| s.to_string()).collect();
            if let Some(i) = who(&h, &known).filter(|i| h.split_whitespace().count() <= 3 && only_name(&h, KNOWN[*i])) {
                m = rd.team.at(KNOWN[i]);
                rd.sync();
            }
        }
        // "À faire", "Codex : à faire".
        let bare = match (whole, m) {
            (Some(_), _) => h[h.find(&label).map_or(0, |i| i + label.len())..].trim_matches(|c: char| !c.is_alphanumeric()).to_string(),
            (_, Some(i)) => w::fold(&h).replacen(&rd.names[i], " ", 1).trim_matches(|c: char| !c.is_alphanumeric()).to_string(),
            _ => h.clone(),
        };
        let is_name = m.is_some_and(|i| only_name(&h, &rd.names[i])) || (whole.is_some() && bare.is_empty());
        let s = Some(bare).filter(|b| b.split_whitespace().count() <= 4).and_then(|b| heading_state(&b)).map(|s| (s.state, s.done));
        self.own = Some(is_name);
        self.stack.push((n, hand.or(m.map(|i| (i, None))), s));
        self.member = self.stack.iter().rev().find_map(|x| x.1);
        let st = self.stack.iter().rev().find_map(|x| x.2);
        (self.state, self.done) = (st.map(|x| x.0), st.is_some_and(|x| x.1));
    }
}

/// The text of each file, without the list of reserved files.
type Texts<'a> = Vec<(&'a str, Vec<&'a str>)>;
fn is_locks(n: &str) -> bool {
    n.rsplit(['/', '\\']).next().is_some_and(|n| n.eq_ignore_ascii_case("LOCKS.json"))
}
fn texts_of(docs: &[(String, String)]) -> Texts<'_> {
    docs.iter().filter(|(n, _)| !is_locks(n)).map(|(n, t)| (n.as_str(), folder::lines(t).collect())).collect()
}
fn team_of<'a>(own: &Own<'a>, owner_name: &'a str, pr: &'a Privacy) -> Team<'a> {
    let mut team = Team { list: Vec::new(), owner_name, pr, crew: own.members };
    for m in own.members {
        if let Some(i) = team.at(&m.name) {
            team.role(&m.name, Some(m.role.clone()).filter(|r| !r.is_empty()));
            team.list[i].lead |= m.lead;
        }
    }
    team
}
/// The folded names of the AIs, in the order of the list.
fn names_in(team: &Team) -> Vec<String> {
    team.list.iter().map(|m| w::fold(&m.name)).collect()
}

/// What is read of these files for this coordination: its part when there is one, else everything.
struct About<'a> {
    parts: Vec<Vec<&'a str>>,
    whole: Vec<Vec<&'a str>>,
    /// Another coordination is kept in the same files: what is not under this identifier may be its work.
    shared: bool,
    /// The tasks were taken under a heading with this identifier: none of them is older than it.
    titled: bool,
}
/// The tasks: first in the part with this identifier, then in everything, as a list kept elsewhere in the file is its list. Never in
/// everything when another coordination is there.
fn tasks<'a>(rd: &mut Reader, texts: &Texts<'a>, id: &str, past: &[String]) -> About<'a> {
    rd.sync();
    let found: Vec<Section> = texts.iter().map(|(_, t)| section(t, id, &rd.names)).filter(|s| !s.lines.is_empty()).collect();
    let shared = texts.iter().flat_map(|(_, t)| t.iter()).any(|l| match heading(l) {
        Some((_, h)) => names_other(&h, id) && !past.iter().any(|p| names_id(&h, p)),
        None => mark(l, "mission").is_some_and(|m| !m.get("id").is_empty() && !m.get("id").eq_ignore_ascii_case(id) && !past.iter().any(|p| m.get("id").eq_ignore_ascii_case(p))),
    });
    let titled = found.iter().any(|s| s.titled);
    let parts: Vec<Vec<&str>> = found.into_iter().map(|s| s.lines).collect();
    let whole: Vec<Vec<&str>> = if shared { Vec::new() } else { texts.iter().map(|(_, t)| t.clone()).collect() };
    let mut of_its_own = false;
    for (group, of_it) in [(&parts, titled), (&whole, false)] {
        read_all(rd, group, id);
        if !rd.lots.is_empty() {
            of_its_own = of_it;
            break;
        }
    }
    About { parts, whole, shared, titled: of_its_own }
}

/// Each file has its own form: a table here, boxes there.
fn read_all(rd: &mut Reader, group: &[Vec<&str>], id: &str) {
    for t in group.iter() {
        let n = rd.lots.len();
        for way in 0..4 {
            match way {
                0 => rd.tables(t),
                1 => rd.boxes(t),
                2 => rd.lists(t),
                _ => rd.headings(t, id),
            }
            if rd.lots.len() > n || rd.cut {
                break;
            }
        }
    }
}

/// The finished tasks of files where nothing is left to do, as they are when a new coordination is made with them: they belong to the
/// work of before. Empty when something is still open there: that list goes on.
pub fn finished(docs: &[(String, String)], own: &Own) -> Vec<u32> {
    let pr = Privacy::default();
    let mut team = team_of(own, "", &pr);
    let mut rd = Reader { team: &mut team, names: Vec::new(), lots: Vec::new(), prints: Vec::new(), cut: false, said: Vec::new() };
    let about = tasks(&mut rd, &texts_of(docs), own.id, own.past);
    if about.titled || !rd.lots.iter().all(|l| l.is_done() || l.state == "cancelled") { Vec::new() } else { rd.prints }
}

/// What files of the owner's own hold at the moment they choose to wait for the next mission: none of it is that mission.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Before {
    /// The tasks that are finished, and those that were left aside.
    pub old: Vec<u32>,
    pub left: Vec<u32>,
    /// The other missions named there that are older, or over.
    pub ids: Vec<String>,
}

/// Every task of these files, and whether it is settled. Of a file that holds several coordinations, only those of this one.
fn tasks_now(texts: &Texts, own: &Own) -> (Vec<(u32, bool)>, bool) {
    let pr = Privacy::default();
    let mut team = team_of(own, "", &pr);
    let mut rd = Reader { team: &mut team, names: Vec::new(), lots: Vec::new(), prints: Vec::new(), cut: false, said: Vec::new() };
    let about = tasks(&mut rd, texts, own.id, own.past);
    if about.titled && !about.shared {
        // The ones written beside its own part count too.
        (rd.lots, rd.prints, rd.cut) = (Vec::new(), Vec::new(), false);
        read_all(&mut rd, &about.whole, own.id);
    }
    let of = rd.prints.iter().zip(&rd.lots).map(|(p, l)| (*p, l.is_done() || l.state == "cancelled")).collect();
    (of, about.shared)
}

/// The other missions these files name, each with the title its heading gives: on a line of their own, or in a heading with the same
/// letters (`VIDEOS-02` for `VIDEOS-01`).
fn others_in(texts: &Texts, own: &Own) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for l in texts.iter().flat_map(|(_, t)| t.iter()) {
        let (id, title) = match heading(l) {
            Some((_, h)) => {
                let cut = |c: char| !(c.is_alphanumeric() || matches!(c, '-' | '.' | '_'));
                let Some(x) = h.split(cut).map(|w| w.trim_matches(['-', '.', '_'])).find(|w| next::same_letters(w, own.id)) else { continue };
                let rest = h.split_once(x).map_or("", |(_, r)| r).trim_start_matches(|c: char| !c.is_alphanumeric());
                (x.to_string(), plain(rest))
            }
            None => match mark(l, "mission") {
                Some(m) => (m.get("id").to_string(), m.get("title").to_string()),
                None => continue,
            },
        };
        if !folder::good_id(&id) || id.eq_ignore_ascii_case(own.id) || own.past.iter().any(|p| p.eq_ignore_ascii_case(&id)) {
            continue;
        }
        match out.iter().position(|(i, _)| i.eq_ignore_ascii_case(&id)) {
            Some(n) if out[n].1.is_empty() => out[n].1 = title,
            Some(_) => {}
            None if out.len() < 200 => out.push((id, title)),
            None => {}
        }
    }
    out
}
/// The mission `id` of these files is not finished.
fn is_open(docs: &[(String, String)], own: &Own, id: &str, old: &[u32]) -> bool {
    let past: Vec<String> = own.past.iter().cloned().chain([own.id.to_string()]).collect();
    let as_next = Own { id, title: "", old, inherited: true, past: &past, since: 0, files_ms: Some(1), over: None, ..*own };
    matches!(next::end_of(&parse(docs, &as_next, "", &Privacy::default(), i64::MAX / 2), true), next::End::Open | next::End::Unsure)
}

/// `taken`: the missions that have a card. One that has none and comes after this one is the next one already.
pub fn before(docs: &[(String, String)], own: &Own, taken: &[String]) -> Before {
    let texts = texts_of(docs);
    let (now, _) = tasks_now(&texts, own);
    let of = |done: bool| now.iter().filter(|t| t.1 == done).map(|t| t.0).collect::<Vec<u32>>();
    let (old, left) = (of(true), of(false));
    let number = |id: &str| next::split_number(id).map_or(0, |x| x.1);
    let later = |id: &str| next::same_letters(id, own.id) && number(id) > number(own.id) && !taken.iter().any(|t| t.eq_ignore_ascii_case(id)) && is_open(docs, own, id, &old);
    let ids = others_in(&texts, own).into_iter().map(|x| x.0).filter(|id| !later(id)).collect();
    Before { old, left, ids }
}

/// The next mission in the files of this one: a new identifier that is not finished (with its title), or tasks that are not. `known`:
/// the missions that were there before. `Some((None, _))`: tasks without an identifier.
pub fn next_in(docs: &[(String, String)], own: &Own, was: &Before, known: &[String]) -> Option<(Option<String>, String)> {
    let texts = texts_of(docs);
    let new: Vec<(String, String)> = others_in(&texts, own).into_iter().filter(|(id, _)| !known.iter().chain(&was.ids).any(|k| k.eq_ignore_ascii_case(id)) && is_open(docs, own, id, &was.old)).collect();
    let ids: Vec<&str> = new.iter().map(|x| x.0.as_str()).collect();
    if let Some(id) = next::pick_id(own.id, &ids) {
        return new.iter().find(|x| x.0 == id).map(|x| (Some(x.0.clone()), x.1.clone()));
    }
    let (now, shared) = tasks_now(&texts, own);
    // Several coordinations in the same files, or one that is over already: tasks with no identifier may be for any of them.
    let begun = !shared && own.over.is_none() && new.is_empty() && now.iter().any(|(p, done)| !done && !was.left.contains(p));
    begun.then(|| (None, String::new()))
}

/// The AIs of the form with the agents that only these files name (`folder::named_crew`), or nothing. Those of another coordination kept
/// in the same files are not looked at.
fn named_in(own: &Own, texts: &Texts, owner_name: &str, pr: &Privacy) -> Vec<Mate> {
    let crew = if own.inherited { folder::crew_after } else { folder::named_crew };
    let look = |t: &[Vec<&str>]| crew(own.members, "", &t.iter().flat_map(|t| who_cells(t)).collect::<Vec<_>>());
    if look(&texts.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>()).is_empty() {
        return Vec::new();
    }
    let mut team = team_of(own, owner_name, pr);
    let mut rd = Reader { team: &mut team, names: Vec::new(), lots: Vec::new(), prints: Vec::new(), cut: false, said: Vec::new() };
    let about = tasks(&mut rd, texts, own.id, own.past);
    look(if about.parts.is_empty() { &about.whole } else { &about.parts })
}
/// Who does what, in the tables that also say where it stands.
fn who_cells(all: &[&str]) -> Vec<String> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i + 1 < all.len() {
        let table = all[i].contains('|') && all[i + 1].contains('|') && folder::is_rule(&folder::cells(all[i + 1]));
        let cols: Vec<_> = if table { folder::cells(all[i]).iter().map(|h| column(h)).collect() } else { Vec::new() };
        i += 1;
        if !table {
            continue;
        }
        let place = |k: &str| cols.iter().position(|c| *c == Some(k));
        let who = place("owner").or_else(|| place("ai")).filter(|_| place("state").or_else(|| place("tick")).is_some());
        i += 1;
        while let Some(l) = all.get(i).filter(|l| l.contains('|')) {
            out.extend(who.and_then(|p| folder::cells(l).into_iter().nth(p)));
            i += 1;
        }
    }
    out
}

/// What these files say of the coordination. They are all read the same way, whatever their names.
pub fn parse(docs: &[(String, String)], own: &Own, owner_name: &str, pr: &Privacy, now: i64) -> Coordination {
    let texts = texts_of(docs);
    let named = named_in(own, &texts, owner_name, pr);
    let own = &Own { members: if named.is_empty() { own.members } else { &named }, ..*own };
    let mut team = team_of(own, owner_name, pr);

    // The line of this coordination. The one of another mission, kept in the same file, is never taken for it.
    let marks: Vec<Mark> = texts.iter().flat_map(|(_, t)| t.iter()).filter_map(|l| mark(l, "mission")).collect();
    let line = marks.iter().filter(|m| m.get("id").eq_ignore_ascii_case(own.id)).max_by_key(|m| m.at(now));
    if let Some((i, _)) = line.map(|m| m.get("owner").to_string()).filter(|n| !n.is_empty()).and_then(|n| team.doer(&n, |t, n| names_in(t).iter().position(|x| *x == w::fold(n)))) {
        team.list.iter_mut().for_each(|m| m.lead = false);
        team.list[i].lead = true;
    }

    let mut rd = Reader { team: &mut team, names: Vec::new(), lots: Vec::new(), prints: Vec::new(), cut: false, said: Vec::new() };
    let About { mut parts, whole, shared, titled } = tasks(&mut rd, &texts, own.id, own.past);
    // The heading of the mission before got the identifier of this one: what was finished under it is not of this one.
    let renamed = || own.inherited && !texts.iter().flat_map(|(_, t)| t.iter()).filter_map(|l| heading(l)).any(|(_, h)| own.past.iter().any(|p| names_id(&h, p)));
    if let Some(o) = own.over {
        // The files are about another one by now: of them, only its own tasks.
        (rd.lots, rd.prints, rd.cut) = (Vec::new(), Vec::new(), false);
        read_all(&mut rd, &texts.iter().map(|(_, t)| t.clone()).collect::<Vec<_>>(), own.id);
        let (mut left, mut prints) = (o.tasks.clone(), std::mem::take(&mut rd.prints).into_iter());
        rd.lots.retain(|l| {
            let at = prints.next().and_then(|p| left.iter().position(|x| *x == p)).filter(|_| l.is_done() || l.state == "cancelled");
            at.map(|i| left.swap_remove(i)).is_some()
        });
        rd.said.clear();
        parts = vec![Vec::new()];
    } else if !own.old.is_empty() && (!titled || renamed()) {
        let (mut old, mut prints) = (own.old.to_vec(), std::mem::take(&mut rd.prints).into_iter());
        rd.lots.retain(|l| {
            let at = prints.next().and_then(|p| old.iter().position(|x| *x == p)).filter(|_| l.is_done());
            if let Some(i) = at.filter(|_| own.inherited) {
                old.swap_remove(i); // a new task may have the words of an old one: each counts for one
            }
            at.is_none()
        });
    }
    let parts_empty = parts.is_empty();
    let about = if parts_empty { &whole } else { &parts };
    let mut share = None;
    for t in about {
        let mut at = Path::default();
        for l in t {
            if heading(l).is_some() {
                at.step(&mut rd, l);
            } else if let Some(s) = r().status.captures(l).and_then(|c| cell_state(&c[1])) {
                if at.member.is_some() || at.stack.len() < 2 {
                    rd.said.push((at.member, s));
                }
            }
            share = r().percent.captures(l).and_then(|c| c[1].parse::<u32>().ok()).filter(|n| *n <= 100).or(share);
        }
    }
    let Reader { lots, cut, said, .. } = rd;

    // Reports, wherever they are written.
    for (name, t) in &texts {
        for m in t.iter().filter_map(|l| mark(l, "report")).filter(|m| m.get("mission").eq_ignore_ascii_case(own.id) || (m.get("mission").is_empty() && !shared)) {
            let key = folder::key_of(m.get("agent"));
            let Some(x) = team.list.iter_mut().find(|x| folder::may_be_same(&x.key, &key)) else { continue };
            let when = m.at(now);
            if x.report_state.is_some() && when < x.report_ms {
                continue;
            }
            let s = state_of(m.get("status"), m.get("step"));
            x.report_state = Some(if DONE.contains(&s) && !x.lead { "delivered" } else { s });
            x.report_ms = when;
            x.rev = Some(m.get("rev").to_string()).filter(|v| !v.is_empty() && v.len() <= 6);
            x.report = Some(name.to_string());
            x.note = if matches!(s, "decision" | "blocked") { w::blocker(t.iter().copied()).map(|n| pr.clean(&n)) } else { None };
        }
    }
    // The places of `said` are those of the list as it was read: kept by key before the lead goes first.
    let told_by: Vec<(String, Option<usize>, &'static str)> = said.iter().filter_map(|(m, s)| m.and_then(|(i, a)| Some((team.list.get(i)?.key.clone(), a, s.state)))).collect();
    team.list.sort_by_key(|m| !m.lead);

    // Written since it was made; when several coordinations share the files, only what names this one tells that it began.
    let changed = own.files_ms.is_some_and(|t| t > own.since) && !(shared && parts.is_empty());
    let told = said.iter().rev().find(|(m, _)| m.is_none()).map(|(_, s)| (s.state, s.done));
    let state = match line {
        Some(m) => state_of(m.get("status"), m.get("step")),
        None if !changed => "ready",
        None => told.filter(|t| t.0 != "unknown").map_or_else(|| worked_out(&lots), |t| t.0),
    };
    let state = if state == "unknown" { if changed { worked_out(&lots) } else { "ready" } } else { state };
    // "Finished", said of the mission before in the same files.
    let state = if own.inherited && line.is_none() && matches!(state, "delivered" | "validated" | "closed") { worked_out(&lots) } else { state };
    let state = if own.over.is_some() { "closed" } else { state };
    let heading_of = |m: &Mark| Some(m.get("title").to_string()).filter(|t| !t.is_empty());
    let locks = docs.iter().find(|(n, _)| is_locks(n)).map(|(_, t)| t.as_str());
    let at = line.and_then(|m| m.at(now));
    let mut level = own.level;
    for l in about.iter().flatten() {
        level = level.or_else(|| w::level(l));
    }
    let mut c = finish(Parts { id: own.id.to_string(), at, state, no_locks: locks.is_none(), locks, team, lots, cut }, owner_name, pr);
    for (key, agent, state) in told_by {
        if let Some(m) = c.members.iter_mut().find(|m| m.key == key) {
            if let Some(h) = agent.and_then(|a| m.agents.get_mut(a)) {
                // One of its agents says where it stands: its AI is at work when nothing else tells.
                if h.total == 0 || matches!(state, "blocked" | "decision") {
                    h.state = state;
                }
                if m.from == "none" && !matches!(state, "unknown" | "waiting") {
                    (m.state, m.from) = ("doing", "mission");
                }
                continue;
            }
            if matches!(m.from, "none" | "mission") || matches!(state, "blocked" | "decision") {
                (m.state, m.from) = (state, "mission");
            }
        }
    }
    c.title = line.and_then(heading_of).or_else(|| Some(own.title.to_string())).map(|t| pr.clean(&t)).filter(|t| !t.is_empty());
    c.level = level;
    // A list that was cut, or a state nobody understands: no percentage rather than a wrong one.
    c.progress = if cut { None } else { c.progress };
    if c.lots.is_empty() {
        // "100 %" written before it was made is the work of before.
        c.progress = share.filter(|n| (changed || *n < 100) && !(own.inherited && parts_empty)).map(|percent| Progress { done: 0, total: 0, percent, weighted: false });
    }
    if let Some(o) = own.over.filter(|_| c.lots.is_empty() && !cut) {
        c.progress = (o.total > 0).then(|| Progress { done: o.done, total: o.total, percent: 100, weighted: false });
    }
    if own.inherited {
        // The team is the one of before, until the documents say who takes part.
        let named = |m: &folder::Member| m.total > 0 || m.report_state.is_some() || c.lots.iter().any(|l| l.owners.contains(&m.key)) || m.from != "none";
        if folder::is_written(c.members.iter().filter(|m| named(m)).count(), &c.lots) {
            let keep: Vec<bool> = c.members.iter().map(|m| m.lead || named(m)).collect();
            let mut keep = keep.into_iter();
            c.members.retain(|_| keep.next().unwrap_or(true));
        }
    }
    // No line says that the mission is closed in these files: nobody is asked to close it.
    c.to_close &= line.is_some();
    let files = own.files_ms.filter(|t| changed && *t <= now);
    c.updated_ms = c.updated_ms.max(files).max(Some(own.since).filter(|t| *t > 0));
    c
}

/// The state of a mission whose files do not say it: what its tasks tell.
fn worked_out(lots: &[Lot]) -> &'static str {
    let kept: Vec<&Lot> = lots.iter().filter(|l| l.state != "cancelled").collect();
    if !kept.is_empty() && kept.iter().all(|l| l.is_done()) { "delivered" } else { "doing" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::made::Helper;
    const NOW: i64 = 1_798_300_000_000;

    fn docs(files: &[(&str, &str)]) -> Vec<(String, String)> {
        files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect()
    }
    fn own(old: &[u32], written: bool) -> Own<'_> {
        static TEAM: OnceLock<Vec<Mate>> = OnceLock::new();
        let members = TEAM.get_or_init(|| vec![mate("Claude", "Lead", &[]), mate("Codex", "", &[])]);
        Own { id: "atlas-004", title: "The engine", level: Some("simple"), members, since: NOW - 10_000, files_ms: Some(NOW - if written { 1_000 } else { 50_000 }), old, ..Own::default() }
    }
    fn read(files: &[(&str, &str)]) -> Coordination {
        parse(&docs(files), &own(&[], true), "Aurore", &Privacy::default(), NOW)
    }
    /// Made while the file held `before`, and read now that it holds `after`. The same text twice: nothing was written yet.
    fn then(before: &str, after: &str) -> Coordination {
        let old = finished(&docs(&[("agent.md", before)]), &own(&[], false));
        parse(&docs(&[("agent.md", after)]), &own(&old, before != after), "Aurore", &Privacy::default(), NOW)
    }
    /// The first one of a list leads: here, the one that is called Claude.
    fn mate(name: &str, role: &str, agents: &[&str]) -> Mate {
        Mate { name: name.into(), role: role.into(), lead: name == "Claude", agents: agents.iter().map(|a| Helper { name: a.to_string(), about: String::new() }).collect() }
    }
    /// One AI that leads its own agents, and another one beside.
    fn with_agents(t: &str) -> Coordination {
        let team = [mate("Claude", "", &["orchestrateur", "dev", "concepteur", "code-reviewer", "tests"]), mate("Codex", "", &["explorer", "tests"])];
        let o = Own { id: "atlas-004", title: "The engine", level: None, members: &team, since: NOW - 10_000, files_ms: Some(NOW - 1_000), ..Own::default() };
        parse(&docs(&[("suivi.md", t)]), &o, "Aurore", &Privacy::default(), NOW)
    }
    /// `Codex: explorer 1/2 doing`: the agents of each AI that have something to do.
    fn hands(c: &Coordination) -> Vec<String> {
        c.members.iter().flat_map(|m| m.agents.iter().filter(|h| h.state != "none").map(|h| format!("{}: {} {}/{} {}", m.name, h.name, h.done, h.total, h.state))).collect()
    }
    fn names(c: &Coordination) -> Vec<&str> {
        c.members.iter().map(|m| m.name.as_str()).collect()
    }

    #[test]
    fn an_agent_named_in_a_table_is_its_ai_at_work_and_not_one_more_ai() {
        let t = "| Tâche | Qui | État |\n|---|---|---|\n| Le moteur | dev | fait |\n| La page | Claude (dev) | en cours |\n| Les plans | @concepteur | à faire |\n| La relecture | Claude Code Reviewer | à faire |\n| La carte | Codex (explorer) | fait |\n| Les essais | tests (Codex) | en cours |\n| Le bilan | l'orchestrateur | à faire |\n| Le reste | Claude | à faire |\n";
        let c = with_agents(t);
        assert_eq!(names(&c), ["Claude", "Codex"]);
        assert_eq!(hands(&c), ["Claude: orchestrateur 0/1 assigned", "Claude: dev 1/2 doing", "Claude: concepteur 0/1 assigned", "Claude: code-reviewer 0/1 assigned", "Codex: explorer 1/1 delivered", "Codex: tests 0/1 doing"]);
        assert_eq!((of(&c, "CLAUDE").done, of(&c, "CLAUDE").total, of(&c, "CODEX").total), (1, 6, 2));
        assert_eq!(bar(&c), (2, 8, 25));
        assert_eq!(c.lots[0].owners, ["CLAUDE"]);
        assert_eq!((c.lots[0].agents[0].ai.as_str(), c.lots[0].agents[0].name.as_str()), ("CLAUDE", "dev"));
        assert!(c.lots[7].agents.is_empty());
    }

    #[test]
    fn agents_that_only_the_files_name_are_there_too() {
        let team = [mate("Claude", "", &[]), mate("Codex", "", &[])];
        let o = Own { id: "atlas-004", title: "The engine", level: None, members: &team, since: NOW - 10_000, files_ms: Some(NOW - 1_000), ..Own::default() };
        let read = |t: &str| parse(&docs(&[("suivi.md", t)]), &o, "Aurore", &Privacy::default(), NOW);
        let rows = "| Tâche | Qui | État |\n|---|---|---|\n| Les piles | Claude (Maçon) | fait |\n| Le verre | Claude (Vitrail) | en cours |\n| Le tri | Codex (relecture) | à faire |\n";
        let c = read(&format!("{rows}\n## Notes\n- [ ] Maçon : le parapet\n"));
        assert_eq!((names(&c), hands(&c)), (vec!["Claude", "Codex"], vec!["Claude: Maçon 1/1 delivered".to_string(), "Claude: Vitrail 0/1 doing".to_string()]));
        // Kept in the same file, the agents of another coordination stay its own.
        let c = read(&format!("# atlas-003\n\n{rows}\n# atlas-004\n\n| Tâche | Qui | État |\n|---|---|---|\n| Le pont | Claude | en cours |\n"));
        assert!(c.members.iter().all(|m| m.agents.is_empty()), "{:?}", c.members);
    }

    #[test]
    fn boxes_lists_and_headings_name_agents_too() {
        let c = with_agents("# atlas\n\n## Dev\n- [x] Le moteur\n- [ ] La page\n\n## Codex\n- [ ] La carte\n- [ ] explorer : les fichiers\n\n## Divers\n- [ ] @concepteur les plans\n- [ ] relire tout (code-reviewer)\n- [ ] le design de la page\n");
        assert_eq!(names(&c), ["Claude", "Codex"]);
        assert_eq!(hands(&c), ["Claude: dev 1/2 assigned", "Claude: concepteur 0/1 assigned", "Claude: code-reviewer 0/1 assigned", "Codex: explorer 0/1 assigned"]);
        assert_eq!(c.lots[4].result, "les plans");
        assert!(c.lots[6].owners.is_empty(), "a word of a sentence is nobody");
        let c = with_agents("## À faire\n- Claude (dev) : la page\n- concepteur : les plans\n\n## Fait\n- dev : le moteur\n");
        assert_eq!(hands(&c).len(), 2);
        assert_eq!(names(&c), ["Claude", "Codex"]);
        let c = with_agents("## La page (dev)\nÉtat : en cours\n\n## Dev : terminé\n\n## Claude (concepteur)\n- [ ] les plans\n");
        assert_eq!(names(&c), ["Claude", "Codex"]);
        assert_eq!(hands(&c), ["Claude: dev 0/0 doing", "Claude: concepteur 0/1 assigned"]);
    }

    #[test]
    fn an_agent_says_where_it_stands_without_any_task() {
        let c = with_agents("| Agent | État |\n|---|---|\n| dev | en cours |\n| concepteur | terminé |\n");
        assert_eq!(hands(&c), ["Claude: dev 0/0 doing", "Claude: concepteur 0/0 delivered"]);
        assert_eq!((of(&c, "CLAUDE").state, of(&c, "CODEX").state), ("doing", "unknown"));
        assert!(c.progress.is_none());
    }

    #[test]
    fn an_agent_added_since_goes_to_the_one_that_leads() {
        let c = with_agents("| Tâche | Qui | État |\n|---|---|---|\n| Les textes | rédacteur | en cours |\n| Le son | Claude (monteur) | à faire |\n| Le tri | Codex (relecture) | à faire |\n| Le reste | pilote | à faire |\n| L'aide | Gemini | à faire |\n");
        assert_eq!(names(&c), ["Claude", "Codex", "Gemini"]);
        assert_eq!(hands(&c), ["Claude: rédacteur 0/1 doing", "Claude: monteur 0/1 assigned"]);
        assert_eq!(of(&c, "CLAUDE").total, 3);
    }

    fn bar(c: &Coordination) -> (usize, usize, u32) {
        c.progress.as_ref().map(|p| (p.done, p.total, p.percent)).expect("a progress")
    }
    fn of<'a>(c: &'a Coordination, key: &str) -> &'a folder::Member {
        c.members.iter().find(|m| m.key == key).unwrap_or_else(|| panic!("{key} in {:?}", c.members))
    }
    fn states(c: &Coordination) -> Vec<&'static str> {
        c.lots.iter().map(|l| l.state).collect()
    }

    #[test]
    fn one_file_with_boxes_for_two_ais() {
        let c = read(&[("agent.md", "# Notre projet\n\nRegles : on se parle ici.\n\n## Claude\n- [x] Le moteur\n- [ ] La page (en cours)\n\n## Codex\n- [x] Les tests\n- [ ] La relecture\n")]);
        assert_eq!(bar(&c), (2, 4, 50));
        assert_eq!(states(&c), ["delivered", "doing", "delivered", "assigned"]);
        assert_eq!(c.lots[1].owners, ["CLAUDE"]);
        assert_eq!(c.lots[3].owners, ["CODEX"]);
        assert_eq!((of(&c, "CLAUDE").done, of(&c, "CLAUDE").total), (1, 2));
        assert_eq!(of(&c, "CLAUDE").state, "doing");
        assert_eq!(c.state, "doing");
        assert!(!c.to_close, "nothing says in the file that it is closed");
        assert_eq!(c.title.as_deref(), Some("The engine"));
    }

    #[test]
    fn a_table_in_the_words_of_anybody() {
        let t = "| Tâche | Qui | Fait |\n|---|---|---|\n| Le moteur | Claude | ✅ |\n| La page | Codex | en cours |\n| Les tests | les deux | |\n| Le son | Codex | 50 % |\n| Abandon | Codex | annulé |\n";
        let c = read(&[("Suivi IA.txt", t)]);
        assert_eq!(states(&c), ["delivered", "doing", "assigned", "doing", "cancelled"]);
        assert_eq!(bar(&c), (1, 4, 37), "a half counts as a half");
        assert_eq!(c.lots[2].owners, ["CLAUDE", "CODEX"]);
        assert_eq!(c.lots[0].result, "Le moteur");
    }

    #[test]
    fn done_is_the_last_word_when_nobody_checks() {
        let c = read(&[("plan.md", "| # | Task | Owner | Status |\n|---|---|---|---|\n| A | Engine | Codex | Done |\n| B | Page | Claude | Done, to be checked |\n| C | Old | Codex | Validated |\n")]);
        assert_eq!(c.lots.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
        assert_eq!(bar(&c), (2, 3, 66));
    }

    #[test]
    fn everything_finished_says_so_without_asking_to_close() {
        let c = read(&[("a.md", "- [x] One\n- [x] Two\n")]);
        assert_eq!(bar(&c), (2, 2, 100));
        assert_eq!(c.state, "delivered");
        assert!(!c.to_close);
    }

    #[test]
    fn lists_under_headings_and_lines_that_say_their_state() {
        let c = read(&[("todo.txt", "A FAIRE :\n- La page\n- Codex : les tests\n\nEN COURS :\n- Le moteur\n\nFAIT :\n- Le plan\n- Le logo\n")]);
        assert_eq!(states(&c), ["waiting", "assigned", "doing", "delivered", "delivered"]);
        assert_eq!(c.lots[1].owners, ["CODEX"]);
        assert_eq!(c.lots[1].result, "les tests");
        assert_eq!(bar(&c), (2, 5, 40));
        let c = read(&[("todo.md", "## Work\n- the engine — done\n- the page (in progress)\n- a remark about nothing\n")]);
        assert_eq!(states(&c), ["delivered", "doing"]);
    }

    #[test]
    fn headings_with_a_status_line() {
        let c = read(&[("x.md", "# Plan\n## The engine (Codex)\nStatus: done\nText.\n## The page\n**Statut :** en cours\n")]);
        assert_eq!(states(&c), ["delivered", "doing"]);
        assert_eq!(c.lots[0].owners, ["CODEX"]);
        assert_eq!(bar(&c), (1, 2, 50));
    }

    #[test]
    fn only_the_part_with_its_identifier_is_counted_when_there_is_one() {
        let t = "# Rules\n- [x] old thing\n\n## atlas-003 before\n- [x] a\n- [x] b\n\n## atlas-004 | The engine\n### Claude\n- [x] c\n### Codex\n- [ ] d\n\n## atlas-0045\n- [x] e\n";
        let c = read(&[("AGENTS.md", t)]);
        assert_eq!(bar(&c), (1, 2, 50));
    }

    #[test]
    fn a_file_without_any_task_is_read_without_error() {
        let c = read(&[("agent.md", "# Rules\nBe kind.\n\n## Codex\nEtat : bloqué, il manque la clé\n")]);
        assert!(c.progress.is_none() && c.lots.is_empty());
        assert_eq!(of(&c, "CODEX").state, "blocked");
        assert_eq!(c.members.len(), 2);
        let c = read(&[("agent.md", "Avancement : 40 %\n")]);
        assert_eq!(bar(&c), (0, 0, 40));
        let c = read(&[("empty.md", "")]);
        assert_eq!((c.state, c.members.len()), ("doing", 2));
    }

    #[test]
    fn nothing_was_written_since_it_was_made() {
        let docs = vec![("agent.md".to_string(), "# Rules\n".to_string())];
        let own = Own { id: "atlas-004", title: "x", level: None, members: &[mate("Claude", "", &[])], since: NOW, files_ms: Some(NOW - 5_000), ..Own::default() };
        assert_eq!(parse(&docs, &own, "", &Privacy::default(), NOW).state, "ready");
    }

    #[test]
    fn a_mission_line_and_reports_in_the_same_file_are_followed() {
        let t = "<!-- mission id=\"atlas-004\" status=\"in_progress\" owner=\"Claude\" title=\"Both\" updated=\"2026-12-26T10:00+01:00\" -->\n| Lot | Responsable | État |\n|---|---|---|\n| A | Codex | Terminée |\n<!-- report mission=\"atlas-004\" agent=\"Codex\" status=\"blocked\" updated=\"2026-12-26T11:00+01:00\" -->\n";
        let c = read(&[("together.md", t)]);
        assert_eq!(c.state, "doing");
        assert_eq!(c.title.as_deref(), Some("Both"));
        assert_eq!(of(&c, "CODEX").state, "blocked");
        assert_eq!(bar(&c), (1, 1, 100));
    }

    #[test]
    fn an_ai_is_found_by_its_heading_even_when_the_form_forgot_it() {
        let c = read(&[("a.md", "## Gemini\n- [x] Pictures\n## Notes\n- [ ] Later\n")]);
        assert_eq!(of(&c, "GEMINI").total, 1);
        assert!(c.lots[1].owners.is_empty());
    }

    #[test]
    fn a_box_that_holds_others_is_not_counted_twice() {
        let c = read(&[("a.md", "- [ ] Engine\n  - [x] one\n  - [x] two\n- [ ] Page\n")]);
        assert_eq!(bar(&c), (2, 3, 66));
    }

    #[test]
    fn files_of_any_windows_program_are_read() {
        let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain("- [x] été\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&utf16), "- [x] été\n");
        assert_eq!(decode(b"\xef\xbb\xbf- [x] a"), "- [x] a");
        assert_eq!(decode(b"Termin\xe9"), "Terminé");
        assert!(is_binary(b"PK\x03\x04\0\0") && !is_binary(&utf16) && !is_binary(b"abc"));
    }

    #[test]
    fn strange_texts_never_stop_it() {
        for t in ["|||\n|-|\n||||", "- [", "- [x]", "#", "####### x", "**", "| a |\n|---|", "- [x] é\u{301}️\n\u{0}", ":\n::\n- :", "== ==\n-- --", "|État|\n|--|\n|ok|"] {
            let _ = read(&[("a.md", t)]);
        }
        let long = "- [ ] x\n".repeat(5000);
        let c = read(&[("a.md", &long)]);
        assert_eq!(c.lots.len(), MAX_LOTS);
        assert!(c.progress.is_none(), "a part of the list is not the progress");
    }

    #[test]
    fn a_heading_with_a_task_and_a_name_is_a_task_and_a_name_alone_is_a_part() {
        assert!(only_name("Partie de Codex", "codex") && only_name("Claude 2 (pilote)", "claude 2") && only_name("3. Codex", "codex"));
        assert!(!only_name("The engine (Codex)", "codex"));
    }

    const LINE: &str = "<!-- mission id=\"atlas-004\" status=\"in_progress\" owner=\"Claude\" title=\"The engine\" updated=\"2026-12-26T10:00+01:00\" -->\n";

    #[test]
    fn what_was_finished_before_is_not_the_progress_of_the_new_one() {
        let old = "# Suivi\n- [x] Le plan\n- [x] Le logo\n";
        let c = then(old, old);
        assert_eq!((c.state, c.progress.is_none(), c.lots.len()), ("ready", true, 0), "nothing of it began");
        // Only the line of the mission was added, above the old list or below it.
        for t in [format!("{LINE}{old}"), format!("{old}\n{LINE}")] {
            let c = then(old, &t);
            assert_eq!((c.state, c.progress.is_none(), c.to_close), ("doing", true, false), "{t}");
        }
        // The new tasks in the old list, or in their own part.
        assert_eq!(bar(&then(old, &format!("{old}- [x] Le moteur\n- [ ] La page\n"))), (1, 2, 50));
        assert_eq!(bar(&then(old, &format!("{old}\n## atlas-004\n{LINE}- [x] Le plan\n- [ ] La page\n"))), (1, 2, 50), "the same words in its own part are its task");
        // A list that is still going on is the one of this work.
        let open = "- [x] Le plan\n- [ ] Le logo\n";
        assert_eq!((bar(&then(open, open)), then(open, open).state), ((1, 2, 50), "ready"));
        let all = "Avancement : 100 %\n";
        assert!(then(all, all).progress.is_none());
    }

    #[test]
    fn another_mission_in_the_same_file_keeps_its_line_and_its_tasks() {
        let other = "## atlas-003\n<!-- mission id=\"atlas-003\" status=\"in_progress\" owner=\"Codex\" title=\"Before\" updated=\"2026-12-26T10:00+01:00\" -->\n- [x] a\n- [ ] b\n";
        for (before, after) in [(other, other), (other, &*format!("{other}- [x] c\n"))] {
            let c = then(before, after);
            assert_eq!((c.state, c.title.as_deref(), c.lots.len(), c.progress.is_none()), ("ready", Some("The engine"), 0, true));
            assert!(of(&c, "CLAUDE").lead && !of(&c, "CODEX").lead);
        }
        let c = then(other, &format!("{other}\n## atlas-004\n- [x] c\n"));
        assert_eq!((bar(&c), c.state), ((1, 1, 100), "delivered"));
        // Without headings, the line of each opens its part.
        let c = then("x", &format!("{LINE}- [ ] mine\n{}", other.replace("## atlas-003\n", "")));
        assert_eq!(bar(&c), (0, 1, 0));
        // A mission with other letters is another one too.
        let c = then("x", "<!-- mission id=\"HUB-10\" status=\"in_progress\" owner=\"Codex\" title=\"Hub\" -->\n- [x] a\n");
        assert_eq!((c.state, c.progress.is_none()), ("ready", true));
    }

    #[test]
    fn done_that_is_taken_back_is_not_done() {
        let row = |s: &str| {
            let c = read(&[("a.md", &format!("| Task | State |\n|---|---|\n| a | {s} |\n"))]);
            (c.lots[0].state, c.progress.map(|p| p.percent))
        };
        for (s, n) in [("Terminé à 50 %", 50), ("Done 80%", 80), ("Fait à 30 %", 30), ("En cours (60 %)", 60), ("Terminé mais pas testé", 0), ("Fait, mais il reste la doc", 0), ("Done but not tested", 0), ("Fait (pas encore relu)", 0), ("Presque fini", 0)] {
            let got = row(s);
            assert!(got == ("doing", Some(n)) || (s == "Presque fini" && got == ("unknown", None)), "{s}: {got:?}");
        }
        for s in ["Terminé", "Terminées", "Terminé le 12", "Fait par Codex", "Fait le 3/5", "Réalisé", "Done, no problem", "100 %", "Terminé à 100 %", "Corrigé", "Validés", "✅"] {
            let got = row(s);
            assert!(matches!(got.0, "delivered" | "validated") && got.1 == Some(100), "{s}: {got:?}");
        }
    }

    #[test]
    fn each_file_counts_in_its_own_form() {
        let c = read(&[("claude.md", "| Task | State |\n|---|---|\n| a | Done |\n"), ("codex.txt", "- [ ] b\n"), ("notes.txt", "FAIT :\n- c\n")]);
        assert_eq!((bar(&c), states(&c)), ((2, 3, 66), vec!["delivered", "waiting", "delivered"]));
    }

    #[test]
    fn a_state_nobody_understands_gives_no_percentage() {
        let c = read(&[("a.md", "| Task | State |\n|---|---|\n| a | Terminé |\n| b | zorglub |\n")]);
        assert!(c.progress.is_none());
        assert_eq!(c.lots[1].raw.as_deref(), Some("zorglub"));
    }

    #[test]
    fn its_part_is_not_cut_by_a_heading_inside_it_that_names_it_again() {
        let c = read(&[("a.md", "## atlas-004\n### Claude (atlas-004)\n- [x] a\n### Codex\n- [ ] b\n## After\n- [x] c\n")]);
        assert_eq!(bar(&c), (1, 2, 50));
    }

    #[test]
    fn a_plain_text_has_parts_too() {
        for (open, close) in [("=== atlas-004 ===", "=== Vieux travaux ==="), ("--- atlas-004 ---", "--- Vieux ---"), ("atlas-004 :", "=== Vieux ==="), ("atlas-004 : le moteur :", "atlas-003 :"), ("**atlas-004**", "## Vieux")] {
            let t = format!("=== Avant ===\n- [x] z\n\n{open}\nClaude :\n- [x] a\nCodex :\n- [ ] b\n\n{close}\n- [x] c\n- [x] d\n");
            assert_eq!(bar(&read(&[("suivi.txt", &t)])), (1, 2, 50), "{open}");
        }
        let t = "=== atlas-004 ===\n=== Claude ===\n- [x] a\n=== À faire ===\n- b\n=== Autre ===\n- [x] c\n";
        assert_eq!(bar(&read(&[("suivi.txt", t)])), (1, 1, 100), "boxes come first, and the other part is left out");
    }

    #[test]
    fn a_column_with_a_name_or_a_date_is_not_the_state() {
        let t = "| Tâche | Fait par | Terminé le | État |\n|---|---|---|---|\n| a | Codex | 12/10 | Terminé |\n| b | Claude | | En cours |\n";
        let c = read(&[("a.md", t)]);
        assert_eq!((states(&c), bar(&c)), (vec!["delivered", "doing"], (1, 2, 50)));
        assert_eq!(c.lots[0].owners, ["CODEX"]);
        let c = read(&[("a.md", "| Tâche | IA | % |\n|---|---|---|\n| a | Codex | 100 % |\n| b | Claude | 20 % |\n")]);
        assert_eq!(bar(&c), (1, 2, 60));
        // Reserved files are not tasks.
        let c = read(&[("a.md", "- [x] a\n- [ ] b\n\n| Fichier | IA | État |\n|---|---|---|\n| x.rs | Codex | Terminé |\n")]);
        assert_eq!(bar(&c), (1, 2, 50));
        assert!(!c.lots.iter().any(|l| l.result.contains("x.rs")));
    }

    #[test]
    fn a_heading_that_starts_like_a_state_is_not_one() {
        let c = read(&[("a.md", "## Done when\n- the page opens\n- no error\n")]);
        assert!(c.lots.is_empty() && c.progress.is_none());
        let c = read(&[("a.md", "## Tâches terminées (2)\n- a\n- b\n## Codex : à faire\n- c\n## En cours\n- d\n")]);
        assert_eq!((states(&c), bar(&c)), (vec!["delivered", "delivered", "assigned", "doing"], (2, 4, 50)));
        assert_eq!(c.lots[2].owners, ["CODEX"]);
        let c = read(&[("a.md", "## Cursor styles\n- [x] a\n## Claude Code\n- [ ] b\n")]);
        assert_eq!(c.members.len(), 2, "no AI called Cursor works here");
    }

    #[test]
    fn a_private_name_is_kept_out_of_the_numbers_too() {
        let d = docs(&[("a.md", "| Ref | Task | State |\n|---|---|---|\n| Secretplace-1 | a | Done |\n")]);
        let c = parse(&d, &own(&[], true), "Aurore", &Privacy::new(&["Secretplace".into()]), NOW);
        assert_eq!(c.lots[0].id, "[private]-1");
    }

    #[test]
    fn the_table_shown_in_the_prompt_is_understood() {
        for t in ["# Notes\nblabla\n\n## atlas-004 The engine\n<!-- mission id=\"atlas-004\" project=\"atlas\" status=\"in_progress\" owner=\"Claude\" title=\"The engine\" updated=\"2026-12-26T10:00+01:00\" -->\n\n| Tâche | IA | État |\n|---|---|---|\n| Le moteur | Codex | Terminé |\n| La page | Claude | En cours |\n| Les tests | Codex | À faire |\n| La relecture | Claude | En relecture |\n",
                  "## atlas-004\n| Task | AI | State |\n|---|---|---|\n| The engine | Codex | Done |\n| The page | Claude | In progress |\n| The tests | Codex | To do |\n| The review | Claude | In review |\n"] {
            let c = read(&[("agent.md", t)]);
            assert_eq!(states(&c), ["delivered", "doing", "assigned", "review"], "{t}");
            assert_eq!(bar(&c), (1, 4, 25));
            assert_eq!(c.lots[0].owners, ["CODEX"]);
            assert_eq!((c.state, c.title.as_deref()), ("doing", Some("The engine")));
        }
    }

    // ---- the next mission in the same files

    fn first<'a>(team: &'a [Mate]) -> Own<'a> {
        Own { id: "FILMS-01", title: "The first film", members: team, since: NOW - 90_000, files_ms: Some(NOW - 50_000), ..Own::default() }
    }
    fn crew() -> [Mate; 2] {
        let mut t = [mate("Claude", "Pictures", &["dev", "tests"]), mate("Codex", "Sound", &[])];
        t[0].agents[0].about = "writes it".into();
        t
    }
    /// The file when the first one ended, then what is written in it: the next mission that is found, as it is read.
    fn goes_on(done: &str, after: &str) -> Option<(Option<String>, String, Coordination)> {
        let team = crew();
        let was = before(&docs(&[("suivi.md", done)]), &first(&team), &[]);
        let texts = docs(&[("suivi.md", after)]);
        let (id, title) = next_in(&texts, &first(&team), &was, &["FILMS-01".into()])?;
        let past = ["FILMS-01".to_string()];
        let name = id.clone().unwrap_or("FILMS-02".into());
        let o = Own { id: &name, title: &title, members: &team, since: NOW - 40_000, files_ms: Some(NOW - 1_000), old: &was.old, inherited: true, past: &past, ..Own::default() };
        let c = parse(&texts, &o, "Aurore", &Privacy::default(), NOW);
        Some((id, title, c))
    }
    const DONE_TABLE: &str = "# Films\n\n| Task | Who | State |\n|---|---|---|\n| Script | Claude | done |\n| Review | Codex | done |\n";

    #[test]
    fn tasks_added_to_a_finished_list_are_the_next_mission() {
        assert!(goes_on(DONE_TABLE, DONE_TABLE).is_none());
        assert!(goes_on(DONE_TABLE, &format!("{DONE_TABLE}| Poster | Codex | done |\n")).is_none(), "one more finished task starts nothing");
        let (id, _, c) = goes_on(DONE_TABLE, &format!("{DONE_TABLE}| Cut | Claude (dev) | doing |\n| Review | Codex | done |\n")).unwrap();
        assert_eq!((id, c.state, bar(&c)), (None, "doing", (1, 2, 50)), "what was finished before is not counted, a new task with the same words is");
        assert_eq!(hands(&c), ["Claude: dev 0/1 doing"]);
        assert_eq!((of(&c, "CLAUDE").role.as_deref(), of(&c, "CODEX").role.as_deref()), (Some("Pictures"), Some("Sound")));
        // A mission closed by its line with one task left aside: that one starts nothing.
        let left = "<!-- mission id=\"FILMS-01\" status=\"completed\" -->\n- [x] Script\n- [ ] Poster\n";
        assert!(goes_on(left, left).is_none());
        assert!(goes_on(left, &format!("{left}- [ ] Cut\n")).is_some());
    }

    #[test]
    fn a_new_identifier_in_the_same_file_is_the_next_mission() {
        let line = |id: &str, status: &str| format!("<!-- mission id=\"{id}\" title=\"About {id}\" owner=\"Claude\" status=\"{status}\" -->\n");
        // The line is replaced, above the same list.
        let was = line("FILMS-01", "completed") + DONE_TABLE;
        let (id, _, c) = goes_on(&was, &(line("FILMS-02", "in_progress") + DONE_TABLE)).unwrap();
        assert_eq!((id.as_deref(), c.title.as_deref(), c.state, c.lots.len(), c.progress.is_none()), (Some("FILMS-02"), Some("About FILMS-02"), "doing", 0, true));
        assert_eq!(names(&c), ["Claude", "Codex"], "nobody is named yet: the same team");
        // Under a heading of its own, with the title it gives; the old part stays.
        let old = format!("## FILMS-01: the first\n{}", DONE_TABLE.replace("# Films\n\n", ""));
        let (id, title, c) = goes_on(&old, &format!("{old}\n## FILMS-02 — The sea\n\n| Task | Who | State |\n|---|---|---|\n| Review | Claude | done |\n| Waves | Gemini | doing |\n")).unwrap();
        assert_eq!((id.as_deref(), title.as_str(), bar(&c)), (Some("FILMS-02"), "The sea", (1, 2, 50)));
        assert_eq!(names(&c), ["Claude", "Gemini"], "the team that is written wins");
        // The heading got the new identifier: what was finished under it stays out.
        let (_, _, c) = goes_on(&old, &(old.replace("FILMS-01: the first", "FILMS-02: the sea") + "| Waves | Codex | to do |\n")).unwrap();
        assert_eq!(bar(&c), (0, 1, 0));
        // Finished or cancelled already, or of before: not the next one.
        for status in ["completed", "cancelled"] {
            assert!(goes_on(&was, &(was.clone() + &line("FILMS-02", status))).is_none(), "{status}");
        }
        let two = line("FILMS-00", "in_progress") + "- [ ] Never done\n" + &was;
        assert!(goes_on(&two, &two).is_none());
        // Other letters, on a line of its own.
        assert_eq!(goes_on(&was, &(was.clone() + &line("SEA-1", "ready") + "- [ ] Waves\n")).unwrap().0.as_deref(), Some("SEA-1"));
    }

    #[test]
    fn the_next_one_written_before_the_owner_answered_is_found_too() {
        let team = crew();
        let t = docs(&[("suivi.md", "## FILMS-01\n- [x] Script\n\n## FILMS-02\n- [ ] Waves\n\n## FILMS-03\n- [x] Stars\n")]);
        let was = before(&t, &first(&team), &[]);
        assert_eq!(was.ids, ["FILMS-03"]);
        assert_eq!(next_in(&t, &first(&team), &was, &[]).unwrap().0.as_deref(), Some("FILMS-02"));
        assert_eq!(before(&t, &first(&team), &["films-02".into()]).ids, ["FILMS-02", "FILMS-03"], "it has a card of its own");
    }

    #[test]
    fn a_mission_that_is_over_keeps_its_own_tasks() {
        let team = crew();
        let was = before(&docs(&[("suivi.md", DONE_TABLE)]), &first(&team), &[]);
        let over = Over { tasks: was.old, done: 2, total: 2 };
        let o = Own { over: Some(&over), ..first(&team) };
        let of = |t: &str| parse(&docs(&[("suivi.md", t)]), &o, "Aurore", &Privacy::default(), NOW);
        let c = of(&format!("{DONE_TABLE}| Cut | Claude | blocked |\n| Review | Codex | doing |\n\n## FILMS-02\nStatus: blocked\n"));
        assert_eq!((c.state, bar(&c), c.lots.len(), c.to_close), ("closed", (2, 2, 100), 2, false));
        assert_eq!(next::end_of(&c, true), next::End::Finished);
        let c = of("# FILMS-02\n- [ ] Waves\n");
        assert_eq!((c.state, bar(&c), c.lots.len()), ("closed", (2, 2, 100), 0), "the old list was taken away");
    }

    #[test]
    fn the_agents_of_the_new_documents_win() {
        let (_, _, c) = goes_on(DONE_TABLE, &format!("{DONE_TABLE}| Cut | Claude (painter) | doing |\n| Waves | Claude (writer) | doing |\n")).unwrap();
        assert_eq!(c.members[0].agents.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["painter", "writer"]);
        let (_, _, c) = goes_on(DONE_TABLE, &format!("{DONE_TABLE}| Cut | Claude (dev) | doing |\n| Waves | Claude (writer) | doing |\n")).unwrap();
        assert_eq!(c.members[0].agents.iter().map(|a| (a.name.as_str(), a.about.as_str())).collect::<Vec<_>>(), [("dev", "writes it"), ("writer", "")]);
    }
}
