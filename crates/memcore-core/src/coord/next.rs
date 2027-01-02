//! What comes after a mission that is finished: the question asked to its owner (wait for the next one with the same team, or file it),
//! and how the next one is recognised. Only a mission that was seen open, then finished, asks: those that were over before stay as they
//! are. One that goes on with the same work and the same team (`goes_on`) needs no question: it takes the place by itself, and while both
//! are at work they are one card. Pure: the cards are given, the disk and the files of the user are in `src-tauri/src/coord_next.rs`.
use super::agents::{ai_of, key as job_of, leads, words};
use super::folder_words::fold;
use super::made::Mate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const MAX_ROWS: usize = 200;
const MAX_LINKS: usize = 60;
const MAX_OPEN: usize = 600;
const MAX_KNOWN: usize = 400;
/// The teams kept, all together: the file stays one that can be read back.
const MAX_TEAMS: usize = 512 << 10;
/// Written with the name of an AI, these say nothing of its job.
const TOOL_WORDS: [&str; 5] = ["code", "cli", "desktop", "app", "agent"];

/// Where a card stands, for what follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Open,
    Finished,
    Cancelled,
    /// Its documents do not say it clearly: nothing is decided from that.
    Unsure,
}

/// Where the documents of a mission say it stands. `own`: files of the user's own, where no line has to say that it is closed.
pub fn end_of(c: &super::folder::Coordination, own: bool) -> End {
    let all = c.progress.as_ref().is_some_and(|p| p.percent == 100 && p.done == p.total);
    match c.state {
        "cancelled" => End::Cancelled,
        "closed" | "validated" => End::Finished,
        "decision" | "blocked" => End::Open,
        _ if c.to_close || (own && all) => End::Finished,
        "unknown" => End::Unsure,
        _ => End::Open,
    }
}

/// A card of the page: its key there, and what is kept of it once it is finished.
#[derive(Debug, Clone)]
pub struct Card {
    /// `f:…`, `m:…` or `c:…`, as in `ui/coordination/board-model.js`.
    pub key: String,
    pub id: String,
    /// Id of its project in the settings, and the folder written there.
    pub project: Option<String>,
    pub project_path: String,
    /// The name its documents give to its project, when that is none of the settings.
    pub named: String,
    pub private: bool,
    pub title: String,
    pub level: String,
    pub members: Vec<Mate>,
    pub done: usize,
    pub total: usize,
    pub end: End,
    /// Somebody is at work on it: it is not only planned.
    pub begun: bool,
}
impl Card {
    fn whose(&self) -> Option<String> {
        whose(self.project.as_deref(), &self.named)
    }
}
/// The project of a mission: the one of the settings, else the one its documents name. `None`: nobody knows, and two of those may be about
/// anything.
fn whose(project: Option<&str>, named: &str) -> Option<String> {
    let named = Some(fold(named.trim())).filter(|n| !n.is_empty());
    project.map(|p| format!("id {p}")).or(named.map(|n| format!("name {n}")))
}

/// A finished mission, and what its owner said of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub key: String,
    /// ask | wait | close
    pub choice: String,
    pub id: String,
    /// The identifier to give to the next one. Empty when this one has no number.
    pub next: String,
    pub project: Option<String>,
    pub project_path: String,
    pub private: bool,
    /// As in `Card`. Never kept for a private project, like the title.
    pub named: String,
    pub title: String,
    pub level: String,
    pub members: Vec<Mate>,
    pub since_ms: i64,
    pub done: usize,
    pub total: usize,
    /// The missions of the project that were there when the owner chose to wait: none of them is the next one.
    pub known: Vec<String>,
    /// They could not all be looked at then: those of the first look that can are known too.
    pub unread: bool,
    /// Missions that go on with this work, and that the owner took its place back from: they do not take it again.
    pub apart: Vec<String>,
    /// In files of the user's own, the tasks that were there at that moment (`own::before`): finished, and left aside.
    pub old: Vec<u32>,
    pub left: Vec<u32>,
}

/// A mission that took the place of another one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Link {
    pub key: String,
    pub id: String,
    pub project: Option<String>,
    /// The identifier of the mission before, with its level and its team: what the new documents do not say comes from there.
    pub after: String,
    pub level: String,
    pub members: Vec<Mate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Opened {
    pub id: String,
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Follow {
    /// The missions seen open, by key: these only ask when they are finished, even while the app was closed.
    pub open: BTreeMap<String, Opened>,
    pub rows: Vec<Row>,
    pub links: Vec<Link>,
}

/// `VIDEOS-`, 1 and 2 for `VIDEOS-01`: what comes before the number, the number and its width. Nothing for a year or a date.
pub fn split_number(id: &str) -> Option<(&str, u32, usize)> {
    let id = id.trim();
    // `HUB-4 A` is a part of `HUB-4`.
    let id = match id.rsplit_once(' ') {
        Some((head, part)) if part.len() == 1 && part.bytes().all(|b| b.is_ascii_uppercase()) && head.ends_with(|c: char| c.is_ascii_digit()) => head,
        _ => id,
    };
    let letters = id.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &id[letters.len()..];
    let n: u32 = digits.parse().ok().filter(|_| digits.len() <= 6)?;
    let year = |s: &str| s.len() == 4 && s.parse::<u32>().is_ok_and(|y| (1990..2100).contains(&y));
    let mut before = letters.trim_end_matches(['-', '.', '_']).rsplit(['-', '.', '_']);
    let date = digits.len() <= 2 && before.next().is_some_and(|m| m.len() == 2 && m.bytes().all(|b| b.is_ascii_digit())) && before.next().is_some_and(year);
    (letters.chars().any(char::is_alphabetic) && !year(digits) && !date).then_some((letters, n, digits.len()))
}

/// What the identifiers of missions that follow each other have in common: `videos` for `VIDEOS-02`.
pub fn letters(id: &str) -> Option<String> {
    split_number(id).map(|(l, _, _)| l.trim_end_matches(['-', '.', '_', ' ']).to_lowercase())
}
/// `VIDEOS-02` and `videos-10` are of the same kind.
pub fn same_letters(a: &str, b: &str) -> bool {
    letters(a).is_some_and(|a| letters(b) == Some(a))
}

/// What the name of an AI says of its job: `engine` for `Claude (Engine)`, nothing for `Claude Code 2`.
fn job_in_name(name: &str) -> String {
    let plain = |w: &String| ai_of(w).is_some() || TOOL_WORDS.contains(&w.as_str()) || w.bytes().all(|b| b.is_ascii_digit());
    let ai = ai_of(name).is_some();
    words(name).into_iter().filter(|w| !(ai && plain(w))).collect::<Vec<_>>().join("-")
}
/// The AIs of a team, each with its jobs (its role, its agents, what its name says of it), however they are typed and in any order.
fn crew(team: &[Mate]) -> Vec<(Option<&'static str>, BTreeSet<String>)> {
    let one = |m: &Mate| {
        let jobs = m.agents.iter().map(|a| job_of(&a.name)).chain([job_of(&m.role), job_in_name(&m.name)]);
        (ai_of(&m.name), jobs.filter(|j| !j.is_empty()).collect())
    };
    let mut all: Vec<_> = team.iter().map(one).collect();
    all.sort();
    all
}
/// The jobs in a team, each in the ways it is called there: an AI, by its role or by its name, and each of its agents. Not the one who leads:
/// every team has one. An AI without a job says nothing.
pub fn jobs_of(team: &[Mate]) -> Vec<Vec<String>> {
    let each = |m: &Mate| [vec![job_of(&m.role), job_in_name(&m.name)]].into_iter().chain(m.agents.iter().map(|a| vec![job_of(&a.name)])).collect::<Vec<_>>();
    let told = |mut ways: Vec<String>| {
        ways.retain(|j| !j.is_empty() && !leads(j) && !super::team::says_lead(j));
        ways.sort();
        ways.dedup();
        ways
    };
    let all: BTreeSet<Vec<String>> = team.iter().flat_map(each).map(told).filter(|ways| !ways.is_empty()).collect();
    all.into_iter().collect()
}
/// The same AIs with the same jobs. A mission that names nobody has the team of no other one.
pub fn same_team(a: &[Mate], b: &[Mate]) -> bool {
    !a.is_empty() && crew(a) == crew(b)
}
/// The same for the missions that may follow each other, as `goes_on` tells them: one project, the same letters, the same team. `None`: no
/// other one follows this one.
pub fn line_of(c: &Card) -> Option<String> {
    let (whose, letters) = c.whose().zip(letters(&c.id)).filter(|_| !c.members.is_empty())?;
    let team: Vec<String> = crew(&c.members).into_iter().map(|(ai, jobs)| format!("{}:{}", ai.unwrap_or(""), jobs.into_iter().collect::<Vec<_>>().join(","))).collect();
    Some([whose, letters, team.join("|")].join("\0"))
}

fn number(id: &str) -> u32 {
    split_number(id).map_or(0, |x| x.1)
}
/// `A` for `HUB-4 A`.
fn part_of(id: &str) -> Option<char> {
    split_number(id).and(id.trim().chars().last()).filter(char::is_ascii_uppercase)
}

/// An open mission that goes on with the work of `id`: the same project (`whose`), the same letters, a higher number and the same team.
fn goes_on(id: &str, whose: Option<&str>, team: &[Mate], c: &Card) -> bool {
    c.end == End::Open && whose.is_some() && same_letters(id, &c.id) && number(&c.id) > number(id) && c.whose().as_deref() == whose && same_team(team, &c.members)
}
/// The closest of those that go on with `id`, and of the parts of one mission the one with the same letter.
fn heir<'a>(id: &str, whose: Option<&str>, team: &[Mate], apart: &[String], cards: impl Iterator<Item = &'a Card>) -> Option<&'a Card> {
    let all = cards.filter(|c| goes_on(id, whose, team, c) && !apart.iter().any(|a| same(a, &c.id)));
    all.min_by_key(|c| (number(&c.id), part_of(&c.id) != part_of(id), c.id.to_lowercase(), &c.key))
}

/// The mission `key` is not over yet, and the mission `by` goes on with its work already: one card for both. One that is only planned has its
/// own until then: it says nothing of the work that is under way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Continued {
    pub key: String,
    pub by: String,
}
pub fn continued(cards: &[Card]) -> Vec<Continued> {
    // Few missions are of the same kind: the others are not compared.
    let kind = |c: &'_ Card| letters(&c.id).filter(|_| c.end == End::Open && c.begun);
    let mut like: HashMap<String, Vec<&Card>> = HashMap::new();
    for c in cards {
        if let Some(k) = kind(c) {
            like.entry(k).or_default().push(c);
        }
    }
    let by = |c: &Card| heir(&c.id, c.whose().as_deref(), &c.members, &[], like.get(&kind(c)?)?.iter().copied());
    cards.iter().filter_map(|c| Some(Continued { key: c.key.clone(), by: by(c)?.key.clone() })).collect()
}

/// The highest number a text gives to the missions with the letters of `id`.
pub fn highest_like(text: &str, id: &str) -> u32 {
    let words = text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '.' | '_')));
    words.map(|w| w.trim_matches(['-', '.', '_'])).filter(|w| same_letters(w, id)).filter_map(|w| split_number(w).map(|x| x.1)).max().unwrap_or(0)
}

/// The identifier after `id`, written the same way, above every number already given (`used`, and `top`). Empty without a number.
pub fn next_id<'a>(id: &str, used: impl Iterator<Item = &'a str>, top: u32) -> String {
    let Some((head, n, width)) = split_number(id) else { return String::new() };
    let last = used.filter(|u| same_letters(u, id)).filter_map(|u| split_number(u).map(|x| x.1)).fold(n.max(top), u32::max);
    format!("{head}{:0width$}", last + 1)
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}
/// The same mission: a project that is not known on one side does not tell them apart, but its folder does.
fn is_same(id: &str, project: Option<&str>, path: &str, c: &Card) -> bool {
    let at = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let elsewhere = !path.is_empty() && !c.project_path.is_empty() && at(path) != at(&c.project_path);
    !id.is_empty() && same(id, &c.id) && !elsewhere && (project.is_none() || c.project.is_none() || project == c.project.as_deref())
}

/// Of the identifiers nobody knew, the one that follows `id`: the closest number with the same letters, or else the only one.
pub fn pick_id<'a>(id: &str, new: &[&'a str]) -> Option<&'a str> {
    let n = split_number(id).map_or(0, |x| x.1);
    let of = |x: &str| split_number(x).map_or(0, |x| x.1);
    let near = new.iter().filter(|x| same_letters(x, id)).min_by_key(|x| (of(x) <= n, of(x)));
    near.or(if new.len() == 1 { new.first() } else { None }).copied()
}

impl Row {
    pub fn of(c: &Card, choice: &str, now: i64) -> Row {
        let mut r = Row { key: c.key.clone(), choice: choice.into(), id: c.id.clone(), since_ms: now, ..Row::default() };
        r.take(c);
        r
    }
    /// What the card says now, when it is still there.
    pub fn take(&mut self, c: &Card) {
        (self.project, self.project_path, self.private) = (c.project.clone(), c.project_path.clone(), c.private);
        (self.title, self.named) = if c.private { Default::default() } else { (c.title.clone(), c.named.clone()) };
        (self.level, self.members, self.done, self.total) = (c.level.clone(), c.members.clone(), c.done, c.total);
    }
    /// These missions are not the next one. The ones with the same letters are kept the longest.
    pub fn know(&mut self, ids: impl IntoIterator<Item = String>) {
        for id in ids {
            if !self.known.iter().any(|k| same(k, &id)) {
                self.known.push(id);
            }
        }
        let id = self.id.clone();
        self.known.sort_by_key(|k| same_letters(k, &id));
        self.known.drain(..self.known.len().saturating_sub(MAX_KNOWN));
    }
    /// Its project and its team, as its documents say now, or else as they were kept.
    fn of_now<'a>(&'a self, cards: &'a [Card]) -> (Option<String>, &'a [Mate]) {
        let card = cards.iter().find(|c| c.key == self.key);
        let project = card.filter(|_| self.project.is_none()).map_or_else(|| whose(self.project.as_deref(), &self.named), Card::whose);
        (project, card.map(|c| &c.members).filter(|m| !m.is_empty()).unwrap_or(&self.members))
    }
    /// It was filed and its owner takes it back: what goes on with it at this moment, or had its place, stays a mission of its own.
    pub fn take_back(&mut self, cards: &[Card], links: &[Link]) {
        let (whose, team) = self.of_now(cards);
        let went = links.iter().filter(|l| same(&l.after, &self.id) && l.project == self.project).map(|l| &l.id);
        let here = cards.iter().filter(|c| goes_on(&self.id, whose.as_deref(), team, c)).map(|c| &c.id);
        let apart = went.chain(here).take(MAX_LINKS).cloned().collect();
        self.apart = apart;
    }
}

impl Follow {
    /// A file from elsewhere stays within the same limits.
    pub fn bounded(mut self) -> Follow {
        self.rows.retain(|r| !r.key.is_empty() && !r.id.is_empty() && matches!(r.choice.as_str(), "ask" | "wait" | "close"));
        self.links.retain(|l| !l.key.is_empty() && !l.id.is_empty() && !l.after.is_empty());
        self.trim(&HashSet::new());
        self
    }

    fn trim(&mut self, here: &HashSet<String>) {
        while self.rows.len() > MAX_ROWS {
            // The oldest that is filed, those that are no longer on the screen first.
            let i = self.rows.iter().enumerate().min_by_key(|(_, r)| (r.choice != "close", here.contains(&r.key), r.since_ms)).map_or(0, |x| x.0);
            self.rows.remove(i);
        }
        let extra = self.links.len().saturating_sub(MAX_LINKS);
        self.links.drain(..extra);
        while self.open.len() > MAX_OPEN {
            let Some(k) = self.open.keys().find(|k| !here.contains(*k)).or(self.open.keys().next()).cloned() else { break };
            self.open.remove(&k);
        }
        let mut left = MAX_TEAMS;
        for m in self.links.iter_mut().rev().map(|l| &mut l.members).chain(self.rows.iter_mut().rev().map(|r| &mut r.members)) {
            let size: usize = m.iter().map(|m| 80 + m.name.len() + m.role.len() + m.agents.iter().map(|a| 40 + a.name.len() + a.about.len()).sum::<usize>()).sum();
            if size > left {
                m.clear();
            } else {
                left -= size;
            }
        }
    }

    pub fn row(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == key)
    }
    /// `heir` takes the place of this row, which is filed. Of two missions before it, it follows the closest one.
    pub fn hand_over(&mut self, key: &str, heir: &str, id: &str, project: Option<String>) {
        let Some(r) = self.rows.iter_mut().find(|r| r.key == key) else { return };
        r.choice = "close".into();
        (r.known, r.left, r.unread, r.apart) = (Vec::new(), Vec::new(), false, Vec::new());
        if self.links.iter().any(|l| l.key == heir && l.project == project && same_letters(&l.after, &r.id) && number(&l.after) > number(&r.id)) {
            return;
        }
        let link = Link { key: heir.into(), id: id.into(), project, after: r.id.clone(), level: r.level.clone(), members: r.members.clone() };
        self.links.retain(|l| l.key != heir);
        self.links.push(link);
    }
    /// The owner changed their mind: what had taken the place of this mission no longer follows it.
    pub fn undo(&mut self, id: &str, project: Option<&str>) {
        self.links.retain(|l| !(same(&l.after, id) && l.project.as_deref() == project));
    }

    /// A look at every card that could be read. One that is not there says nothing: its documents may be away for a moment, or tidied.
    /// `true`: something has to be kept.
    pub fn look(&mut self, cards: &[Card], now: i64) -> bool {
        let before = self.clone();
        let here: HashSet<String> = cards.iter().map(|c| c.key.clone()).collect();
        self.follow_moves(cards, &here);
        for c in cards {
            let row = self.rows.iter().position(|r| r.key == c.key);
            match (c.end, row) {
                (End::Unsure, _) => {}
                (End::Cancelled, _) => {
                    self.rows.retain(|r| r.key != c.key);
                    self.open.remove(&c.key);
                }
                // There is work in it again.
                (End::Open, _) => {
                    self.rows.retain(|r| r.key != c.key);
                    if !self.open.contains_key(&c.key) {
                        self.open.insert(c.key.clone(), Opened { id: c.id.clone(), project: c.project.clone() });
                    }
                }
                (End::Finished, None) => {
                    if self.open.remove(&c.key).is_some() {
                        self.rows.push(Row::of(c, "ask", now));
                    }
                }
                (End::Finished, Some(i)) => {
                    self.open.remove(&c.key);
                    let r = &mut self.rows[i];
                    if r.title.is_empty() && !c.private {
                        r.title = c.title.clone();
                    }
                }
            }
        }
        self.recognise(cards);
        for r in self.rows.iter_mut().filter(|r| r.choice != "close") {
            if r.next.is_empty() || cards.iter().any(|c| same(&c.id, &r.next)) {
                r.next = next_id(&r.id, cards.iter().map(|c| c.id.as_str()), 0);
            }
        }
        self.trim(&here);
        *self != before
    }

    /// The documents of a mission were moved, or it got a folder of its own: its card has another key.
    fn follow_moves(&mut self, cards: &[Card], here: &HashSet<String>) {
        let now_at = |key: &str, id: &str, project: Option<&str>, path: &str| cards.iter().filter(|_| !here.contains(key)).find(|c| is_same(id, project, path, c)).map(|c| c.key.clone());
        let mut taken: HashSet<String> = self.rows.iter().map(|r| r.key.clone()).collect();
        for r in &mut self.rows {
            if let Some(k) = now_at(&r.key, &r.id, r.project.as_deref(), &r.project_path).filter(|k| !taken.contains(k)) {
                taken.insert(k.clone());
                r.key = k;
            }
        }
        for l in &mut self.links {
            if let Some(k) = now_at(&l.key, &l.id, l.project.as_deref(), "") {
                l.key = k;
            }
        }
        let moved: Vec<(String, String)> = self.open.iter().filter_map(|(k, o)| Some((k.clone(), now_at(k, &o.id, o.project.as_deref(), "")?))).collect();
        for (from, to) in moved {
            if let Some(o) = self.open.remove(&from) {
                self.open.insert(to, o);
            }
        }
    }

    /// Does a mission follow one that is finished? One that goes on with the same team does, even when it was there before: nothing has to
    /// be asked. Otherwise, for an owner who waits, one of those that were not there when they chose to.
    fn recognise(&mut self, cards: &[Card]) {
        let mut taken: HashSet<String> = HashSet::new();
        let mut going: Vec<(String, &Card)> = Vec::new();
        for r in self.rows.iter().filter(|r| r.choice != "close" && !r.unread) {
            let (whose, team) = r.of_now(cards);
            if let Some(c) = heir(&r.id, whose.as_deref(), team, &r.apart, cards.iter()) {
                taken.insert(c.key.clone());
                going.push((r.key.clone(), c));
            }
        }
        for (key, c) in going {
            self.hand_over(&key, &c.key, &c.id, c.project.clone());
        }
        let mut waiting: Vec<Row> = self.rows.iter().filter(|r| r.choice == "wait" && !r.unread).cloned().collect();
        waiting.sort_by_key(|r| std::cmp::Reverse((number(&r.id), r.since_ms)));
        let new_for = |r: &Row, taken: &HashSet<String>| -> Vec<&Card> {
            cards.iter().filter(|c| c.end == End::Open && !c.id.is_empty() && c.key != r.key && !same(&c.id, &r.id) && c.project == r.project && !taken.contains(&c.key) && !r.known.iter().any(|k| same(k, &c.id))).collect()
        };
        let mut found: Vec<(String, &Card)> = Vec::new();
        // The same letters first, for all of them: nobody takes the one that follows another.
        for r in &waiting {
            let new: Vec<&Card> = new_for(r, &taken).into_iter().filter(|c| same_letters(&c.id, &r.id)).collect();
            let ids: Vec<&str> = new.iter().map(|c| c.id.as_str()).collect();
            if let Some(c) = pick_id(&r.id, &ids).and_then(|id| new.iter().find(|c| c.id == id)) {
                taken.insert(c.key.clone());
                found.push((r.key.clone(), c));
            }
        }
        for r in &waiting {
            let others = waiting.iter().any(|o| o.key != r.key && o.project == r.project);
            if r.project.is_none() || found.iter().any(|f| f.0 == r.key) {
                continue;
            }
            match new_for(r, &taken)[..] {
                [] => {}
                [c] if !others => {
                    taken.insert(c.key.clone());
                    found.push((r.key.clone(), c));
                }
                // Nobody can tell which one: each has its card, and the wait goes on without them.
                ref many => {
                    if let Some(x) = self.rows.iter_mut().find(|x| x.key == r.key) {
                        x.know(many.iter().map(|c| c.id.clone()));
                    }
                }
            }
        }
        for (key, c) in found {
            self.hand_over(&key, &c.key, &c.id, c.project.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::made::Helper;
    use super::*;

    fn card(id: &str, end: End) -> Card {
        let team = vec![Mate { name: "Claude".into(), role: "Engine".into(), lead: true, agents: vec![Helper { name: "writer".into(), about: "writes".into() }] }, Mate { name: "Codex".into(), role: "Review".into(), ..Mate::default() }];
        Card { key: format!("f:{id}"), id: id.into(), project: Some("garden".into()), project_path: "D:\\Demo\\garden".into(), named: String::new(), private: false, title: format!("About {id}"), level: "standard".into(), members: team, done: 2, total: 2, end, begun: true }
    }
    fn wait(f: &mut Follow, id: &str, cards: &[Card]) {
        let r = f.rows.iter_mut().find(|r| r.id == id).unwrap();
        (r.choice, r.known) = ("wait".into(), cards.iter().map(|c| c.id.clone()).collect());
    }
    /// Seen open, then finished, then waiting for the next one.
    fn waiting(ids: &[&str]) -> (Follow, Vec<Card>) {
        let mut f = Follow::default();
        f.look(&ids.iter().map(|i| card(i, End::Open)).collect::<Vec<_>>(), 1);
        let done: Vec<Card> = ids.iter().map(|i| card(i, End::Finished)).collect();
        f.look(&done, 2);
        ids.iter().for_each(|i| wait(&mut f, i, &done));
        (f, done)
    }
    /// `Claude: engine, tests` is an AI and its agents.
    fn with_team(list: &[&str]) -> Vec<Mate> {
        let one = |s: &&str| {
            let (name, agents) = s.split_once(": ").unwrap_or((s, ""));
            Mate { name: name.into(), agents: agents.split(", ").filter(|a| !a.is_empty()).map(|a| Helper { name: a.into(), about: String::new() }).collect(), ..Mate::default() }
        };
        list.iter().map(one).collect()
    }
    fn pairs(cards: &[Card]) -> Vec<(String, String)> {
        continued(cards).into_iter().map(|c| (c.key[2..].to_string(), c.by[2..].to_string())).collect()
    }
    fn of(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }
    fn with(done: &[Card], new: &[Card]) -> Vec<Card> {
        done.iter().chain(new).cloned().collect()
    }
    fn links(f: &Follow) -> Vec<(&str, &str)> {
        f.links.iter().map(|l| (l.after.as_str(), l.id.as_str())).collect()
    }
    fn choices(f: &Follow) -> Vec<(&str, &str)> {
        f.rows.iter().map(|r| (r.id.as_str(), r.choice.as_str())).collect()
    }

    #[test]
    fn the_next_identifier_is_written_the_same_way_and_was_never_used() {
        let next = |id: &str, used: &[&str]| next_id(id, used.iter().copied(), 0);
        for (id, used, want) in [
            ("VIDEOS-01", &[][..], "VIDEOS-02"), ("GARDEN-NEW-08", &["GARDEN-NEW-02"], "GARDEN-NEW-09"), ("atlas-004", &["ATLAS-3", "atlas-2-050"], "atlas-005"), ("VIDEOS-09", &[], "VIDEOS-10"),
            ("VIDEOS-99", &[], "VIDEOS-100"), ("VIDEOS-01", &["videos-02", "VIDEOS-07", "SITE-30"], "VIDEOS-08"), ("HUB-4 A", &["HUB-5 B"], "HUB-6"), ("V2", &[], "V3"), ("Plan 3", &[], "Plan 4"),
            ("redesign", &[], ""), ("2026", &[], ""), ("site-2026", &[], ""), ("log-2026-12-31", &[], ""), ("été-02", &[], "été-03"), ("", &[], ""), ("X-99999999999", &[], ""),
        ] {
            assert_eq!(next(id, used), want, "{id}");
        }
        assert_eq!(next_id("VIDEOS-01", std::iter::empty(), 5), "VIDEOS-06");
        assert_eq!(highest_like("# VIDEOS-03: done\nsee `videos-12`, VIDEOS-2026 and MY-VIDEOS-40.", "VIDEOS-01"), 12);
    }

    #[test]
    fn only_a_mission_seen_open_then_finished_asks() {
        let mut f = Follow::default();
        assert!(f.look(&[card("OLD-1", End::Finished), card("VIDEOS-01", End::Open)], 1));
        assert!(f.rows.is_empty(), "what was over before stays as it is");
        // Finished while the app was closed: the last state kept tells.
        let mut f: Follow = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        let done = [card("OLD-1", End::Finished), card("VIDEOS-01", End::Finished)];
        assert!(f.look(&done, 2));
        assert_eq!(choices(&f), [("VIDEOS-01", "ask")]);
        let r = &f.rows[0];
        assert_eq!((r.title.as_str(), r.level.as_str(), r.members.len(), r.next.as_str(), r.since_ms), ("About VIDEOS-01", "standard", 2, "VIDEOS-02", 2));
        assert!(!f.look(&done, 3), "nothing new, nothing to write");
        // Its documents are away, or cannot be understood for a moment: the question stays.
        assert!(!f.look(&[], 4) && !f.look(&[card("VIDEOS-01", End::Unsure)], 5));
        // Work in it again: it is open, and asks again once finished.
        f.look(&[card("VIDEOS-01", End::Open)], 6);
        assert!(f.rows.is_empty());
        f.look(&done, 7);
        assert_eq!(choices(&f), [("VIDEOS-01", "ask")]);
        // Cancelled is not finished.
        f.look(&[card("VIDEOS-01", End::Cancelled)], 8);
        assert!(f.rows.is_empty() && f.open.is_empty());
        f.look(&done, 9);
        assert!(f.rows.is_empty());
    }

    #[test]
    fn the_missions_known_are_bounded_and_those_with_the_same_letters_stay() {
        let (mut f, _) = waiting(&["VIDEOS-01"]);
        let r = &mut f.rows[0];
        r.know(["VIDEOS-02".to_string(), "videos-02".into(), "VIDEOS-01".into()]);
        r.know((0..900).map(|n| format!("SEA-{n}")));
        assert_eq!((r.known.len(), r.known.iter().filter(|k| same_letters(k, "VIDEOS-01")).count()), (MAX_KNOWN, 2));
        assert!(r.known.contains(&"SEA-899".to_string()) && !r.known.contains(&"SEA-0".to_string()));
    }

    #[test]
    fn nothing_is_recognised_while_the_missions_that_were_there_are_not_known() {
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        f.rows[0].unread = true;
        let all = with(&done, &[card("VIDEOS-02", End::Open)]);
        f.look(&all, 3);
        assert_eq!((choices(&f), links(&f).len()), (vec![("VIDEOS-01", "wait")], 0));
        f.rows[0].unread = false;
        f.look(&all, 4);
        assert_eq!((choices(&f), links(&f)), (vec![("VIDEOS-01", "close")], vec![("VIDEOS-01", "VIDEOS-02")]));
        assert!(f.rows[0].known.is_empty(), "of no use any more");
    }

    #[test]
    fn the_choice_of_a_project_that_left_the_settings_goes_to_no_other_project() {
        let (mut f, _) = waiting(&["VIDEOS-01"]);
        f.rows[0].project = None;
        let at = |path: &str| Card { key: "f:other".into(), project: Some("sea".into()), project_path: path.into(), ..card("VIDEOS-01", End::Finished) };
        f.look(&[at("D:\\Demo\\sea")], 3);
        assert_eq!(f.rows[0].key, "f:VIDEOS-01");
        // The same folder, written another way, under a new name in the settings.
        f.look(&[at("d:/demo/garden/")], 4);
        assert_eq!(f.rows[0].key, "f:other");
    }

    #[test]
    fn a_private_project_keeps_no_title() {
        let mut f = Follow::default();
        let of = |end| Card { private: true, named: "About that".into(), ..card("VIDEOS-01", end) };
        f.look(&[of(End::Open)], 1);
        f.look(&[of(End::Finished)], 2);
        f.look(&[of(End::Finished)], 3);
        assert_eq!((f.rows[0].title.as_str(), f.rows[0].private), ("", true));
        assert!(!serde_json::to_string(&f).unwrap().contains("About"));
    }

    #[test]
    fn the_same_letters_take_the_place_with_the_team() {
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        assert!(!f.look(&done, 3));
        assert!(f.look(&with(&done, &[card("SITE-04", End::Open), card("videos-02", End::Open), card("VIDEOS-03", End::Open)]), 4));
        assert_eq!((links(&f), choices(&f)), (vec![("VIDEOS-01", "videos-02")], vec![("VIDEOS-01", "close")]));
        assert_eq!((f.links[0].members[0].agents[0].name.as_str(), f.links[0].level.as_str(), f.links[0].key.as_str()), ("writer", "standard", "f:videos-02"));
        // Then that one is finished, and asks in its turn.
        f.look(&[card("videos-02", End::Finished)], 5);
        assert_eq!(choices(&f), [("VIDEOS-01", "close"), ("videos-02", "ask")]);
        assert_eq!(f.rows[1].next, "videos-03");
        // The owner takes it back: nothing follows the first one any more.
        f.undo("VIDEOS-01", Some("garden"));
        assert!(f.links.is_empty());
    }

    #[test]
    fn without_the_same_letters_only_a_single_new_one_is_taken() {
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        f.look(&with(&done, &[card("SITE-1", End::Open), card("FILMS-1", End::Open)]), 3);
        assert_eq!((links(&f).len(), choices(&f)), (0, vec![("VIDEOS-01", "wait")]), "nobody can tell");
        // One of the two ends: the other one was already there, it is still not chosen.
        f.look(&with(&done, &[card("SITE-1", End::Open), card("FILMS-1", End::Finished)]), 4);
        assert!(links(&f).is_empty());
        f.look(&with(&done, &[card("SITE-1", End::Open), card("SOUND-1", End::Open)]), 5);
        assert_eq!(links(&f), [("VIDEOS-01", "SOUND-1")]);
    }

    #[test]
    fn what_was_known_finished_or_elsewhere_is_never_the_next_one() {
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        f.rows[0].known.push("videos-05".into());
        let known = Card { members: with_team(&["Gemini"]), ..card("VIDEOS-05", End::Open) };
        let other = Card { project: Some("other".into()), ..card("VIDEOS-02", End::Open) };
        let nowhere = Card { project: None, ..card("VIDEOS-03", End::Open) };
        f.look(&with(&done, &[known, card("VIDEOS-06", End::Finished), card("VIDEOS-07", End::Cancelled), card("VIDEOS-08", End::Unsure), other, nowhere]), 3);
        assert!(links(&f).is_empty());
        assert_eq!(f.rows[0].next, "VIDEOS-09", "a number that is used is not given again");
    }

    #[test]
    fn a_team_is_its_ais_and_their_jobs_whatever_the_order() {
        let same = |a: &[&str], b: &[&str]| same_team(&with_team(a), &with_team(b));
        assert!(same(&["Claude: Engine, Window, Tests", "Codex"], &["codex", "CLAUDE: tests, engine, Window"]));
        assert!(same(&["Claude-1: Relecture détaillée", "Claude-2: Textes"], &["Claude Code 2: relecture-detaillee", "Claude 1: agent textes"]));
        assert!(same(&["Claude Engine"], &["Claude: engine"]) && same(&["Writer", "Editor"], &["editor", "writer"]));
        for (a, b) in [
            (&["Claude: engine"][..], &["Claude: engine, tests"][..]), (&["Claude: engine"], &["Codex: engine"]), (&["Claude"], &["Claude", "Codex"]), (&["Claude", "Claude-2"], &["Claude"]),
            (&["Claude: engine", "Codex: tests"], &["Claude: tests", "Codex: engine"]), (&["Claude Engine"], &["Claude Writer"]), (&[], &["Claude"]), (&[], &[]),
        ] {
            assert!(!same(a, b) && !same(b, a), "{a:?} {b:?}");
        }
        // A role is a job too; who leads is not one.
        let role = |r: &str, lead| vec![Mate { name: "Claude".into(), role: r.into(), lead, ..Mate::default() }];
        assert!(same_team(&role("Engine", true), &with_team(&["Claude: engine"])) && same_team(&role("Engine", true), &role("engine", false)) && !same_team(&role("Engine", true), &role("Tests", true)));
    }

    #[test]
    fn the_jobs_of_a_team_without_the_one_who_leads() {
        let jobs = |list: &[&str]| jobs_of(&with_team(list)).into_iter().map(|w| w.join("/")).collect::<Vec<_>>().join(" ");
        assert_eq!(jobs(&["Claude (Engine)", "Claude (Détails de la fenêtre)", "Claude (Orchestrator)", "Codex"]), "details-de-la-fenetre engine");
        assert_eq!(jobs(&["Claude: Code Reviewer, Tests, Lead", "Claude Code 2"]), "code-reviewer tests");
        let m = Mate { name: "Claude (Engine)".into(), role: "Rust".into(), ..Mate::default() };
        assert_eq!(jobs_of(&[m]), [["engine", "rust"]], "two ways to call the same one");
        assert_eq!(jobs(&[]), "");
    }

    #[test]
    fn two_missions_at_work_on_the_same_thing_are_one_card() {
        let open = |id: &str| card(id, End::Open);
        let team = |id: &str, t: &[&str]| Card { members: with_team(t), ..open(id) };
        assert_eq!(pairs(&[open("VIDEOS-02"), open("videos-01"), open("SITE-09")]), of(&[("videos-01", "VIDEOS-02")]));
        // Each goes to the closest one: three in a row, and two whose next one is the same.
        assert_eq!(pairs(&[open("A-24"), open("A-25"), open("A-26")]), of(&[("A-24", "A-25"), ("A-25", "A-26")]));
        assert_eq!(pairs(&[team("A-24", &["Claude"]), team("A-25", &["Codex"]), team("A-26", &["Claude"]), team("A-27", &["Codex"])]), of(&[("A-24", "A-26"), ("A-25", "A-27")]));
        // The parts of one mission are at work side by side; each goes on with the part that has its letter.
        assert_eq!(pairs(&[open("HUB-4 A"), open("HUB-4 B")]), of(&[]));
        assert_eq!(pairs(&[open("HUB-4 A"), open("HUB-4 B"), open("HUB-5 B"), open("HUB-5 A")]), of(&[("HUB-4 A", "HUB-5 A"), ("HUB-4 B", "HUB-5 B")]));
        assert_eq!(pairs(&[open("HUB-4 A"), open("HUB-4 B"), open("HUB-5")]), of(&[("HUB-4 A", "HUB-5"), ("HUB-4 B", "HUB-5")]));
        // Another team, another project, no number, nobody named, or not open: two cards.
        let no = [
            team("VIDEOS-02", &["Claude"]), Card { project: Some("sea".into()), ..open("VIDEOS-02") }, Card { project: None, ..open("VIDEOS-02") }, open("VIDEOS"), open("VIDEOS-2027"),
            card("VIDEOS-02", End::Finished), card("VIDEOS-02", End::Cancelled), card("VIDEOS-02", End::Unsure),
        ];
        for c in no {
            assert!(continued(&[open("VIDEOS-01"), c.clone()]).is_empty(), "{c:?}");
        }
        assert!(continued(&[team("VIDEOS-01", &[]), team("VIDEOS-02", &[])]).is_empty());
        assert!(continued(&[card("VIDEOS-01", End::Finished), open("VIDEOS-02")]).is_empty(), "over: the other rule");
    }

    /// Of a project that is none of the settings, with the name its documents give to it.
    fn of_no_one(id: &str, end: End, named: &str) -> Card {
        Card { project: None, project_path: String::new(), named: named.into(), ..card(id, end) }
    }

    #[test]
    fn two_projects_nobody_knows_are_one_only_when_they_have_the_same_name() {
        for (a, b, one) in [("North", " north ", true), ("Été", "ete", true), ("North", "South", false), ("", "", false), ("North", "", false), ("", "North", false)] {
            let at = |end| [of_no_one("HUB-1", end, a), of_no_one("HUB-2", End::Open, b)];
            assert_eq!(pairs(&at(End::Open)), if one { of(&[("HUB-1", "HUB-2")]) } else { of(&[]) }, "{a} {b}");
            let mut f = Follow::default();
            f.look(&at(End::Open), 1);
            f.look(&at(End::Finished), 2);
            assert_eq!((choices(&f), links(&f).len()), (vec![("HUB-1", if one { "close" } else { "ask" })], usize::from(one)), "{a} {b}");
            // Taken back by its owner, it stays so.
            f.rows[0].take_back(&at(End::Finished), &f.links.clone());
            f.rows[0].choice = "ask".into();
            f.undo("HUB-1", None);
            f.look(&at(End::Finished), 3);
            assert_eq!(choices(&f), [("HUB-1", "ask")], "{a} {b}");
        }
        // A name is not a project of the settings.
        assert!(continued(&[card("HUB-1", End::Open), of_no_one("HUB-2", End::Open, "garden")]).is_empty());
        // Its documents are gone: what was kept of it tells.
        let mut f = Follow::default();
        f.look(&[of_no_one("HUB-1", End::Open, "North")], 1);
        f.look(&[of_no_one("HUB-1", End::Finished, "North")], 2);
        f.look(&[of_no_one("HUB-2", End::Open, "North")], 3);
        assert_eq!(links(&f), [("HUB-1", "HUB-2")]);
    }

    #[test]
    fn one_that_is_only_planned_has_its_card_until_the_one_before_is_over() {
        let planned = |id: &str| Card { begun: false, ..card(id, End::Open) };
        let at = |end| [card("AB-1", end), planned("AB-2"), planned("AB-3")];
        assert_eq!(pairs(&at(End::Open)), of(&[]));
        assert_eq!(pairs(&[planned("AB-1"), card("AB-2", End::Open)]), of(&[]));
        assert_eq!(pairs(&[card("AB-1", End::Open), planned("AB-2"), card("AB-3", End::Open)]), of(&[("AB-1", "AB-3")]));
        let mut f = Follow::default();
        f.look(&at(End::Open), 1);
        f.look(&at(End::Finished), 2);
        assert_eq!((choices(&f), links(&f)), (vec![("AB-1", "close")], vec![("AB-1", "AB-2")]), "then it takes the place, planned or not");
    }

    #[test]
    fn a_line_is_one_project_the_same_letters_and_one_team() {
        let team = |id: &str, t: &[&str]| Card { members: with_team(t), ..card(id, End::Open) };
        let one = line_of(&team("AB-1", &["Claude: engine", "Codex"])).unwrap();
        for same in [team("ab-7", &["Codex", "claude: Engine"]), Card { begun: false, ..team("AB-2", &["Claude (Engine)", "Codex"]) }] {
            assert_eq!(line_of(&same).as_deref(), Some(&*one), "{same:?}");
        }
        for other in [team("AB-2", &["Claude: engine"]), team("AB-2", &["Claude: engine", "Gemini"]), team("AC-2", &["Claude: engine", "Codex"]), Card { project: Some("sea".into()), ..team("AB-2", &["Claude: engine", "Codex"]) }] {
            assert!(line_of(&other).is_some_and(|l| l != one), "{other:?}");
        }
        for none in [team("AB-1", &[]), team("redesign", &["Claude"]), of_no_one("AB-1", End::Open, " ")] {
            assert_eq!(line_of(&none), None, "{none:?}");
        }
        assert_eq!(line_of(&of_no_one("AB-1", End::Open, "North")), line_of(&of_no_one("AB-2", End::Open, "north")));
    }

    #[test]
    fn finished_while_the_next_one_is_at_work_it_asks_nothing() {
        let mut f = Follow::default();
        f.look(&[card("VIDEOS-01", End::Open), card("VIDEOS-02", End::Open)], 1);
        let now = [card("VIDEOS-01", End::Finished), card("VIDEOS-02", End::Open)];
        assert!(f.look(&now, 2));
        assert_eq!((choices(&f), links(&f)), (vec![("VIDEOS-01", "close")], vec![("VIDEOS-01", "VIDEOS-02")]));
        assert!(!f.look(&now, 3), "once");
        // Another team: the question, as before.
        let other = Card { members: with_team(&["Gemini"]), ..card("VIDEOS-02", End::Open) };
        let mut f = Follow::default();
        f.look(&[card("VIDEOS-01", End::Open), other.clone()], 1);
        f.look(&[card("VIDEOS-01", End::Finished), other.clone()], 2);
        assert_eq!((choices(&f), links(&f).len()), (vec![("VIDEOS-01", "ask")], 0));
        // Its documents say the team later: nothing is left to ask.
        f.look(&now, 3);
        assert_eq!((choices(&f), links(&f)), (vec![("VIDEOS-01", "close")], vec![("VIDEOS-01", "VIDEOS-02")]));
        // The same for an owner who waits and who had seen it already; one of another team is still not the next one.
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        f.rows[0].known = vec!["VIDEOS-01".into(), "VIDEOS-02".into(), "VIDEOS-03".into()];
        f.look(&with(&done, &[other.clone()]), 3);
        assert_eq!(choices(&f), [("VIDEOS-01", "wait")]);
        f.look(&with(&done, &[other, card("VIDEOS-03", End::Open)]), 4);
        assert_eq!((choices(&f), links(&f)), (vec![("VIDEOS-01", "close")], vec![("VIDEOS-01", "VIDEOS-03")]));
    }

    #[test]
    fn two_missions_before_the_same_one_are_both_filed_and_it_follows_the_closest() {
        let at = |a, b| [card("VIDEOS-01", a), card("VIDEOS-02", b), card("VIDEOS-03", End::Open)];
        for first in [(End::Finished, End::Open), (End::Open, End::Finished)] {
            let mut f = Follow::default();
            f.look(&at(End::Open, End::Open), 1);
            f.look(&at(first.0, first.1), 2);
            f.look(&at(End::Finished, End::Finished), 3);
            assert!(f.rows.iter().all(|r| r.choice == "close") && f.rows.len() == 2);
            assert_eq!(f.links.iter().find(|l| l.id == "VIDEOS-03").unwrap().after, "VIDEOS-02");
        }
    }

    #[test]
    fn taken_back_by_its_owner_it_is_not_handed_over_again() {
        let mut f = Follow::default();
        f.look(&[card("VIDEOS-01", End::Open), card("VIDEOS-02", End::Open)], 1);
        let now = [card("VIDEOS-01", End::Finished), card("VIDEOS-02", End::Open)];
        f.look(&now, 2);
        // As `Coord::settle` does.
        let mut r = f.rows[0].clone();
        r.take_back(&now, &f.links);
        r.choice = "ask".into();
        f.undo("VIDEOS-01", Some("garden"));
        f.rows = vec![r];
        assert_eq!(f.rows[0].apart[0], "VIDEOS-02");
        let mut f: Follow = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        f.look(&now, 3);
        assert_eq!((choices(&f), links(&f).len()), (vec![("VIDEOS-01", "ask")], 0));
        // One that comes later takes the place.
        f.look(&with(&now, &[card("VIDEOS-03", End::Open)]), 4);
        assert_eq!((choices(&f), links(&f)), (vec![("VIDEOS-01", "close")], vec![("VIDEOS-01", "VIDEOS-03")]));
        assert!(f.rows[0].apart.is_empty());
    }

    #[test]
    fn two_that_wait_each_get_their_own() {
        let (mut f, done) = waiting(&["VIDEOS-01", "SITE-04"]);
        f.look(&with(&done, &[card("SITE-05", End::Open)]), 3);
        assert_eq!(links(&f), [("SITE-04", "SITE-05")]);
        assert_eq!(choices(&f), [("VIDEOS-01", "wait"), ("SITE-04", "close")]);
        // With no project, only the letters can tell.
        let (mut f, mut done) = waiting(&["VIDEOS-01"]);
        done[0].project = None;
        f.rows[0].project = None;
        let free = |id: &str| Card { project: None, ..card(id, End::Open) };
        f.look(&with(&done, &[free("SITE-1")]), 3);
        assert!(links(&f).is_empty());
        f.look(&with(&done, &[free("VIDEOS-02")]), 4);
        assert_eq!(links(&f), [("VIDEOS-01", "VIDEOS-02")]);
    }

    #[test]
    fn a_choice_follows_documents_that_are_moved_and_outlives_those_that_are_deleted() {
        let (mut f, done) = waiting(&["VIDEOS-01"]);
        f.look(&[], 3);
        assert_eq!(choices(&f), [("VIDEOS-01", "wait")]);
        let moved = Card { key: "f:archive".into(), ..done[0].clone() };
        f.look(&[moved], 4);
        assert_eq!((f.rows.len(), f.rows[0].key.as_str(), f.rows[0].choice.as_str()), (1, "f:archive", "wait"));
        // A tile prepared here, then its documents: seen open all along.
        let mut f = Follow::default();
        f.look(&[Card { key: "c:1".into(), ..card("atlas-001", End::Open) }], 1);
        f.look(&[card("atlas-001", End::Finished)], 2);
        assert_eq!(choices(&f), [("atlas-001", "ask")]);
    }

    #[test]
    fn the_file_stays_small_and_an_odd_one_is_cleaned() {
        let mut f = Follow::default();
        let many: Vec<Card> = (0..900).map(|i| card(&format!("A{i}-1"), End::Open)).collect();
        f.look(&many, 1);
        assert_eq!(f.open.len(), MAX_OPEN);
        let long = |c: &Card| Card { end: End::Finished, members: vec![Mate { name: "x".repeat(60), agents: vec![Helper { name: "y".repeat(60), about: "z".repeat(160) }; 40], ..Mate::default() }; 12], ..c.clone() };
        f.look(&many.iter().map(long).collect::<Vec<_>>(), 2);
        assert_eq!(f.rows.len(), MAX_ROWS);
        assert!(serde_json::to_string(&f).unwrap().len() < 1 << 20);
        let odd: Follow = serde_json::from_str(r#"{"rows":[{"key":"f:1","id":"A-1","choice":"now"},{"key":"","id":"A-1","choice":"ask"},{"key":"f:2","id":"A-2","choice":"wait"}],"links":[{"key":"f:1"}],"more":1}"#).unwrap();
        assert_eq!((choices(&odd.clone().bounded()), odd.bounded().links.len()), (vec![("A-2", "wait")], 0));
    }
}
