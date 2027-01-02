//! One coordination folder: the documents of a mission shared by several AIs, whoever makes them. Pure text in, plain facts out:
//! what is not written, or not understood, stays unknown and is never guessed. The disk is read by `src-tauri/src/coord_folders.rs`.
use super::agents;
use super::docs::parse_instant;
use super::folder_words as w;
use super::locks::{self, Entry};
use super::made::{Helper, Made, Mate, MAX_AGENTS};
use super::privacy::Privacy;
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

const MAX_LOTS: usize = 200;
const MAX_MEMBERS: usize = 30;
const MAX_MISSIONS: usize = 20;
const FUTURE_SLACK_MS: i64 = 10 * 60_000;
const MAX_LINE: usize = 20_000;

/// Documents opened to be understood. The others are only listed.
pub const READ: [&str; 4] = ["MISSION.md", "REGLES.md", "TASKS.md", "LOCKS.json"];
const FIXED: [&str; 11] =
    ["MISSION.md", "REGLES.md", "TASKS.md", "LOCKS.json", "BILAN.md", "ARCHITECTURE.md", "DECISIONS.md", "RISQUES.md", "INTEGRATION.md", "TESTS.md", "REPRISE.md"];

/// `MISSION-CODEX.md` as `("MISSION", "CODEX")`: the document of one AI.
pub fn of_one(name: &str) -> Option<(&'static str, &str)> {
    let stem = name.strip_suffix(".md")?;
    ["MISSION", "RETOUR", "REPRISE"].iter().find_map(|k| {
        let who = stem.strip_prefix(k)?.strip_prefix('-')?;
        // A second takeover by the same AI carries its date: it is still about that AI. A date alone is about no one.
        let who = match super::papers::stamp(stem).filter(|_| *k == "REPRISE") {
            Some(s) => who.strip_suffix(s)?.strip_suffix('-')?,
            None => who,
        };
        let ok = (1..=40).contains(&who.len()) && who.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-') && !who.starts_with('-') && !who.ends_with('-');
        ok.then_some((*k, who))
    })
}
/// A name this module knows. Nothing else in the folder is listed or opened.
pub fn is_expected(name: &str) -> bool {
    FIXED.contains(&name) || of_one(name).is_some() || name.strip_suffix(".md").is_some_and(|s| super::papers::stamp(s).is_some_and(|d| s.len() == "REPRISE-".len() + d.len() && s.starts_with("REPRISE-")))
}
pub fn is_read(name: &str) -> bool {
    READ.contains(&name) || of_one(name).is_some_and(|(k, _)| k != "MISSION")
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lot {
    pub id: String,
    pub owners: Vec<String>,
    /// The agents that do it, when the document names them: each is one of an AI of `owners`.
    pub agents: Vec<By>,
    pub result: String,
    pub files: String,
    pub depends: String,
    pub check: String,
    pub phase: String,
    pub state: &'static str,
    /// As written, only when it was not understood.
    pub raw: Option<String>,
    /// The state comes from a report newer than the table.
    pub reported: bool,
    /// The files as written, to compare them: `files` is only what is shown.
    #[serde(skip)]
    pub paths: Vec<String>,
    /// It puts the work of the others together, or it runs a build.
    #[serde(skip)]
    pub joins: bool,
    #[serde(skip)]
    pub builds: bool,
    #[serde(skip)]
    pub(super) weight: Option<u32>,
    /// Finished for good though its state does not say "validated": in the files of the user, "done" is the last word.
    #[serde(skip)]
    pub(super) finished: bool,
    /// How much of it is done, out of 100, when it is written.
    #[serde(skip)]
    pub(super) part: u32,
}
impl Lot {
    pub(super) fn is_done(&self) -> bool {
        self.finished || DONE.contains(&self.state)
    }
}

/// An agent, and the AI that has it (its `key`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct By {
    pub ai: String,
    pub name: String,
    #[serde(skip)]
    pub(super) key: String,
}
/// An agent of an AI: one the form listed, or one the documents name since. It is never counted as one more AI.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hand {
    #[serde(skip)]
    pub(super) key: String,
    pub name: String,
    pub about: String,
    /// "none" while no task names it.
    pub state: &'static str,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub percent: u32,
    /// The percentage counts the weights given by the lead, not the number of lots.
    pub weighted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// The name in file names: `CLAUDE-2`.
    pub key: String,
    pub name: String,
    pub role: Option<String>,
    pub lead: bool,
    pub reviewer: bool,
    pub state: &'static str,
    /// Where the state comes from: report | lots | mission | none.
    pub from: &'static str,
    pub done: usize,
    pub total: usize,
    pub mission: Option<String>,
    pub report: Option<String>,
    pub resume: Option<String>,
    /// For a takeover: the AI replaced, when its document names it.
    pub replaces: Option<String>,
    pub report_state: Option<&'static str>,
    pub report_ms: Option<i64>,
    pub rev: Option<String>,
    /// What blocks or has to be decided, as its report says.
    pub note: Option<String>,
    pub agents: Vec<Hand>,
}

/// Files reserved in the `LOCKS.json` of the mission itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Held {
    pub owner: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coordination {
    pub id: String,
    pub title: Option<String>,
    pub project_name: Option<String>,
    pub level: Option<&'static str>,
    pub state: &'static str,
    pub updated_ms: Option<i64>,
    pub members: Vec<Member>,
    pub lots: Vec<Lot>,
    pub progress: Option<Progress>,
    /// Every lot counted is finished, but the mission is still open.
    pub to_close: bool,
    /// A report was handed in and the lead has not said anything of it yet, as far as the documents tell.
    pub to_check: usize,
    /// Reports whose line names another mission or another AI than their file: nothing is taken from them.
    #[serde(skip)]
    pub odd: Vec<String>,
    /// The lines of its own `LOCKS.json`, as read.
    #[serde(skip)]
    pub locks: Vec<Entry>,
    /// The same, for the page. `held_sure`: false when that document could not be read, or not entirely understood.
    pub held: Vec<Held>,
    pub held_sure: bool,
}

/// The displayed state for a status code and its step.
pub fn state_of(status: &str, step: &str) -> &'static str {
    match (status, step) {
        ("ready", _) => "assigned",
        ("planned", _) => "waiting",
        ("in_progress", "accepted") => "accepted",
        ("in_progress", "changes") => "changes",
        ("in_progress", "validated") => "validated",
        ("in_progress", _) => "doing",
        ("waiting_review", "delivered") => "delivered",
        ("waiting_review", _) => "review",
        ("waiting_approval", _) => "decision",
        ("blocked", _) => "blocked",
        ("completed", _) => "closed",
        ("cancelled", _) => "cancelled",
        _ => "unknown",
    }
}
pub(super) const DONE: [&str; 2] = ["validated", "closed"];
/// For someone with several lots, the state that matters most.
const FIRST: [&str; 13] = ["decision", "blocked", "changes", "doing", "accepted", "review", "delivered", "assigned", "waiting", "unknown", "validated", "closed", "cancelled"];

/// `Claude 2` as `CLAUDE-2`, the form used in file names.
pub fn key_of(name: &str) -> String {
    let mut out = String::new();
    for c in w::fold(name).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}
/// Two names that may be the same session: `CLAUDE` and `CLAUDE-2` cannot be told apart, `CLAUDE-1` and `CLAUDE-2` can.
pub fn may_be_same(a: &str, b: &str) -> bool {
    let bare = |long: &str, short: &str| long.strip_prefix(short).and_then(|r| r.strip_prefix('-')).is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()));
    a == b || bare(a, b) || bare(b, a)
}
fn name_of(key: &str) -> String {
    key.split('-').map(|p| p.chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() }).collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[derive(Clone)]
pub(super) struct Mark {
    pub(super) attrs: Vec<(String, String)>,
}
impl Mark {
    pub(super) fn get(&self, k: &str) -> &str {
        self.attrs.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v.trim())
    }
    pub(super) fn at(&self, now: i64) -> Option<i64> {
        parse_instant(self.get("updated")).map(|(ms, _)| ms).filter(|ms| *ms <= now + FUTURE_SLACK_MS)
    }
}
/// `<!-- mission … -->` or `<!-- report … -->`.
pub(super) fn mark(line: &str, kind: &str) -> Option<Mark> {
    static R: OnceLock<Regex> = OnceLock::new();
    let inner = line.trim().strip_prefix("<!--")?.trim_start().strip_prefix(kind)?;
    if !inner.starts_with(char::is_whitespace) {
        return None;
    }
    let re = R.get_or_init(|| Regex::new(r#"([A-Za-z_]+)="([^"]*)""#).unwrap());
    Some(Mark { attrs: re.captures_iter(inner.split("-->").next().unwrap_or("")).map(|c| (c[1].to_lowercase(), c[2].to_string())).collect() })
}
pub(super) fn good_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_'))
}

/// The lines of a document, without the examples between fences.
pub(super) fn lines(text: &str) -> impl Iterator<Item = &str> {
    let mut fence: Option<&str> = None;
    text.lines().filter(move |l| {
        let t = l.trim_start();
        let f = ["```", "~~~"].into_iter().find(|f| t.starts_with(f));
        match (fence, f) {
            (None, Some(f)) => fence = Some(f),
            (Some(open), Some(f)) if open == f => fence = None,
            (None, None) => return l.len() <= MAX_LINE,
            _ => {}
        }
        false
    })
}

/// The cells of a table row; `\|` is a character of the text.
pub(super) fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let (mut out, mut cur, mut esc) = (Vec::new(), String::new(), false);
    for c in t.chars() {
        match c {
            '|' if esc => { cur.pop(); cur.push('|'); }
            '|' => out.push(std::mem::take(&mut cur).trim().to_string()),
            c => cur.push(c),
        }
        esc = c == '\\';
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}
pub(super) fn is_rule(row: &[String]) -> bool {
    !row.is_empty() && row.iter().all(|c| c.contains('-') && c.chars().all(|x| matches!(x, '-' | ':' | ' ')))
}

/// Every table as (columns, rows).
fn tables(text: &str) -> Vec<(Vec<Option<&'static str>>, Vec<Vec<String>>)> {
    let mut out: Vec<(Vec<Option<&'static str>>, Vec<Vec<String>>)> = Vec::new();
    let mut head: Option<Vec<String>> = None;
    let mut inside = false;
    for l in lines(text) {
        if !l.trim_start().starts_with('|') {
            (head, inside) = (None, false);
            continue;
        }
        let row = cells(l);
        if inside {
            out.last_mut().unwrap().1.push(row);
        } else if is_rule(&row) && head.is_some() {
            out.push((head.take().unwrap().iter().map(|h| w::loose_column(h)).collect(), Vec::new()));
            inside = true;
        } else {
            head = Some(row);
        }
    }
    out
}

/// What the tables of lots of a document say of who does each.
fn owner_cells(text: &str) -> Vec<String> {
    let found = tables(text);
    let of_lots = has_lots(&found);
    let mut out = Vec::new();
    for (cols, rows) in found {
        let cols = as_lots(cols, of_lots);
        let at = |k: &str| cols.iter().position(|c| *c == Some(k));
        if let (Some(_), Some(_), Some(i)) = (at("lot"), at("state"), at("owner")) {
            out.extend(rows.into_iter().take(MAX_LOTS).filter_map(|mut r| (i < r.len()).then(|| r.swap_remove(i))));
        }
    }
    out
}
fn has_lots(found: &[(Vec<Option<&'static str>>, Vec<Vec<String>>)]) -> bool {
    found.iter().any(|(c, _)| c.contains(&Some("lot")) && c.contains(&Some("state")))
}

/// The columns of a table of tasks written with other words. "Task | Who | State" is one when it says who does what, and when no table
/// of the document has lots: a second table never counts the same work twice.
fn as_lots(mut cols: Vec<Option<&'static str>>, lots_elsewhere: bool) -> Vec<Option<&'static str>> {
    let has = |cols: &[Option<&'static str>], k: &str| cols.contains(&Some(k));
    let rename = |cols: &mut Vec<Option<&'static str>>, from: &str, to: &'static str| {
        if let Some(c) = (!has(cols, to)).then(|| cols.iter_mut().find(|c| **c == Some(from))).flatten() {
            *c = Some(to);
        }
    };
    if !lots_elsewhere && has(&cols, "task") && has(&cols, "state") && (has(&cols, "owner") || has(&cols, "who")) {
        rename(&mut cols, "task", "lot");
    }
    if has(&cols, "lot") {
        rename(&mut cols, "who", "owner");
        rename(&mut cols, "task", "result");
    }
    cols
}

/// The agents that only the documents name. When the form gives none, an AI written with at least two different names between
/// parentheses, "Claude (Engine)" and "Claude (Pages)", has these agents: it is one AI, and several are at work. A single one,
/// "Codex (review)", stays what it does. `said`: the cells that say who does what. Empty when they name none.
pub(super) fn named_crew(known: &[Mate], lead: &str, said: &[String]) -> Vec<Mate> {
    if known.iter().any(|m| !m.agents.is_empty()) {
        return Vec::new();
    }
    let mut crew = known.to_vec();
    let lead = key_of(&w::name_role(lead).0);
    for (ai, name) in said.iter().flat_map(|c| w::split_flat(c)).map(|n| w::name_role(&n)).filter_map(|(n, more)| Some((n, more?))) {
        let (k, a) = (key_of(&ai), agents::key(&name));
        let listed = crew.iter().position(|m| key_of(&m.name) == k);
        // A state, a list of jobs, a number or a date say something else, and "dev (Claude)" is written the other way round.
        let odd = a.is_empty() || name.chars().count() > 40 || name.split_whitespace().count() > 3 || !name.starts_with(char::is_alphabetic) || name.contains([',', ';', ':', '/', '+', '&'])
            || w::lot_state(&name) != "unknown" || w::is_nobody(&name) || agents::ai_of(&name).is_some();
        if odd || (listed.is_none() && agents::ai_of(&ai).is_none()) {
            continue;
        }
        let i = listed.unwrap_or_else(|| {
            crew.push(Mate { lead: k == lead, name: ai, ..Mate::default() });
            crew.len() - 1
        });
        if crew[i].agents.len() < MAX_AGENTS && !crew[i].agents.iter().any(|h| agents::key(&h.name) == a) {
            crew[i].agents.push(Helper { name, about: String::new() });
        }
    }
    crew.iter_mut().filter(|m| m.agents.len() < 2).for_each(|m| m.agents.clear());
    if crew.iter().any(|m| !m.agents.is_empty()) { crew } else { Vec::new() }
}

/// The same for a mission that follows another one: the agents its documents name win, and those of before stay for the AIs they say
/// nothing of.
pub(super) fn crew_after(before: &[Mate], lead: &str, said: &[String]) -> Vec<Mate> {
    let bare: Vec<Mate> = before.iter().map(|m| Mate { agents: Vec::new(), ..m.clone() }).collect();
    let mut crew = named_crew(&bare, lead, said);
    for m in &mut crew {
        let Some(old) = before.iter().find(|o| key_of(&o.name) == key_of(&m.name)) else { continue };
        if m.agents.is_empty() {
            m.agents = old.agents.clone();
        }
        for a in &mut m.agents {
            a.about = old.agents.iter().find(|o| agents::key(&o.name) == agents::key(&a.name)).map(|o| o.about.clone()).unwrap_or_default();
        }
    }
    crew
}

/// The documents say who takes part: several AIs, or somebody for each task. One AI on the line of the mission only leads it.
pub(super) fn is_written(named: usize, lots: &[Lot]) -> bool {
    named > 1 || (!lots.is_empty() && lots.iter().all(|l| !l.owners.is_empty()))
}

/// What the documents of a mission do not say, from the one whose place it took: the roles, the agents, the level, and the AIs as long
/// as no team is written.
pub fn fill(c: &mut Coordination, before: &[Mate], level: &str, owner_name: &str, pr: &Privacy) {
    c.level = c.level.or_else(|| ["simple", "standard", "advanced"].into_iter().find(|l| *l == level));
    let written = is_written(c.members.len(), &c.lots);
    let mut team = Team { list: std::mem::take(&mut c.members), owner_name, pr, crew: before };
    for m in before {
        let key = key_of(&m.name);
        let near: Vec<usize> = team.list.iter().enumerate().filter(|(_, x)| may_be_same(&x.key, &key)).map(|(i, _)| i).collect();
        let at = near.iter().copied().find(|i| team.list[*i].key == key).or(near.first().copied().filter(|_| near.len() == 1));
        let Some(i) = at.or_else(|| if written { None } else { team.place(&m.name) }) else { continue };
        if team.list[i].role.is_none() && !m.role.is_empty() {
            team.list[i].role = Some(pr.clean(&m.role));
        }
        if team.list[i].agents.is_empty() {
            team.list[i].agents = hands_of(m, pr);
        }
        if m.lead && !team.list.iter().any(|x| x.lead) {
            team.list[i].lead = true;
        }
    }
    team.list.sort_by_key(|m| !m.lead);
    c.members = team.list;
}

/// The agents an AI has, before its documents say what each does.
fn hands_of(m: &Mate, pr: &Privacy) -> Vec<Hand> {
    let named = m.agents.iter().take(MAX_AGENTS).filter(|h| !agents::key(&h.name).is_empty());
    named.map(|h| Hand { key: agents::key(&h.name), name: pr.clean(&h.name), about: pr.clean(&h.about), state: "none", done: 0, total: 0 }).collect()
}

/// The place of an AI in the list, and the one of its agent when it is named.
pub(super) type Who = (usize, Option<usize>);

pub(super) struct Team<'a> {
    pub(super) list: Vec<Member>,
    pub(super) owner_name: &'a str,
    pub(super) pr: &'a Privacy,
    /// The AIs of the form with the agents they have. Empty when the coordination was not made here.
    pub(super) crew: &'a [Mate],
}
impl Team<'_> {
    fn leads(&self, key: &str) -> bool {
        self.list.iter().any(|m| m.lead && m.key == key) || self.crew.iter().any(|m| m.lead && key_of(&m.name) == key)
    }
    fn is_agent(&self, k: &str) -> bool {
        self.list.iter().any(|m| m.agents.iter().any(|h| h.key == k)) || self.crew.iter().any(|m| m.agents.iter().any(|h| agents::key(&h.name) == k))
    }
    /// The agent with this name: of this AI, or of any of them, the one that leads first. An AI wins over an agent with its name.
    pub(super) fn hand(&mut self, raw: &str, of: Option<usize>) -> Option<Who> {
        let mut k = agents::key(raw);
        if k.is_empty() || self.crew.iter().all(|m| m.agents.is_empty()) {
            return None;
        }
        // "l'orchestrateur", "the dev": the article is not in the name, unless an agent is called so.
        if let Some(bare) = ["l-", "le-", "la-", "the-"].iter().find_map(|a| k.strip_prefix(a)).filter(|_| !self.is_agent(&k)) {
            k = bare.to_string();
        }
        let at = |m: &Member| m.agents.iter().position(|h| h.key == k);
        if let Some(i) = of {
            return at(&self.list[i]).map(|a| (i, Some(a)));
        }
        if self.list.iter().map(|m| &m.name).chain(self.crew.iter().map(|m| &m.name)).any(|n| agents::key(n) == k) {
            return None;
        }
        if let Some((i, a)) = self.list.iter().enumerate().filter_map(|(i, m)| Some((i, at(m)?))).min_by_key(|(i, _)| !self.leads(&self.list[*i].key)) {
            return Some((i, Some(a)));
        }
        let crew = self.crew;
        let of = crew.iter().filter(|m| m.agents.iter().any(|h| agents::key(&h.name) == k)).min_by_key(|m| !m.lead)?;
        let i = self.place(&of.name)?;
        at(&self.list[i]).map(|a| (i, Some(a)))
    }
    /// What is added to the name of an AI, when it is one of its agents. A new one is taken only for an AI that has some.
    fn hand_of(&mut self, i: usize, said: &str) -> Option<usize> {
        if let Some((_, a)) = self.hand(said, Some(i)) {
            return a;
        }
        let m = &mut self.list[i];
        if m.agents.is_empty() || m.agents.len() >= MAX_AGENTS || !agents::is_role(said) || agents::leads(said) || said.chars().count() > 40 || said.split_whitespace().count() > 3 {
            return None;
        }
        m.agents.push(Hand { key: agents::key(said), name: self.pr.clean(said.trim()), about: String::new(), state: "none", done: 0, total: 0 });
        Some(m.agents.len() - 1)
    }
    /// An AI and its agent written as one name: "Claude dev".
    pub(super) fn both(&mut self, name: &str) -> Option<Who> {
        let said = agents::words(name);
        let crew = self.crew;
        let (ai, rest) = crew.iter().filter(|m| !m.agents.is_empty()).find_map(|m| {
            let n = agents::words(&m.name);
            (!n.is_empty() && said.len() > n.len() && said.starts_with(&n)).then(|| (m, said[n.len()..].join("-")))
        })?;
        if !ai.agents.iter().any(|h| agents::key(&h.name) == agents::key(&rest)) {
            return None;
        }
        let i = self.place(&ai.name)?;
        self.hand(&rest, Some(i))
    }
    /// Who a cell names: an AI, or one of its agents ("dev", "Claude (dev)", "Claude dev", "dev (Claude)"). `near`: the AI of the
    /// list a text names. Somebody new is added, but never an agent as one more AI.
    pub(super) fn doer(&mut self, raw: &str, near: fn(&Self, &str) -> Option<usize>) -> Option<Who> {
        let (name, more) = w::name_role(raw);
        if let Some(x) = self.hand(&name, None) {
            let of = more.as_deref().and_then(|m| near(self, m));
            return of.and_then(|i| self.hand(&name, Some(i))).or(Some(x));
        }
        if let Some(x) = self.both(&name) {
            return Some(x);
        }
        if let Some(i) = near(self, &name) {
            return Some((i, more.and_then(|m| self.hand_of(i, &m))));
        }
        let crew = self.crew;
        if crew.iter().any(|m| !m.agents.is_empty()) && agents::ai_of(&name).is_none() {
            // "orchestrator", or an agent that was added since.
            let lead = crew.iter().find(|m| m.lead).map(|m| &m.name);
            if agents::leads(&name) {
                return lead.and_then(|n| self.place(n)).map(|i| (i, None));
            }
            let of = crew.iter().filter(|m| !m.agents.is_empty()).min_by_key(|m| !m.lead).map(|m| &m.name);
            if let Some(x) = of.filter(|_| agents::is_role(&name)).and_then(|n| self.place(n)).and_then(|i| self.hand_of(i, &name).map(|a| (i, Some(a)))) {
                return Some(x);
            }
        }
        self.place(name.trim_start_matches(|c: char| !c.is_alphanumeric())).map(|i| (i, more.and_then(|m| self.hand_of(i, &m))))
    }
    /// What a task keeps of them: each AI once, and the agents named.
    pub(super) fn owners(&self, who: &[Who]) -> (Vec<String>, Vec<By>) {
        let (mut ais, mut by) = (Vec::new(), Vec::<By>::new());
        for (i, a) in who {
            let m = &self.list[*i];
            if !ais.contains(&m.key) {
                ais.push(m.key.clone());
            }
            if let Some(h) = a.map(|a| &m.agents[a]).filter(|h| !by.iter().any(|b| b.ai == m.key && b.key == h.key)) {
                by.push(By { ai: m.key.clone(), name: h.name.clone(), key: h.key.clone() });
            }
        }
        (ais, by)
    }
    /// The place of an AI in the list, added when it is new: an agent is there as the AI that has it.
    pub(super) fn at(&mut self, raw: &str) -> Option<usize> {
        self.hand(raw, None).map(|x| x.0).or_else(|| self.place(raw))
    }
    /// The owner is a person, not one of the AIs.
    fn place(&mut self, raw: &str) -> Option<usize> {
        let name = self.pr.clean(raw.trim().trim_matches(['*', '`', '_', '"', '«', '»', ' ']));
        let key = key_of(&name);
        let who = w::fold(&name);
        if key.is_empty() || w::is_nobody(&name) || who == "owner" || (!self.owner_name.trim().is_empty() && who == w::fold(self.owner_name)) {
            return None;
        }
        if name.chars().count() > 40 || name.split_whitespace().count() > 4 {
            return None; // a sentence, not a name
        }
        if let Some(i) = self.list.iter().position(|m| m.key == key) {
            return Some(i);
        }
        if self.list.len() >= MAX_MEMBERS {
            return None;
        }
        let name = if name == key || name.chars().all(|c| !c.is_uppercase()) { name_of(&key) } else { name };
        let near: Vec<&Mate> = self.crew.iter().filter(|m| may_be_same(&key_of(&m.name), &key)).collect();
        let mate = near.iter().find(|m| key_of(&m.name) == key).or(near.first().filter(|_| near.len() == 1));
        let agents = mate.map_or(Vec::new(), |m| hands_of(m, self.pr));
        self.list.push(Member {
            agents, key, name, role: None, lead: false, reviewer: false, state: "unknown", from: "none", done: 0, total: 0, mission: None, report: None, resume: None,
            replaces: None, report_state: None, report_ms: None, rev: None, note: None,
        });
        Some(self.list.len() - 1)
    }
    pub(super) fn role(&mut self, raw: &str, role: Option<String>) {
        // What an agent does is not the role of its AI.
        if let Some((i, Some(a))) = self.hand(raw, None) {
            let (pr, h) = (self.pr, &mut self.list[i].agents[a]);
            if let Some(r) = role.filter(|_| h.about.is_empty()) {
                h.about = pr.clean(r.trim_matches(['*', ' ']));
            }
            return;
        }
        if let (Some(i), Some(r)) = (self.at(raw), role) {
            // "Claude (Engine)" in a list of the team names its agent.
            if self.hand(&r, Some(i)).is_some() {
                return;
            }
            let r = self.pr.clean(r.trim_matches(['*', ' ']));
            if self.list[i].role.is_none() && !r.is_empty() {
                self.list[i].role = Some(r);
            }
        }
    }
}

/// `docs`: the documents read (name, text). `names`: every expected document of the folder. Empty when nothing there is a mission.
pub fn parse(docs: &[(String, String)], names: &[String], owner_name: &str, pr: &Privacy, now: i64) -> Vec<Coordination> {
    parse_with(docs, names, &[], owner_name, pr, now)
}
/// `made`: the coordinations made here, whose form says which agents each AI has.
pub fn parse_with(docs: &[(String, String)], names: &[String], made: &[Made], owner_name: &str, pr: &Privacy, now: i64) -> Vec<Coordination> {
    let text = |n: &str| docs.iter().find(|(d, _)| d == n).map(|(_, t)| t.as_str());
    let main: Vec<&str> = ["TASKS.md", "MISSION.md", "REGLES.md"].iter().filter_map(|n| text(n)).collect();
    // The last dated line of each mission; without a date, the last one written.
    let mut marks: Vec<(String, Mark)> = Vec::new();
    for m in main.iter().flat_map(|t| lines(t)).filter_map(|l| mark(l, "mission")) {
        let id = m.get("id").to_string();
        if !good_id(&id) {
            continue;
        }
        match marks.iter().position(|(i, _)| *i == id) {
            Some(i) => {
                if m.at(now) >= marks[i].1.at(now) {
                    marks[i].1 = m;
                }
            }
            None if marks.len() < MAX_MISSIONS => marks.push((id, m)),
            None => {}
        }
    }
    let alone = marks.len() < 2;
    if marks.is_empty() {
        // Rules or a mission without its line: shown, with nothing said of its state.
        if !names.iter().any(|n| n == "MISSION.md" || n == "REGLES.md") {
            return Vec::new();
        }
        marks.push((String::new(), Mark { attrs: Vec::new() }));
    }
    let crew = |id: &str| made.iter().find(|m| !id.is_empty() && m.id.eq_ignore_ascii_case(id)).map_or((&[][..], false), |m| (&m.members[..], m.inherited));
    marks.into_iter().map(|(id, m)| { let crew = crew(&id); one(id, &m, alone, docs, &main, names, crew, owner_name, pr, now) }).collect()
}

#[allow(clippy::too_many_arguments)]
fn one(id: String, m: &Mark, alone: bool, docs: &[(String, String)], main: &[&str], names: &[String], (crew, before): (&[Mate], bool), owner_name: &str, pr: &Privacy, now: i64) -> Coordination {
    let at = m.at(now);
    let who = main.iter().filter(|_| alone).map(|t| owner_cells(t)).find(|c| !c.is_empty()).unwrap_or_default();
    let named = if before { crew_after(crew, m.get("owner"), &who) } else { named_crew(crew, m.get("owner"), &who) };
    let mut team = Team { list: Vec::new(), owner_name, pr, crew: if named.is_empty() { crew } else { &named } };
    let mut lead = Some(m.get("owner").to_string()).filter(|s| !s.is_empty());
    let (mut level, mut heading) = (None, None);
    let mut project_name = Some(m.get("project").to_string()).filter(|p| !p.is_empty());
    let mut lots: Vec<Lot> = Vec::new();
    let mut cut = false;
    // Several missions in the same documents: nobody can tell whose lots or team these are.
    for t in main.iter().filter(|_| alone) {
        let mut in_team = false;
        for l in lines(t).filter(|l| !l.trim_start().starts_with('|')) {
            if let Some(h) = l.trim_start().strip_prefix('#') {
                let h = h.trim_start_matches('#').trim();
                in_team = w::is_team_heading(h);
                heading = heading.or_else(|| Some(h.split_once('|').map_or(h, |(_, x)| x.trim()).to_string()));
                continue;
            }
            level = level.or_else(|| w::level(l));
            project_name = project_name.or_else(|| w::project(l));
            if let Some(x) = w::lead(l) {
                let (n, role) = w::name_role(&x);
                lead = lead.or_else(|| Some(n.clone()));
                team.role(&n, role);
                team.at(&n);
            }
            for (n, role) in w::team(l) {
                team.at(&n);
                team.role(&n, role);
            }
            if in_team {
                if let Some((n, r)) = l.trim_start().strip_prefix(['-', '*']).and_then(|x| x.split_once(':')) {
                    let (n, own) = w::name_role(n);
                    if team.at(&n).is_some() {
                        team.role(&n, own.or_else(|| Some(r.trim().trim_end_matches('.').to_string())));
                    }
                }
            }
        }
        let had = !lots.is_empty();
        let found = tables(t);
        let of_lots = has_lots(&found);
        for (cols, rows) in found {
            let cols = as_lots(cols, of_lots);
            let col = |row: &[String], k: &str| cols.iter().position(|c| *c == Some(k)).and_then(|i| row.get(i)).cloned().unwrap_or_default();
            let has = |k: &str| cols.contains(&Some(k));
            if has("ai") && has("role") {
                for r in &rows {
                    let n = w::name_role(&col(r, "ai")).0;
                    team.role(&n, Some(col(r, "role")));
                }
            } else if has("lot") && has("state") && !had {
                let room = MAX_LOTS.saturating_sub(lots.len());
                cut |= rows.len() > room;
                for r in rows.iter().take(room) {
                    let who: Vec<Who> = w::split_flat(&col(r, "owner")).iter().filter_map(|n| team.doer(n, |t, n| { let k = key_of(n); t.list.iter().position(|m| m.key == k) })).collect();
                    let (owners, agents) = team.owners(&who);
                    let raw = col(r, "state");
                    let state = w::row_state(&raw);
                    let c = |k: &str| pr.clean_path(&col(r, k).replace('`', ""));
                    let weight = col(r, "weight").replace(',', ".").trim().parse::<f64>().ok().filter(|x| *x > 0.0 && *x <= 1000.0).map(|x| (x * 100.0).round() as u32).filter(|x| *x > 0);
                    lots.push(Lot { id: c("lot"), owners, agents, result: c("result"), files: c("files"), depends: c("depends"), check: c("check"), phase: c("phase"), state,
                        raw: (state == "unknown").then(|| pr.clean(&raw)), reported: false, weight, finished: false, part: 0,
                        paths: w::paths(&col(r, "files")), joins: w::is_join(&col(r, "result")), builds: w::is_build(&col(r, "result")) || w::is_build(&col(r, "check")) });
                }
            }
        }
    }
    // The documents of each AI say who takes part, even when no list does.
    for n in names.iter().filter(|_| alone) {
        if let Some((kind, who)) = of_one(n) {
            // `RETOUR-DEV.md`, of an agent: not the report of its AI.
            if let Some(i) = Some(who).filter(|w| team.hand(w, None).is_none()).and_then(|w| team.at(w)) {
                let slot = match kind { "MISSION" => &mut team.list[i].mission, "RETOUR" => &mut team.list[i].report, _ => &mut team.list[i].resume };
                // Of several takeovers, the newest: the one with the latest date in its name.
                let dated = |x: &str| x.strip_suffix(".md").and_then(super::papers::stamp).map(String::from);
                if slot.as_deref().is_none_or(|old| dated(n) >= dated(old)) {
                    *slot = Some(n.clone());
                }
            }
        }
    }
    if let Some(l) = lead.as_deref().map(|l| w::name_role(l).0) {
        // "claude" leads, and the only Claude of the team is written "Claude 1".
        let k = key_of(&l);
        let near: Vec<usize> = team.list.iter().enumerate().filter(|(_, m)| m.key.strip_prefix(&k).is_some_and(|r| r.strip_prefix('-').is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit())))).map(|(i, _)| i).collect();
        let i = if team.list.iter().any(|m| m.key == k) || near.len() != 1 { team.at(&l) } else { Some(near[0]) };
        if let Some(i) = i {
            team.list[i].lead = true;
            let x = team.list.remove(i);
            team.list.insert(0, x);
        }
    }
    let state = if id.is_empty() { "unknown" } else { state_of(m.get("status"), m.get("step")) };

    // Reports: what each AI says of its own work.
    let mut odd: Vec<String> = Vec::new();
    for (name, text) in docs {
        let Some((kind, who)) = of_one(name) else { continue };
        let Some(i) = team.list.iter().position(|x| x.key == who) else { continue };
        if kind == "REPRISE" {
            if team.list[i].resume.as_deref() != Some(name.as_str()) {
                continue;
            }
            team.list[i].replaces = lines(text).find_map(w::replaces).map(|x| pr.clean(&x));
            continue;
        }
        let said: Vec<Mark> = lines(text).filter_map(|l| mark(l, "report")).collect();
        let any = !said.is_empty();
        let ours = |r: &Mark| (id.is_empty() || r.get("mission").is_empty() || r.get("mission").eq_ignore_ascii_case(&id)) && (r.get("agent").is_empty() || may_be_same(&key_of(r.get("agent")), who));
        let Some(r) = said.into_iter().filter(ours).max_by_key(|r| r.at(now)) else {
            // It says it is about something else, or from someone else: never passed on as the report of this AI.
            if any && alone {
                team.list[i].report = None;
                odd.push(name.clone());
            }
            continue;
        };
        let mut s = state_of(r.get("status"), r.get("step"));
        // Nobody validates or closes their own work, except the lead.
        if DONE.contains(&s) && !team.list[i].lead {
            s = "delivered";
        }
        let x = &mut team.list[i];
        x.report_state = Some(s);
        x.report_ms = r.at(now);
        x.rev = Some(r.get("rev").to_string()).filter(|v| !v.is_empty() && v.len() <= 6);
        if matches!(s, "decision" | "blocked") {
            x.note = w::blocker(lines(text)).map(|n| pr.clean(&n));
        }
    }
    let read = docs.iter().find(|(n, _)| alone && n == "LOCKS.json").map(|(_, t)| t.as_str());
    let no_locks = !names.iter().any(|n| n == "LOCKS.json");
    let mut c = finish(Parts { id, at, state, team, lots, cut, locks: read, no_locks }, owner_name, pr);
    c.title = Some(m.get("title").to_string()).filter(|t| !t.is_empty()).or(heading).map(|t| pr.clean(&t)).filter(|t| !t.is_empty());
    c.project_name = project_name.map(|p| pr.clean(&p));
    c.level = level;
    c.odd = odd;
    c
}

/// What was read, before the states of the AIs and the progress are worked out of it.
pub(super) struct Parts<'a> {
    pub id: String,
    /// When the documents of the lead were last dated.
    pub at: Option<i64>,
    pub state: &'static str,
    /// With what each AI says of itself (`report_state`, `report_ms`).
    pub team: Team<'a>,
    pub lots: Vec<Lot>,
    pub cut: bool,
    /// Its own `LOCKS.json`, and whether there is none.
    pub locks: Option<&'a str>,
    pub no_locks: bool,
}

/// Where somebody stands in their tasks: what needs a look first. A task that is finished for good says nothing while another is left.
fn stage<'a>(lots: impl Iterator<Item = &'a Lot> + Clone) -> Option<&'static str> {
    let first = |l: &mut dyn Iterator<Item = &'a Lot>| l.map(|l| l.state).min_by_key(|s| FIRST.iter().position(|f| f == s));
    first(&mut lots.clone().filter(|l| !l.is_done() && l.state != "cancelled")).or_else(|| first(&mut lots.clone()))
}

pub(super) fn finish(p: Parts, owner_name: &str, pr: &Privacy) -> Coordination {
    let Parts { id, at, state, mut team, mut lots, cut, locks: read, no_locks } = p;
    let mut to_check = 0;
    for i in 0..team.list.len() {
        let key = team.list[i].key.clone();
        let mine: Vec<usize> = lots.iter().enumerate().filter(|(_, l)| l.owners.contains(&key)).map(|(n, _)| n).collect();
        // Something that stops an AI is shown even when its report has no readable date: better once too often than hidden.
        // The same minute proves no order: what the lead decided on this AI (corrections asked, validated) then holds.
        let decided = mine.iter().any(|n| lots[*n].state == "changes") || (!mine.is_empty() && mine.iter().all(|n| lots[*n].is_done()));
        let stops = matches!(team.list[i].report_state, Some("blocked" | "decision"));
        let newer = match team.list[i].report_ms {
            Some(r) => at.is_none_or(|t| r > t || (r == t && (stops || !decided))),
            None => stops,
        };
        let left: Vec<usize> = mine.iter().copied().filter(|n| !lots[*n].is_done() && lots[*n].state != "cancelled").collect();
        let said = team.list[i].report_state;
        if let (true, Some(s), [n]) = (newer && s_known(said), said, left.as_slice()) {
            // A report is about one AI, not one lot: it moves the lot only when there is no doubt which one.
            if lots[*n].state != s {
                lots[*n].reported = true;
                lots[*n].raw = None;
            }
            lots[*n].state = s;
        }
        let from_lots = stage(mine.iter().map(|n| &lots[*n]));
        let x = &mut team.list[i];
        (x.state, x.from) = match (said, from_lots) {
            (Some(s), _) if newer && s_known(said) => (s, "report"),
            (_, Some(s)) => (s, "lots"),
            (Some(s), None) => (s, "report"),
            (None, None) if x.lead => (state, "mission"),
            _ => ("unknown", "none"),
        };
        x.total = mine.iter().filter(|n| lots[**n].state != "cancelled").count();
        x.done = mine.iter().filter(|n| lots[**n].is_done()).count();
        for h in &mut x.agents {
            let its: Vec<&Lot> = lots.iter().filter(|l| l.agents.iter().any(|b| b.ai == key && b.key == h.key)).collect();
            h.state = stage(its.iter().copied()).unwrap_or("none");
            h.total = its.iter().filter(|l| l.state != "cancelled").count();
            h.done = its.iter().filter(|l| l.is_done()).count();
        }
        x.reviewer = !x.lead && (x.role.as_deref().is_some_and(w::is_review) || (!mine.is_empty() && mine.iter().all(|n| w::is_review(&lots[*n].result))));
        if !x.lead && matches!(said, Some("delivered" | "review")) && matches!(x.state, "delivered" | "review") && !matches!(state, "closed" | "cancelled" | "validated") {
            to_check += 1;
        }
    }
    // Lots were left out: any figure would be wrong.
    let progress = if cut { None } else { progress(&lots) };
    let read = read.map(|t| locks::parse_any(t, owner_name, pr));
    let held_sure = read.as_ref().map_or(no_locks, |r| r.skipped == 0);
    let locks = read.map_or_else(Vec::new, |r| r.entries);
    let paths = |l: &[String]| l.iter().map(|p| pr.clean_path(p)).collect();
    let held = locks.iter().filter(|e| e.bad.is_none()).map(|e| Held { owner: e.owner.clone(), include: paths(&e.include), exclude: paths(&e.exclude) }).collect();
    let open = !matches!(state, "closed" | "cancelled" | "decision" | "blocked");
    let updated_ms = team.list.iter().filter_map(|x| x.report_ms).chain(at).max();
    Coordination {
        to_close: open && (state == "validated" || progress.as_ref().is_some_and(|p| p.done == p.total)),
        id, title: None, project_name: None, level: None, state, updated_ms, members: team.list, lots, progress, to_check, odd: Vec::new(), locks, held, held_sure,
    }
}
fn s_known(s: Option<&'static str>) -> bool {
    s.is_some_and(|s| s != "unknown")
}

/// Lots finished out of those that count. Unknown as soon as one state is not understood: a figure would be invented.
pub(super) fn progress(lots: &[Lot]) -> Option<Progress> {
    let kept: Vec<&Lot> = lots.iter().filter(|l| l.state != "cancelled").collect();
    if kept.is_empty() || kept.iter().any(|l| l.state == "unknown") {
        return None;
    }
    let weighted = kept.iter().all(|l| l.weight.is_some());
    let of = |l: &Lot| if weighted { u64::from(l.weight.unwrap_or(0)) } else { 1 };
    let all: u64 = kept.iter().map(|l| of(l)).sum();
    let done: u64 = kept.iter().map(|l| of(l) * if l.is_done() { 100 } else { u64::from(l.part.min(99)) }).sum();
    Some(Progress { done: kept.iter().filter(|l| l.is_done()).count(), total: kept.len(), percent: (done / all) as u32, weighted })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_300_000_000; // 2026-12-26

    fn read(files: &[(&str, &str)]) -> Vec<Coordination> {
        let docs: Vec<(String, String)> = files.iter().filter(|(n, _)| is_read(n)).map(|(n, t)| (n.to_string(), t.to_string())).collect();
        let names: Vec<String> = files.iter().map(|(n, _)| n.to_string()).collect();
        parse(&docs, &names, "Aurore", &Privacy::default(), NOW)
    }
    fn member<'a>(c: &'a Coordination, key: &str) -> &'a Member {
        c.members.iter().find(|m| m.key == key).unwrap_or_else(|| panic!("no {key} in {:?}", c.members.iter().map(|m| &m.key).collect::<Vec<_>>()))
    }
    const RULES: &str = "# HUB-1 | Règles communes\n\n- Projet : Démo été, `D:\\Demo été`\n- Niveau : standard\n- Pilote : Claude. Participants : Claude (tests, intégration), Codex (conversion), Gemini (affichage)\n- Demande d’Aurore : rien.\n";
    const HEAD: &str = "| Lot | Responsable | Résultat attendu | Fichiers réservés | Dépend de | Vérification de fin | État |\n|---|---|---|---|---|---|---|\n";
    fn tasks(status: &str, at: &str, rows: &str) -> String {
        format!("# HUB-1 | Lots\n<!-- mission id=\"HUB-1\" {status} owner=\"claude\" title=\"Refonte\" updated=\"{at}\" -->\n\n{HEAD}{rows}\n")
    }
    fn report(who: &str, status: &str, at: &str, more: &str) -> String {
        format!("# HUB-1 | Retour\n<!-- report mission=\"HUB-1\" agent=\"{who}\" {status} rev=\"2\" updated=\"{at}\" -->\n{more}\n")
    }

    #[test]
    fn a_standard_mission_gives_team_lots_and_progress() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | Conversion | `src/a.py` | aucune | ok | Validée |\n| 2 | Gemini | Écran | `b\\|c.py` | 1 | ok | En cours |\n| 3 | Claude | Tests | x | 1, 2 | ok | En attente |\n| 4 | Codex | Vieux | x | - | ok | Annulée |\n");
        let c = &read(&[("REGLES.md", RULES), ("TASKS.md", &t), ("MISSION-CODEX.md", ""), ("MISSION-GEMINI.md", "")])[0];
        assert_eq!((c.id.as_str(), c.title.as_deref(), c.level, c.state), ("HUB-1", Some("Refonte"), Some("standard"), "doing"));
        assert_eq!(c.project_name.as_deref(), Some("Démo été"));
        assert_eq!(c.members.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Claude", "Codex", "Gemini"]);
        assert_eq!(member(c, "CODEX").role.as_deref(), Some("conversion"));
        assert!(member(c, "CLAUDE").lead && !member(c, "CODEX").lead);
        assert_eq!(c.progress, Some(Progress { done: 1, total: 3, percent: 33, weighted: false }));
        assert_eq!((member(c, "CODEX").done, member(c, "CODEX").total), (1, 1));
        assert_eq!(c.lots[1].files, "b|c.py");
        assert!(!c.to_close);
    }

    #[test]
    fn the_newest_of_the_table_and_the_report_wins() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | Attribuée |\n| 2 | Claude | b | x | - | ok | En attente |\n");
        let newer = report("codex", "status=\"waiting_review\" step=\"delivered\"", "2026-12-26T11:00+01:00", "");
        let c = &read(&[("TASKS.md", &t), ("RETOUR-CODEX.md", &newer)])[0];
        assert_eq!((c.lots[0].state, c.lots[0].reported, member(c, "CODEX").from, c.to_check), ("delivered", true, "report", 1));
        let older = report("codex", "status=\"waiting_review\" step=\"delivered\"", "2026-12-26T09:00+01:00", "");
        let c = &read(&[("TASKS.md", &t), ("RETOUR-CODEX.md", &older)])[0];
        assert_eq!((c.lots[0].state, c.lots[0].reported, member(c, "CODEX").from, c.to_check), ("assigned", false, "lots", 0));
        assert_eq!(member(c, "CODEX").report_state, Some("delivered"));
    }

    #[test]
    fn a_block_without_a_readable_date_is_not_hidden() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | Attribuée |\n");
        for (status, state) in [("blocked", "blocked"), ("waiting_approval", "decision"), ("waiting_review", "assigned")] {
            let r = report("codex", &format!("status=\"{status}\""), "soon", "");
            assert_eq!(member(&read(&[("REGLES.md", RULES), ("TASKS.md", &t), ("RETOUR-CODEX.md", &r)])[0], "CODEX").state, state, "{status}");
        }
    }
    #[test]
    fn a_report_never_validates_its_own_work_nor_moves_a_lot_in_doubt() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | En cours |\n");
        let me = report("codex", "status=\"completed\"", "2026-12-26T11:00+01:00", "");
        let c = &read(&[("TASKS.md", &t), ("RETOUR-CODEX.md", &me)])[0];
        assert_eq!((c.lots[0].state, c.progress.as_ref().unwrap().done), ("delivered", 0));
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | En cours |\n| 2 | Codex | b | x | - | ok | En attente |\n");
        let c = &read(&[("TASKS.md", &t), ("RETOUR-CODEX.md", &me)])[0];
        assert_eq!((c.lots[0].state, c.lots[1].state), ("doing", "waiting"));
    }

    #[test]
    fn progress_is_unknown_rather_than_invented() {
        for rows in ["| 1 | Codex | a | x | - | ok | presque |\n| 2 | Codex | a | x | - | ok | Validée |\n", ""] {
            let c = &read(&[("TASKS.md", &tasks("status=\"in_progress\"", "2026-12-26", rows))])[0];
            assert_eq!(c.progress, None, "{rows}");
        }
        let c = &read(&[("TASKS.md", &tasks("status=\"in_progress\"", "2026-12-26", "| 1 | Codex | a | x | - | ok | presque |\n"))])[0];
        assert_eq!(c.lots[0].raw.as_deref(), Some("presque"));
    }

    #[test]
    fn weights_and_phases_of_an_advanced_mission() {
        let t = "<!-- mission id=\"A-1\" status=\"in_progress\" updated=\"2026-12-26\" -->\n| Lot | Responsable | Résultat | Phase | Poids | État |\n|:--|---|---|---|--:|---|\n| 1 | Codex | a | Base | 3 | Validée |\n| 2 | Codex | b | Écran | 1 | En cours |\n";
        let c = &read(&[("REGLES.md", "- Niveau : avancé\n"), ("TASKS.md", t)])[0];
        assert_eq!((c.level, c.progress.clone()), (Some("advanced"), Some(Progress { done: 1, total: 2, percent: 75, weighted: true })));
        assert_eq!(c.lots[1].phase, "Écran");
        let half = t.replace("| 1 | En cours", "|  | En cours");
        assert_eq!(read(&[("TASKS.md", &half)])[0].progress, Some(Progress { done: 1, total: 2, percent: 50, weighted: false }));
    }

    #[test]
    fn a_simple_mission_lives_in_one_document_with_two_of_the_same_ai() {
        let m = format!("# Mission C-1 : message clair\n\nProjet : Démo, `D:\\Demo`\n\nVérification : ok. Niveau : Simple.\n\n## Équipe\n- Claude 1 : pilote (coordination, bilan)\n- Codex : correction\n- Claude 2 : test\n\n## Lots\n<!-- mission id=\"C-1\" status=\"ready\" owner=\"Claude 1\" title=\"Clair\" updated=\"2026-12-26T09:53:17+01:00\" -->\n\n{HEAD}| L1 | Codex | a | x | - | ok | ready |\n| L2 | Claude 2 | b | x | - | ok | ready |\n| L3 | Claude 1 | c | x | - | ok | planned |\n\n## Fichiers réservés\n- `a` : Codex\n");
        let c = &read(&[("MISSION.md", &m), ("MISSION-CLAUDE-2.md", ""), ("MISSION-CODEX.md", "")])[0];
        assert_eq!((c.level, c.state), (Some("simple"), "assigned"));
        assert_eq!(c.members.iter().map(|m| m.key.as_str()).collect::<Vec<_>>(), ["CLAUDE-1", "CODEX", "CLAUDE-2"]);
        assert!(member(c, "CLAUDE-1").lead);
        assert_eq!(member(c, "CLAUDE-2").mission.as_deref(), Some("MISSION-CLAUDE-2.md"));
        assert_eq!(member(c, "CLAUDE-1").state, "waiting");
        // Written "claude" on the line: still Claude 1 when it is the only one.
        let c = &read(&[("MISSION.md", &m.replace("owner=\"Claude 1\"", "owner=\"claude\"").replace("Claude 2", "Gemini"))])[0];
        assert!(member(c, "CLAUDE-1").lead && c.members.len() == 3);
    }

    #[test]
    fn an_unusual_ai_and_the_owner_are_told_apart() {
        let t = tasks("status=\"in_progress\"", "2026-12-26", "| 1 | Mon IA maison | a | x | - | ok | En cours |\n| 2 | Aurore | choisir | x | - | ok | Décision nécessaire |\n| 3 | à définir | b | x | - | ok | En attente |\n| 4 | Codex et Gemini | b | x | - | ok | En attente |\n");
        let c = &read(&[("TASKS.md", &t), ("MISSION-MON-IA-MAISON.md", "")])[0];
        assert_eq!(c.members.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Claude", "Mon IA maison", "Codex", "Gemini"]);
        assert!(member(c, "MON-IA-MAISON").mission.is_some());
        assert!(c.lots[1].owners.is_empty() && c.lots[3].owners.len() == 2);
    }

    #[test]
    fn a_decision_gives_its_question_and_a_finished_mission_waits_to_be_closed() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | En cours |\n");
        let r = report("codex", "status=\"waiting_approval\"", "2026-12-26T10:30+01:00", "- Blocages et décisions nécessaires : garder l’ancien format ?");
        let c = &read(&[("TASKS.md", &t), ("RETOUR-CODEX.md", &r)])[0];
        assert_eq!((member(c, "CODEX").state, member(c, "CODEX").note.as_deref()), ("decision", Some("garder l’ancien format ?")));
        let all = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Codex | a | x | - | ok | Clôturée |\n");
        assert!(read(&[("TASKS.md", &all)])[0].to_close);
        assert!(!read(&[("TASKS.md", &all.replace("status=\"in_progress\"", "status=\"completed\""))])[0].to_close);
    }

    #[test]
    fn a_takeover_names_the_ai_replaced_and_a_change_of_lead_is_followed() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "").replace("owner=\"claude\"", "owner=\"codex\"");
        let c = &read(&[("REGLES.md", RULES), ("TASKS.md", &t), ("REPRISE-CODEX.md", "# HUB-1 | Reprise par Codex, remplacement de Claude\n")])[0];
        assert!(member(c, "CODEX").lead && !member(c, "CLAUDE").lead);
        assert_eq!(member(c, "CODEX").replaces.as_deref(), Some("Claude"));
    }

    #[test]
    fn several_missions_in_one_document_are_kept_apart_and_examples_are_not_read() {
        let t = format!("<!-- mission id=\"A-1\" status=\"in_progress\" updated=\"2026-12-25\" -->\n<!-- mission id=\"A-2\" status=\"completed\" updated=\"2026-12-25\" -->\n<!-- mission id=\"A-1\" status=\"blocked\" updated=\"2026-12-26\" -->\n~~~\n<!-- mission id=\"X-9\" status=\"ready\" updated=\"2026-12-26\" -->\n~~~\n{HEAD}| 1 | Codex | a | x | - | ok | Validée |\n");
        let c = read(&[("TASKS.md", &t)]);
        assert_eq!(c.iter().map(|c| (c.id.as_str(), c.state)).collect::<Vec<_>>(), [("A-1", "blocked"), ("A-2", "closed")]);
        assert!(c.iter().all(|c| c.lots.is_empty() && c.progress.is_none()));
    }

    #[test]
    fn a_folder_without_a_mission_is_nothing_and_one_without_its_line_is_unknown() {
        assert!(read(&[("TASKS.md", "# Notes\n")]).is_empty());
        assert!(read(&[("TESTS.md", "")]).is_empty());
        let c = &read(&[("REGLES.md", RULES)])[0];
        assert_eq!((c.id.as_str(), c.state, c.progress.is_none()), ("", "unknown", true));
        // Unknown status, future date, wrong number: nothing breaks, nothing is claimed.
        assert_eq!(read(&[("TASKS.md", &tasks("status=\"almost\"", "2036-12-26", ""))])[0].state, "unknown");
        assert_eq!(read(&[("TASKS.md", &tasks("status=\"almost\"", "2036-12-26", ""))])[0].updated_ms, None);
    }

    #[test]
    fn only_expected_names_are_known() {
        for n in ["MISSION.md", "MISSION-CLAUDE-2.md", "RETOUR-CODEX.md", "REPRISE-GEMINI.md", "LOCKS.json"] {
            assert!(is_expected(n), "{n}");
        }
        for n in ["notes.md", "MISSION-.md", "MISSION-a b.md", "MISSION-..\\X.md", "mission.md", "RETOUR-CODEX.md.bak", "MISSION-CODEX.txt"] {
            assert!(!is_expected(n), "{n}");
        }
    }

    #[test]
    fn a_huge_document_stays_bounded() {
        let rows = "| 1 | Codex | a | x | - | ok | En cours |\n".repeat(5000);
        let t = tasks("status=\"in_progress\"", "2026-12-26", &rows) + &"x".repeat(900_000);
        let from = std::time::Instant::now();
        assert_eq!(read(&[("TASKS.md", &t)])[0].lots.len(), MAX_LOTS);
        assert!(from.elapsed().as_secs() < 5);
    }

    /// The form of a new mission: one document for a simple one, and a report per partner for a standard one.
    #[test]
    fn one_document_holds_the_whole_mission() {
        for head in ["| Lot | Responsable | Résultat | Fichiers | Dépend de | Contrôle | État |", "| Task | Owner | Result | Files | Depends on | Check | State |"] {
            let m = format!("# testproject-004 | The engine\n<!-- mission id=\"testproject-004\" project=\"testproject\" status=\"in_progress\" owner=\"Claude\" title=\"The engine\" updated=\"2026-12-26T10:00+01:00\" -->\n\n{head}\n|---|---|---|---|---|---|---|\n| 1 | Codex | Engine | src/a.rs | - | tests | completed |\n| 2 | Claude | Page | ui/b.js | 1 | looks right | in_progress |\n\n## Codex\nWrite the engine.\n");
            let c = &read(&[("MISSION.md", &m)])[0];
            assert_eq!((c.id.as_str(), c.state, c.project_name.as_deref()), ("testproject-004", "doing", Some("testproject")));
            assert_eq!(c.progress, Some(Progress { done: 1, total: 2, percent: 50, weighted: false }));
            assert_eq!(c.members.iter().map(|m| (m.key.as_str(), m.lead, m.state)).collect::<Vec<_>>(), [("CLAUDE", true, "doing"), ("CODEX", false, "closed")]);
            assert_eq!((c.lots[0].files.as_str(), c.lots[1].depends.as_str(), c.lots[1].check.as_str()), ("src/a.rs", "1", "looks right"));
            let r = report("codex", "status=\"blocked\"", "2026-12-26T11:00+01:00", "").replace("HUB-1", "testproject-004");
            let c = &read(&[("MISSION.md", &m), ("RETOUR-CODEX.md", &r)])[0];
            assert_eq!((member(c, "CODEX").state, member(c, "CODEX").report.as_deref()), ("blocked", Some("RETOUR-CODEX.md")));
        }
    }

    fn mate(name: &str, lead: bool, agents: &[&str]) -> Mate {
        Mate { name: name.into(), role: String::new(), lead, agents: agents.iter().map(|a| super::super::made::Helper { name: a.to_string(), about: String::new() }).collect() }
    }
    fn with(members: Vec<Mate>, files: &[(&str, &str)]) -> Coordination {
        let docs: Vec<(String, String)> = files.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect();
        let names: Vec<String> = files.iter().map(|(n, _)| n.to_string()).collect();
        let made = [Made { id: "HUB-1".into(), members, ..Default::default() }];
        parse_with(&docs, &names, &made, "Aurore", &Privacy::default(), NOW).remove(0)
    }

    /// However the orchestrator writes them, the agents stay under their AI, each with its own progress.
    #[test]
    fn the_agents_of_an_ai_are_not_more_ais() {
        let rows = "| 1 | Claude (dev) | a | x | - | ok | Validée |\n| 2 | dev | b | x | - | ok | En cours |\n| 3 | Claude tester | c | x | - | ok | En attente |\n| 4 | Designer (Claude) | d | x | - | ok | Bloquée |\n| 5 | Codex | e | x | - | ok | En cours |\n| 6 | orchestrator | f | x | - | ok | En attente |\n";
        let c = with(vec![mate("Claude", true, &["dev", "tester", "designer", "writer"]), mate("Codex", false, &[])], &[("TASKS.md", &tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", rows))]);
        assert_eq!(c.members.iter().map(|m| m.key.as_str()).collect::<Vec<_>>(), ["CLAUDE", "CODEX"]);
        let hands: Vec<_> = member(&c, "CLAUDE").agents.iter().map(|h| (h.name.as_str(), h.state, h.done, h.total)).collect();
        assert_eq!(hands, [("dev", "doing", 1, 2), ("tester", "waiting", 0, 1), ("designer", "blocked", 0, 1), ("writer", "none", 0, 0)]);
        assert_eq!((member(&c, "CLAUDE").done, member(&c, "CLAUDE").total, member(&c, "CODEX").total), (1, 5, 1));
        assert_eq!(c.lots.iter().map(|l| l.agents.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join("+")).collect::<Vec<_>>(), ["dev", "dev", "tester", "designer", "", ""]);
        assert!(c.lots.iter().all(|l| l.owners.len() == 1));
        assert_eq!(c.progress.map(|p| (p.done, p.total)), Some((1, 6)));
    }

    /// "Task | Who | State" is a table of tasks too, unless the document has one of lots: nothing is counted twice.
    #[test]
    fn a_table_of_tasks_is_read_with_the_words_people_use() {
        let doc = |body: &str| format!("# HUB-1\n<!-- mission id=\"HUB-1\" status=\"in_progress\" owner=\"claude\" title=\"Refonte\" updated=\"2026-12-26T10:00+01:00\" -->\n\n{body}");
        let seen = |body: &str| {
            let c = with(vec![mate("Claude", true, &["dev", "tester"])], &[("MISSION.md", &doc(body))]);
            (c.progress.map(|p| (p.done, p.total)), c.lots.iter().map(|l| format!("{}:{}:{}", l.id, l.result, l.agents.iter().map(|a| a.name.as_str()).collect::<String>())).collect::<Vec<_>>())
        };
        let want = (Some((1, 2)), vec!["1:a:dev".to_string(), "2:b:tester".to_string()]);
        for head in ["| Tâche | Responsable | Résultat | État |", "| Lot | Qui | Tâche | Statut |", "| Task | Agent | Result | State |"] {
            assert_eq!(seen(&format!("{head}\n|---|---|---|---|\n| 1 | Claude (dev) | a | completed |\n| 2 | tester | b | in_progress |\n")), want, "{head}");
        }
        assert_eq!(seen("| Tâche | Qui | État |\n|---|---|---|\n| la page | dev | validée |\n").0, Some((1, 1)));
        assert_eq!(seen("| Tâche | État |\n|---|---|\n| la page | validée |\n"), (None, vec![]), "nobody is named");
        let two = format!("{HEAD}| 1 | dev | a | x | - | ok | Validée |\n\n| Tâche | Qui | État |\n|---|---|---|\n| la même | dev | en cours |\n");
        assert_eq!(seen(&two), (Some((1, 1)), vec!["1:a:dev".to_string()]));
    }

    /// Without the form of a coordination made here, nothing changes: a name nobody knows is still somebody.
    #[test]
    fn without_a_form_a_name_stays_what_it_was() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Claude | a | x | - | ok | En cours |\n| 2 | dev | b | x | - | ok | En cours |\n");
        let c = &read(&[("TASKS.md", &t)])[0];
        assert_eq!(c.members.iter().map(|m| (m.key.as_str(), m.agents.len())).collect::<Vec<_>>(), [("CLAUDE", 0), ("DEV", 0)]);
    }

    /// The report of an agent is not the one of its AI, and the one of another AI still is.
    /// `Claude: Engine 1/2 doing`: the agents of each AI.
    fn hands(c: &Coordination) -> Vec<String> {
        c.members.iter().flat_map(|m| m.agents.iter().map(|h| format!("{}: {} {}/{} {}", m.name, h.name, h.done, h.total, h.state))).collect()
    }

    #[test]
    fn names_between_parentheses_are_the_agents_of_one_ai_even_without_a_form() {
        let t = format!("# RIVER-07 | Un pont sur la rivière\n<!-- mission id=\"RIVER-07\" project=\"river\" status=\"in_progress\" owner=\"Claude\" title=\"Un pont\" updated=\"2026-12-26T10:00+01:00\" -->\n\nQui fait quoi : `EQUIPE.md`. Ici, seulement le travail, dans l'ordre.\n\n{HEAD}\
| 1 | Claude (Maçon) | Maçon : Poser les piles | `stone/`, `base/` | aucune | les piles tiennent | En cours |\n\
| 2 | Claude (Vitrail) | Vitrail : Les fenêtres | `glass/a.js` | aucune | tout est clair | Validée |\n\
| 3 | Claude (Relecture) | Relecture : Défauts classés | aucun | 1, 2 | chacun vérifié | En attente |\n\
| 4 | Claude (Orchestrator) | Orchestrator : Résultat montré à Aurore | aucun | 3 | tout repasse | En attente |\n\
| 5 | Claude (vitrail) | Vitrail : Un bouton, avec Maçon | `glass/b.js` | aucune | on reste au même endroit | En cours |\n\
| 6 | Codex (relecture) | Un autre regard | aucun | 5 | fait | En attente |\n\
| 7 | Maçon | Maçon : Le parapet | aucun | 1 | fait | En attente |\n\nProchaine action : lots 1 et 5, par Maçon et Vitrail.\n");
        let c = &read(&[("TASKS.md", &t), ("REGLES.md", "# Règles\n\n- Pilote : Claude. Participants : Claude (Maçon), Claude (Vitrail), Codex (relecture)\n")])[0];
        assert_eq!(c.members.iter().map(|m| (m.name.as_str(), m.lead, m.total)).collect::<Vec<_>>(), [("Claude", true, 6), ("Codex", false, 1)]);
        assert_eq!(hands(c), ["Claude: Maçon 0/2 doing", "Claude: Vitrail 1/2 doing", "Claude: Relecture 0/1 waiting", "Claude: Orchestrator 0/1 waiting"]);
        assert_eq!((c.lots[0].owners.clone(), c.lots[0].agents[0].name.as_str(), c.lots[6].agents[0].name.as_str()), (vec!["CLAUDE".to_string()], "Maçon", "Maçon"));
        assert!(c.lots[5].agents.is_empty());
        assert_eq!((member(c, "CLAUDE").role.as_deref(), member(c, "CODEX").role.as_deref()), (None, Some("relecture")));
    }

    #[test]
    fn what_stands_between_parentheses_is_not_always_an_agent() {
        let none = |rows: &[&str]| {
            let rows: String = rows.iter().enumerate().map(|(i, who)| format!("| {i} | {who} | a | x | - | ok | En cours |\n")).collect();
            let c = read(&[("TASKS.md", &tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", &rows))]).remove(0);
            assert_eq!(hands(&c), Vec::<String>::new(), "{rows}");
            c
        };
        // One name, however often it comes back, is what it does.
        none(&["Codex (relecture)", "Codex (Relecture)", "Claude (moteur)"]);
        // A state, a time, a list of jobs, or an AI.
        none(&["Codex (terminé)", "Codex (en cours)", "Codex (2 h)", "Codex (12)", "Codex (code, tests)", "Codex (Claude)"]);
        // People are no AI with agents.
        none(&["Aurore (accord)", "Aurore (choix)", "Camille (matin)", "Camille (soir)"]);
        // Two sessions of the same AI are two.
        assert_eq!(none(&["Claude 1 (moteur)", "Claude 2 (page)"]).members.len(), 3);
    }

    #[test]
    fn a_form_without_agents_gets_those_of_the_documents_and_one_with_agents_stays_as_it_is() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Claude (Maçon) | a | x | - | ok | Validée |\n| 2 | Claude (Vitrail) | b | x | - | ok | En cours |\n| 3 | Codex (essais) | c | x | - | ok | En cours |\n| 4 | Codex (plans) | c | x | - | ok | En cours |\n");
        let c = with(vec![mate("Claude", true, &[]), mate("Codex", false, &[])], &[("TASKS.md", &t)]);
        assert_eq!(hands(&c), ["Claude: Maçon 1/1 validated", "Claude: Vitrail 0/1 doing", "Codex: essais 0/1 doing", "Codex: plans 0/1 doing"]);
        let c = with(vec![mate("Claude", true, &["Maçon"]), mate("Codex", false, &[])], &[("TASKS.md", &t)]);
        assert_eq!(hands(&c), ["Claude: Maçon 1/1 validated"]);
    }

    #[test]
    fn a_document_of_an_agent_is_not_the_one_of_its_ai() {
        let t = tasks("status=\"in_progress\"", "2026-12-26T10:00+01:00", "| 1 | Claude (dev) | a | x | - | ok | En cours |\n");
        let c = with(vec![mate("Claude", true, &["dev"]), mate("Codex", false, &[])], &[("TASKS.md", &t), ("RETOUR-DEV.md", ""), ("RETOUR-CODEX.md", "")]);
        assert_eq!(c.members.iter().map(|m| (m.key.as_str(), m.report.as_deref())).collect::<Vec<_>>(), [("CLAUDE", None), ("CODEX", Some("RETOUR-CODEX.md"))]);
    }

    #[test]
    fn what_a_new_mission_does_not_say_comes_from_the_one_before() {
        let mate = |name: &str, role: &str, lead: bool, agents: &[&str]| Mate { name: name.into(), role: role.into(), lead, agents: agents.iter().map(|a| Helper { name: a.to_string(), about: "before".into() }).collect() };
        let before = vec![mate("Claude", "Pictures", true, &["dev", "tests"]), mate("Codex", "Sound", false, &[])];
        let read = |t: &str| {
            let made = [Made { id: "FILMS-02".into(), members: before.clone(), inherited: true, ..Default::default() }];
            let docs = [("MISSION.md".to_string(), format!("<!-- mission id=\"FILMS-02\" status=\"in_progress\" owner=\"Claude\" -->\n{t}"))];
            let mut c = parse_with(&docs, &["MISSION.md".into()], &made, "", &Privacy::default(), 1_798_300_000_000).remove(0);
            fill(&mut c, &before, "advanced", "", &Privacy::default());
            c
        };
        let team = |c: &Coordination| c.members.iter().map(|m| format!("{}{}: {} [{}]", m.name, if m.lead { "*" } else { "" }, m.role.as_deref().unwrap_or("-"), m.agents.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
        let c = read("# The sea\n");
        assert_eq!((team(&c), c.level), (vec!["Claude*: Pictures [dev tests]".to_string(), "Codex: Sound []".into()], Some("advanced")));
        // The documents name who takes part, what they do, their agents and the level: they win.
        let c = read("Niveau : simple\n\n| Lot | Responsable | État |\n|---|---|---|\n| 1 | Claude (dev) | en cours |\n| 2 | Claude (painter) | en cours |\n| 3 | Gemini | à faire |\n");
        assert_eq!((team(&c), c.level), (vec!["Claude*: Pictures [dev painter]".to_string(), "Gemini: - []".into()], Some("simple")));
        assert_eq!(c.progress, Some(Progress { done: 0, total: 3, percent: 0, weighted: false }), "a task to do does not hide the bar");
        // One AI alone for every task is a team as well.
        assert_eq!(team(&read("| Lot | Responsable | État |\n|---|---|---|\n| 1 | Claude | en cours |\n")), ["Claude*: Pictures [dev tests]"]);
    }
}
