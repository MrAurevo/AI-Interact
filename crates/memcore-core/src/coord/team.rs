//! The conversations that work as one team, pure part: from the cards the apps keep of them, where each one names the one that started it,
//! then from the folders they are in. Also which of them is the one behind a card of the page. Nothing is read of what was said.
use super::agents::words;
use crate::talks::{is_session_id, Ai};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

const HOUR_MS: i64 = 3_600_000;
/// A team that did nothing for longer is not offered, and a conversation is not either.
pub const DAY_MS: i64 = 24 * HOUR_MS;
/// Conversations side by side are a team while both are in use.
pub const SIDE_MS: i64 = 6 * HOUR_MS;
/// One that led a team is still the one of its mission for that long.
pub const WEEK_MS: i64 = 7 * DAY_MS;
/// The longest name of a member.
pub const MAX_NAME: usize = 40;

/// What an app keeps of one conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub ai: Ai,
    /// What the cards of the others call it.
    pub id: String,
    /// The identifier of its transcript.
    pub talk: Option<String>,
    /// The `id` of the one that started it.
    pub parent: Option<String>,
    /// As the app wrote it: to be cleaned before it is shown.
    pub name: Option<String>,
    pub cwd: String,
    /// 0 when the card does not say it.
    pub last_ms: i64,
    pub archived: bool,
    /// Taken out of its team.
    pub detached: bool,
}

/// A file where the Claude app keeps one of its conversations. `None` for anything else: the app does not document these files, and some of
/// them are lists.
pub fn claude_card(text: &str) -> Option<Card> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    Some(Card {
        ai: Ai::Claude,
        id: text_of(&v["sessionId"])?,
        talk: text_of(&v["cliSessionId"]).filter(|t| is_session_id(t)),
        parent: text_of(&v["spawnedFrom"]["sessionId"]),
        name: text_of(&v["title"]),
        cwd: text_of(&v["cwd"]).unwrap_or_default(),
        last_ms: v["lastActivityAt"].as_f64().map_or(0, |ms| ms as i64),
        archived: v["isArchived"] == true,
        detached: v["lineageDetached"] == true,
    })
}

/// The first line of a Codex thread. Its name is the one Codex gave to the agent, or its role. `None` for anything else, and for the helpers
/// Codex starts by itself beside a thread (to review a command, to sum up): they are not at work on the mission.
pub fn codex_card(line: &[u8]) -> Option<Card> {
    let v: Value = serde_json::from_slice(line).ok()?;
    let p = v.get("payload").filter(|_| v["type"] == "session_meta")?;
    let spawn = &p["source"]["subagent"]["thread_spawn"];
    if p["source"].get("subagent").is_some() && !spawn.is_object() {
        return None;
    }
    let either = |key: &str| text_of(&p[key]).or_else(|| text_of(&spawn[key]));
    let id = text_of(&p["id"]).filter(|i| is_session_id(i))?;
    Some(Card {
        ai: Ai::Codex,
        talk: Some(id.clone()),
        id,
        parent: either("parent_thread_id"),
        name: either("agent_nickname").or_else(|| either("agent_role")),
        cwd: text_of(&p["cwd"]).unwrap_or_default(),
        last_ms: 0,
        archived: false,
        detached: false,
    })
}

fn text_of(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// One team. Every number is a place in the cards that were given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// The one that started the others.
    pub lead: usize,
    /// Each one comes after the one that started it.
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member {
    pub card: usize,
    /// 1: started by the lead itself.
    pub level: usize,
}

/// Where the card of each conversation is. In two accounts: the one used last.
fn latest(cards: &[Card]) -> HashMap<&str, usize> {
    let mut by_id: HashMap<&str, usize> = HashMap::new();
    for (i, c) in cards.iter().enumerate() {
        let at = by_id.entry(&c.id).or_insert(i);
        if c.last_ms > cards[*at].last_ms {
            *at = i;
        }
    }
    by_id
}

/// The teams in these cards, in the order of their leads. A team of several levels is one team. An archived conversation is in none of them, and
/// the ones it had started go to the one above. A detached one leaves with the ones it had started. A conversation alone is no team, and
/// neither are some that would have started each other. The same conversation twice, in two accounts: the one used last counts.
pub fn families(cards: &[Card]) -> Vec<Family> {
    let by_id = latest(cards);
    let parent = |i: usize| {
        let named = cards[i].parent.as_deref().filter(|p| !cards[i].detached && *p != cards[i].id)?;
        by_id.get(named).copied()
    };
    // The first one above that is not archived. Never more turns than there are cards: some may name each other.
    let above = |i: usize| std::iter::successors(parent(i), |p| parent(*p)).take(cards.len()).find(|p| !cards[*p].archived);

    let (mut tops, mut started) = (Vec::new(), vec![Vec::new(); cards.len()]);
    for i in (0..cards.len()).filter(|i| by_id[cards[*i].id.as_str()] == *i && !cards[*i].archived) {
        match above(i) {
            Some(p) => started[p].push(i),
            None => tops.push(i),
        }
    }
    // From the top only: the ones that go round in a circle are never reached.
    let team = |lead: usize| {
        let mut members = Vec::new();
        let mut next = vec![(lead, 0)];
        while let Some((card, level)) = next.pop() {
            if level > 0 {
                members.push(Member { card, level });
            }
            next.extend(started[card].iter().rev().map(|c| (*c, level + 1)));
        }
        Family { lead, members }
    };
    tops.into_iter().map(team).filter(|f| !f.members.is_empty()).collect()
}

/// What makes them a team.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// One started the others.
    Family,
    /// One conversation, and the agents at work inside it.
    Agents,
    /// Opened by hand in the same project, with one AI or several.
    #[default]
    Project,
}

/// Where a conversation works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At {
    /// To keep out: it is in no team at all.
    Out,
    /// In no project: the folder of the user, a temporary one.
    Nowhere,
    Home(String),
}

/// One team. Every number is a place in the cards that were given; the agents of a conversation have no card, and are not in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub how: How,
    pub lead: usize,
    pub members: Vec<usize>,
}

/// The teams in these cards, and no conversation in two of them. First the families, whatever their age: the caller leaves out those that are
/// over. Then what was in use lately and belongs to none of them: with others in the same project, they are a team; alone there, with the
/// agents it has at work (`helped`). Where a family is at work, there is no second team. `at` is only asked for those that may count.
pub fn teams(cards: &[Card], now: i64, at: &dyn Fn(usize) -> At, helped: &dyn Fn(usize) -> bool) -> Vec<Found> {
    let since = |i: usize, ms: i64| now - cards[i].last_ms < ms;
    let (mut out, mut taken, mut busy) = (Vec::new(), HashSet::new(), HashSet::new());
    for f in families(cards) {
        let home = at(f.lead);
        let (members, hidden): (Vec<usize>, Vec<usize>) = f.members.iter().map(|m| m.card).partition(|m| home != At::Out && at(*m) != At::Out);
        taken.extend(hidden);
        if home == At::Out || members.is_empty() {
            continue;
        }
        taken.extend(members.iter().copied().chain([f.lead]));
        if let (At::Home(h), true) = (home, members.iter().chain([&f.lead]).any(|i| since(*i, DAY_MS))) {
            busy.insert(h);
        }
        out.push(Found { how: How::Family, lead: f.lead, members });
    }
    let by_id = latest(cards);
    let mut side: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for i in (0..cards.len()).filter(|i| by_id[cards[*i].id.as_str()] == *i && !cards[*i].archived && !taken.contains(i) && since(*i, SIDE_MS)) {
        if let At::Home(h) = at(i) {
            side.entry(h).or_default().push(i);
        }
    }
    for (_, mut all) in side.into_iter().filter(|(h, _)| !busy.contains(h)) {
        let lead = all.remove(lead_of(&all.iter().map(|i| (cards[*i].name.as_deref(), cards[*i].last_ms)).collect::<Vec<_>>()));
        let how = if all.is_empty() { How::Agents } else { How::Project };
        if how == How::Project || helped(lead) {
            out.push(Found { how, lead, members: all });
        }
    }
    out
}

/// Who leads among some that were opened side by side: the one whose name says it, else the one used last. The first of two that are equal.
fn lead_of(all: &[(Option<&str>, i64)]) -> usize {
    (0..all.len()).max_by_key(|i| (all[*i].0.is_some_and(says_lead), all[*i].1, Reverse(*i))).unwrap_or(0)
}

/// `Orchestrator`, `Lead · app`, `Pilote`. Not `misleading`.
pub fn says_lead(name: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("orchestrat") || name.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "lead" | "leader" | "pilote"))
}

/// What a card of the page says of itself, to find the conversation of the one who leads its mission.
#[derive(Debug, Clone, Default)]
pub struct Sought {
    /// Its project, as in `At::Home`.
    pub home: Option<String>,
    /// The names its project goes by.
    pub names: Vec<String>,
    /// For each AI of its team, the jobs that tell it from the others (`next::jobs_of`).
    pub jobs: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// It leads a team, and something says so.
    Lead,
    Alone,
    /// Another one leads it.
    Mate,
}

/// A conversation that may be the one of a card.
#[derive(Debug, Clone)]
pub struct Maybe {
    pub home: Option<String>,
    /// Its folder is a project of the settings.
    pub known: bool,
    pub rank: Rank,
    /// For one that leads, when its team was last at work.
    pub last_ms: i64,
    /// The words of its name, then those of each name of its team.
    names: Vec<Vec<String>>,
}
impl Maybe {
    pub fn new(home: Option<String>, rank: Rank, last_ms: i64, name: &str, team: &[&str]) -> Maybe {
        Maybe { home, known: false, rank, last_ms, names: [name].iter().chain(team).map(|n| words(n)).collect() }
    }
}

/// The conversations of a card. Every number is a place in those that were given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Likely {
    /// The one to open without asking.
    pub sure: Option<usize>,
    /// Those that have something in common with the card, the most likely first. The sure one is among them.
    pub near: Vec<usize>,
    /// The others in use, the latest first.
    pub far: Vec<usize>,
}

/// How many of these jobs the names of a team say. One name stands for one job.
fn hits(jobs: &[Vec<String>], names: &[Vec<String>]) -> usize {
    let has = |job: &String, name: &Vec<String>| job.split('-').all(|w| name.iter().any(|n| n == w));
    let known = jobs.iter().filter(|j| j.iter().any(|job| names.iter().any(|n| has(job, n)))).count();
    known.min(names.iter().filter(|n| jobs.iter().flatten().any(|job| has(job, n))).count())
}

/// The conversation behind a card. In this order: the only one that leads a team in its project; the one whose name says the project, or whose
/// team has the jobs of the card, two at least and far more than any other; the only one in use in the project. When the folder says one
/// and the jobs clearly say another, it is not sure, and the user picks. Nor is a name enough for one that leads in another project of the
/// settings: many projects are called by a word that is in other titles.
pub fn talk_of(s: &Sought, all: &[&Maybe], now: i64) -> Likely {
    let since = |i: usize, ms: i64| now - all[i].last_ms < ms;
    let at_home = |i: usize| s.home.is_some() && all[i].home == s.home;
    let projects: Vec<Vec<String>> = s.names.iter().map(|n| words(n)).filter(|w| w.concat().chars().count() > 2).collect();
    let named: Vec<bool> = all.iter().map(|m| projects.iter().any(|p| m.names[0].windows(p.len()).any(|w| w == &p[..]))).collect();
    let hits: Vec<usize> = all.iter().map(|m| if m.rank == Rank::Lead { hits(&s.jobs, &m.names) } else { 0 }).collect();

    let lead = |span: i64| {
        let mut pool: Vec<usize> = (0..all.len()).filter(|i| all[*i].rank == Rank::Lead && since(*i, span)).collect();
        pool.sort_by_key(|i| Reverse(hits[*i]));
        let only = |is: &dyn Fn(usize) -> bool| {
            let mut found = pool.iter().copied().filter(|i| is(*i));
            found.next().filter(|_| found.next().is_none())
        };
        let second = pool.get(1).map_or(0, |i| hits[*i]);
        let told = pool.first().copied().filter(|i| hits[*i] >= 2 && hits[*i] >= 2 * second && hits[*i] >= second + 2);
        let said = only(&at_home).or_else(|| only(&|i| named[i] && (at_home(i) || !all[i].known)));
        if said.is_some() && told.is_some() && said != told { None } else { said.or(told) }
    };
    let alone = || {
        let mut there = (0..all.len()).filter(|i| at_home(*i) && since(*i, DAY_MS));
        there.next().filter(|i| there.next().is_none() && all[*i].rank == Rank::Alone)
    };
    let sure = lead(DAY_MS).or_else(alone).or_else(|| lead(WEEK_MS));

    let score = |i: usize| {
        let (rank, home) = (all[i].rank, at_home(i));
        let place = match rank {
            Rank::Lead => 3,
            Rank::Alone => 2,
            Rank::Mate => 1,
        };
        let name = match rank {
            Rank::Lead => 3,
            Rank::Alone => 1,
            Rank::Mate => 0,
        };
        hits[i] + if home { place } else { 0 } + if named[i] { name } else { 0 }
    };
    // By the hour: the order does not move each time one of them says something.
    let order = |i: &usize| (Reverse(score(*i)), Reverse(all[*i].last_ms / HOUR_MS), all[*i].names[0].join(" "), *i);
    let mut near: Vec<usize> = (0..all.len()).filter(|i| score(*i) > 0 && since(*i, if all[*i].rank == Rank::Lead { WEEK_MS } else { DAY_MS })).collect();
    let mut far: Vec<usize> = (0..all.len()).filter(|i| score(*i) == 0 && all[*i].rank != Rank::Mate && since(*i, DAY_MS)).collect();
    near.sort_by_cached_key(order);
    far.sort_by_cached_key(order);
    Likely { sure, near, far }
}

/// An agent at work inside a conversation with Claude.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub finished: bool,
}

/// What Claude notes of one. `None` for the one that only reads a page of the web for it: that is a tool, not a mate.
pub fn claude_agent(text: &str) -> Option<Agent> {
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let (kind, about) = (text_of(&v["agentType"]).unwrap_or_default(), text_of(&v["description"]));
    if kind == "web-fetch" {
        return None;
    }
    // The kinds that come with Claude say nothing of the work; older versions do not tell which those are.
    let plain = v["isBuiltIn"] == true || ["", "general-purpose", "explore", "plan", "claude", "fork", "worker"].contains(&kind.to_lowercase().as_str());
    let name = if plain { about.unwrap_or(kind) } else { kind };
    (!name.is_empty()).then(|| Agent { name: short(&name), finished: v["finished"] == true })
}

/// On one line, and no longer than a name.
pub fn short(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() <= MAX_NAME {
        return name;
    }
    format!("{}…", name.chars().take(MAX_NAME - 1).collect::<String>().trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const UID: &str = "0a1b2c3d-0000-4000-8000-00000000000";

    /// `"dev<lead"`: `dev`, started by `lead`. `!` archived, `/` detached.
    fn card(said: &str) -> Card {
        let (name, parent) = said.split_once('<').map_or((said, None), |(n, p)| (n, Some(p.to_string())));
        let id = name.trim_end_matches(['!', '/']).to_string();
        Card { ai: Ai::Claude, talk: None, parent, name: None, cwd: String::new(), last_ms: 1, archived: name.contains('!'), detached: name.contains('/'), id }
    }
    /// `"lead: dev1 test2"`: each member with its level.
    fn kin(said: &[&str]) -> Vec<String> {
        let cards: Vec<Card> = said.iter().map(|s| card(s)).collect();
        let short = |f: Family| format!("{}:{}", cards[f.lead].id, f.members.iter().map(|m| format!(" {}{}", cards[m.card].id, m.level)).collect::<String>());
        families(&cards).into_iter().map(short).collect()
    }

    #[test]
    fn the_one_that_started_the_others_leads() {
        assert_eq!(kin(&["lead", "dev<lead", "qa<lead"]), ["lead: dev1 qa1"]);
        assert_eq!(kin(&["qa<lead", "lead", "dev<lead"]), ["lead: qa1 dev1"], "whatever the order of the cards");
        assert_eq!(kin(&["one", "a<one", "two", "b<two", "alone"]), ["one: a1", "two: b1"]);
        assert_eq!(kin(&["alone", "other"]), Vec::<String>::new());
        assert!(families(&[]).is_empty());
    }

    #[test]
    fn several_levels_are_one_team() {
        assert_eq!(kin(&["lead", "dev<lead", "qa<lead", "ui<dev", "css<ui"]), ["lead: dev1 ui2 css3 qa1"]);
        // The card of the first one is gone: the next one leads what is left.
        assert_eq!(kin(&["dev<gone", "ui<dev"]), ["dev: ui1"]);
        assert_eq!(kin(&["dev<gone", "ui<gone"]), Vec::<String>::new());
    }

    #[test]
    fn a_circle_has_no_end_and_no_lead() {
        assert_eq!(kin(&["a<b", "b<a", "c<a"]), Vec::<String>::new());
        assert_eq!(kin(&["a<b", "b<c", "c<a", "lead", "dev<lead"]), ["lead: dev1"]);
        assert_eq!(kin(&["a!<b", "b!<a", "c<a"]), Vec::<String>::new());
        assert_eq!(kin(&["lead<lead", "dev<lead"]), ["lead: dev1"], "a card that names itself is at the top");
    }

    #[test]
    fn an_archived_one_is_out_of_the_team() {
        assert_eq!(kin(&["lead", "dev<lead", "qa!<lead"]), ["lead: dev1"]);
        assert_eq!(kin(&["lead", "qa!<lead"]), Vec::<String>::new());
        assert_eq!(kin(&["lead", "dev!<lead", "ui<dev"]), ["lead: ui1"], "the one it had started is still at work for the lead");
        assert_eq!(kin(&["lead!", "dev<lead", "qa<lead"]), Vec::<String>::new(), "a team ends with its lead");
        assert_eq!(kin(&["lead!", "dev<lead", "ui<dev"]), ["dev: ui1"]);
    }

    #[test]
    fn a_detached_one_leaves_with_its_own() {
        assert_eq!(kin(&["lead", "dev<lead", "qa/<lead"]), ["lead: dev1"]);
        assert_eq!(kin(&["lead", "dev<lead", "qa/<lead", "bot<qa"]), ["lead: dev1", "qa: bot1"]);
        assert_eq!(kin(&["lead", "dev<lead", "qa!/<lead", "bot<qa"]), ["lead: dev1"]);
    }

    #[test]
    fn the_same_one_in_two_accounts_counts_once() {
        let mut cards: Vec<Card> = ["lead", "dev!<lead", "dev<lead", "qa<lead"].iter().map(|s| card(s)).collect();
        cards[2].last_ms = 9;
        let found = families(&cards);
        assert_eq!(found, [Family { lead: 0, members: vec![Member { card: 2, level: 1 }, Member { card: 3, level: 1 }] }]);
        cards[1].last_ms = 10;
        assert_eq!(families(&cards)[0].members, [Member { card: 3, level: 1 }], "archived since, in the other account");
    }

    #[test]
    fn a_long_chain_is_followed_to_its_end() {
        let said: Vec<String> = (0..3_000).map(|i| if i == 0 { "0".into() } else { format!("{i}<{}", i - 1) }).collect();
        let cards: Vec<Card> = said.iter().map(|s| card(s)).collect();
        let found = families(&cards);
        assert_eq!((found.len(), found[0].members.len(), found[0].members[2_998].level), (1, 2_999, 2_999));
    }

    /// `"Lead@atlas-2"`: a conversation of this name in this project, used 2 hours ago. `dev@atlas-1<Lead`: started by another one.
    /// `@out` is a place to keep out, `@` is no project. The result: `how lead: members`.
    fn found(said: &[&str], helped: &[&str]) -> Vec<String> {
        const NOW: i64 = 1_000 * HOUR_MS;
        let (mut cards, mut homes) = (Vec::new(), Vec::new());
        for s in said {
            let (head, parent) = s.split_once('<').map_or((*s, ""), |(h, p)| (h, p));
            let (name, rest) = head.split_once('@').unwrap();
            let (home, hours) = rest.rsplit_once('-').unwrap();
            let mut c = card(&format!("{name}{}{parent}", if parent.is_empty() { "" } else { "<" }));
            (c.last_ms, c.name) = (NOW - hours.parse::<i64>().unwrap() * HOUR_MS, Some(c.id.clone()));
            cards.push(c);
            homes.push(match home {
                "out" => At::Out,
                "" => At::Nowhere,
                h => At::Home(h.to_string()),
            });
        }
        let id = |i: &usize| cards[*i].id.clone();
        let got = teams(&cards, NOW, &|i| homes[i].clone(), &|i| helped.contains(&cards[i].id.as_str()));
        got.iter().map(|f| format!("{:?} {}: {}", f.how, id(&f.lead), f.members.iter().map(id).collect::<Vec<_>>().join(" "))).collect()
    }

    #[test]
    fn two_opened_by_hand_in_one_project_are_a_team() {
        assert_eq!(found(&["a@atlas-1", "b@atlas-2", "c@other-0"], &[]), ["Project a: b"]);
        assert_eq!(found(&["a@atlas-5", "b@atlas-2", "c@atlas-3"], &[]), ["Project b: a c"], "the one used last");
        assert_eq!(found(&["a@atlas-1", "b@atlas-6"], &[]), Vec::<String>::new(), "the other one is not in use");
        assert_eq!(found(&["a@-1", "b@-1", "c@out-1", "d@out-1"], &["a", "c"]), Vec::<String>::new());
        assert_eq!(found(&["a@atlas-1", "b!@atlas-1"], &[]), Vec::<String>::new(), "archived");
    }

    #[test]
    fn a_name_may_say_who_leads() {
        assert_eq!(found(&["a@atlas-0", "Orchestrator@atlas-3", "c@atlas-1"], &[]), ["Project Orchestrator: a c"]);
        for yes in ["Orchestrateur", "the orchestration", "LEAD · app", "team-lead", "Pilote", "Leader 2"] {
            assert!(says_lead(yes), "{yes}");
        }
        for no in ["", "misleading title", "copilotes", "plead", "Atlas"] {
            assert!(!says_lead(no), "{no}");
        }
        assert_eq!(lead_of(&[(Some("Lead"), 1), (None, 9), (Some("Lead"), 5)]), 2);
    }

    #[test]
    fn one_alone_with_agents_at_work() {
        assert_eq!(found(&["a@atlas-1", "b@other-1"], &["a"]), ["Agents a: "]);
        assert_eq!(found(&["a@atlas-7"], &["a"]), Vec::<String>::new());
        // Not alone: the two of them are the team, and it is in that one only.
        assert_eq!(found(&["a@atlas-1", "b@atlas-2"], &["a", "b"]), ["Project a: b"]);
    }

    #[test]
    fn a_family_comes_first_and_has_its_project_for_itself() {
        let family = ["lead@atlas-1", "dev@atlas-30<lead"];
        assert_eq!(found(&family, &["lead"]), ["Family lead: dev"]);
        assert_eq!(found(&[family[0], family[1], "x@atlas-1", "y@atlas-1", "p@other-1", "q@other-1"], &["x"]), ["Family lead: dev", "Project p: q"]);
        // One that is over keeps nobody from being a team.
        assert_eq!(found(&["lead@atlas-50", "dev@atlas-30<lead", "x@atlas-1", "y@atlas-1"], &[]), ["Family lead: dev", "Project x: y"]);
    }

    #[test]
    fn those_an_archived_lead_leaves_behind_are_still_a_team() {
        assert_eq!(found(&["lead!@atlas-0", "dev@atlas-1<lead", "qa@atlas-2<lead"], &[]), ["Project dev: qa"]);
        assert_eq!(found(&["lead!@atlas-0", "dev@atlas-1<lead", "qa@other-2<lead"], &[]), Vec::<String>::new(), "each in its own project");
        assert_eq!(found(&["lead!@atlas-0", "dev@atlas-1<lead", "qa@atlas-9<lead"], &[]), Vec::<String>::new());
        assert_eq!(found(&["lead!@atlas-0", "dev@atlas-1<lead", "qa@atlas-2<lead", "ui@atlas-2<dev"], &[]), ["Family dev: ui"]);
    }

    #[test]
    fn what_is_kept_out_is_in_no_team() {
        assert_eq!(found(&["lead@out-1", "dev@atlas-1<lead", "qa@atlas-1<lead"], &[]), Vec::<String>::new(), "nobody says who started them");
        assert_eq!(found(&["lead@atlas-1", "dev@out-1<lead", "qa@atlas-1<lead"], &[]), ["Family lead: qa"]);
        assert_eq!(found(&["lead@atlas-1", "dev@out-1<lead"], &["lead"]), ["Agents lead: "]);
        assert_eq!(found(&["lead@-1", "dev@atlas-1<lead"], &[]), ["Family lead: dev"], "started from the folder of the user");
    }

    #[test]
    fn the_same_one_in_two_accounts_is_no_team() {
        let mut two = vec![card("a"), card("a")];
        two[1].last_ms = 2;
        assert!(teams(&two, 10, &|_| At::Home("atlas".into()), &|_| false).is_empty());
    }

    /// `"Lead Atlas@atlas-2: Code, Tests"`: it leads these two in this project, last at work 2 hours ago. Without `:` it is alone, and
    /// `+` in front of its name: another one leads it. `=` in front of its folder: a project of the settings. The card is the one of the
    /// project `atlas`, called `Atlas`. The result: the sure one, those that have something in common with the card, the others.
    fn behind(jobs: &[&str], said: &[&str]) -> String {
        const NOW: i64 = 1_000 * HOUR_MS;
        let one = |s: &&str| {
            let (head, team) = s.split_once(':').map_or((*s, None), |(h, t)| (h, Some(t)));
            let (name, rest) = head.split_once('@').unwrap();
            let (home, hours) = rest.rsplit_once('-').unwrap();
            let rank = if name.starts_with('+') { Rank::Mate } else if team.is_some() { Rank::Lead } else { Rank::Alone };
            let team: Vec<&str> = team.into_iter().flat_map(|t| t.split(',')).collect();
            let (known, home) = home.strip_prefix('=').map_or((false, home), |h| (true, h));
            Maybe { known, ..Maybe::new(Some(home.to_string()).filter(|h| !h.is_empty()), rank, NOW - hours.parse::<i64>().unwrap() * HOUR_MS, name, &team) }
        };
        let all: Vec<Maybe> = said.iter().map(one).collect();
        let s = Sought { home: Some("atlas".into()), names: vec!["Atlas".into()], jobs: jobs.iter().map(|j| vec![j.to_string()]).collect() };
        let got = talk_of(&s, &all.iter().collect::<Vec<_>>(), NOW);
        let name = |i: &usize| said[*i].split('@').next().unwrap();
        let list = |v: &[usize]| v.iter().map(name).collect::<Vec<_>>().join(" ");
        format!("{} | {} | {}", got.sure.as_ref().map_or("?", name), list(&got.near), list(&got.far))
    }
    const SIX: [&str; 6] = ["engine", "texts", "window", "review", "trials", "delivery"];

    #[test]
    fn the_team_with_the_jobs_of_the_card_has_its_conversation() {
        // The folder is not the one of the project, and only one team has nearly all of its jobs.
        let (six, two, none) = ("One@elsewhere-1: 01 · Engine, 02 · Window and tile, Texts, Review, Trials, Delivery", "Two@other-1: Review, Trials, Voices", "Three@third-1: Dev, Sound");
        assert_eq!(behind(&SIX, &[none, two, six]), "One | One Two | Three");
        assert_eq!(behind(&SIX, &[none, two]), "Two | Two | Three", "two at least, and nobody else has any");
        assert_eq!(behind(&SIX, &[none]), "? |  | Three");
        assert_eq!(behind(&SIX, &[none, "One@x-1: Review"]), "? | One | Three", "one job is not enough");
        assert_eq!(behind(&SIX, &["A@x-1: Engine, Texts, Window, Review, Trials", "B@y-1: Engine, Texts, Window"]), "? | A B | ", "not far enough from the other one");
        assert_eq!(behind(&SIX, &["A@x-1: Review the engine of the window"]), "? | A | ", "one name stands for one job");
        assert_eq!(behind(&["code-review", "tests"], &["A@x-1: Review of the Code, Tests", "B@y-1: Code"]), "A | A | B", "all the words of a job");
    }

    #[test]
    fn two_that_lead_as_much_are_not_told_apart() {
        assert_eq!(behind(&SIX, &["B@atlas-1: Engine, Texts", "A@atlas-1: Engine, Texts", "C@other-1: Dev"]), "? | A B | C");
        assert_eq!(behind(&SIX, &["B@x-1: Engine, Texts, Window", "A@y-1: Engine, Texts, Window"]), "? | A B | ");
        // One of the two has the jobs, or the name.
        assert_eq!(behind(&SIX, &["B@atlas-1: Engine, Texts", "A@atlas-1: Dev"]), "B | B A | ");
        assert_eq!(behind(&SIX, &["Lead Atlas@atlas-1: Dev", "A@atlas-1: Sound"]), "Lead Atlas | Lead Atlas A | ");
    }

    #[test]
    fn the_folder_of_the_project_says_who_leads_there() {
        assert_eq!(behind(&SIX, &["A@atlas-1: Dev", "B@other-1: Sound", "c@atlas-0"]), "A | A c | B");
        assert_eq!(behind(&SIX, &["A@atlas-1: Dev", "B@other-1: Engine, Texts"]), "? | A B | ", "the folder says one, the jobs another");
        assert_eq!(behind(&[], &["Lead of Atlas@x-1: Dev", "B@y-1: Sound", "Atlases@z-1: Sound"]), "Lead of Atlas | Lead of Atlas | Atlases B");
        assert_eq!(behind(&[], &["Atlas 1@x-1: Dev", "Atlas 2@y-1: Sound"]), "? | Atlas 1 Atlas 2 | ");
    }

    #[test]
    fn a_name_is_not_enough_for_one_that_leads_in_another_project() {
        assert_eq!(behind(&[], &["Atlas again@=other-1: Dev", "B@y-1: Sound"]), "? | Atlas again | B");
        assert_eq!(behind(&SIX, &["Atlas again@=other-1: Engine, Texts"]), "Atlas again | Atlas again | ", "its jobs still are");
        assert_eq!(behind(&SIX, &["Lead Atlas@=atlas-1: Dev", "A@=atlas-1: Sound"]), "Lead Atlas | Lead Atlas A | ");
        assert_eq!(behind(&[], &["Atlas again@=other-1: Dev", "Lead of Atlas@x-1: Dev"]), "Lead of Atlas | Atlas again Lead of Atlas | ");
    }

    #[test]
    fn without_a_lead_the_only_one_in_the_project() {
        assert_eq!(behind(&SIX, &["a@atlas-23", "b@other-1"]), "a | a | b");
        assert_eq!(behind(&SIX, &["a@atlas-2", "b@atlas-1"]), "? | b a | ");
        assert_eq!(behind(&SIX, &["a@atlas-25", "b@-1"]), "? |  | b", "not in use any more");
        assert_eq!(behind(&SIX, &["+a@atlas-1", "+b@other-1"]), "? | +a | ", "it is led from elsewhere");
        // The one that led there some days ago, when nobody else is there; not after a week.
        assert_eq!(behind(&SIX, &["A@atlas-50: Dev"]), "A | A | ");
        assert_eq!(behind(&SIX, &["A@atlas-50: Dev", "b@atlas-1"]), "b | A b | ");
        assert_eq!(behind(&SIX, &["A@atlas-50: Dev", "B@atlas-1: Sound"]), "B | B A | ");
        assert_eq!(behind(&SIX, &["A@atlas-170: Dev"]), "? |  | ");
        assert_eq!(behind(&SIX, &[]), "? |  | ");
    }

    #[test]
    fn a_card_without_a_project_has_its_jobs_only() {
        let all = [Maybe::new(None, Rank::Alone, 9, "a", &[]), Maybe::new(None, Rank::Lead, 9, "b", &["Engine", "Texts"])];
        let s = Sought { home: None, names: vec!["x".into(), String::new()], jobs: vec![vec!["engine".into()], vec!["texts".into()]] };
        assert_eq!(talk_of(&s, &all.iter().collect::<Vec<_>>(), 10), Likely { sure: Some(1), near: vec![1], far: vec![0] });
        assert_eq!(talk_of(&Sought::default(), &[&all[0]], 10), Likely { sure: None, near: vec![], far: vec![0] }, "no folder is not a folder in common");
    }

    #[test]
    fn what_claude_notes_of_an_agent() {
        let name = |v: Value| claude_agent(&v.to_string()).map(|a| (a.name, a.finished));
        assert_eq!(name(json!({"agentType": "general-purpose", "isBuiltIn": true, "description": "Check the  links\n", "finished": true})), Some(("Check the links".into(), true)));
        assert_eq!(name(json!({"agentType": "reviewer", "isBuiltIn": false, "description": "Check the links"})), Some(("reviewer".into(), false)));
        assert_eq!(name(json!({"agentType": "Explore", "description": "Find the tests", "finished": "yes"})), Some(("Find the tests".into(), false)), "an older version");
        assert_eq!(name(json!({"agentType": "Explore"})), Some(("Explore".into(), false)));
        assert_eq!(name(json!({"agentType": "web-fetch", "description": "Read a page"})), None);
        assert_eq!(name(json!({"more": 1})), None);
        assert_eq!(claude_agent("{"), None);
        let long = name(json!({"description": format!("{} {}", "é".repeat(38), "b".repeat(20))})).unwrap().0;
        assert_eq!(long, format!("{}…", "é".repeat(38)));
        assert_eq!(short(&"a".repeat(40)).len(), 40);
    }

    #[test]
    fn a_card_of_the_claude_app() {
        let talk = format!("{UID}1");
        let text = json!({"sessionId": "local_2", "cliSessionId": talk, "title": " Tests ", "cwd": "D:\\Atlas", "lastActivityAt": 1_798_000_000_000i64,
            "isArchived": false, "spawnedFrom": {"sessionId": "local_1", "title": "Lead"}, "more": [1]});
        let c = claude_card(&format!("\u{feff}{text}")).unwrap();
        assert_eq!((c.id.as_str(), c.talk, c.parent.as_deref(), c.name.as_deref()), ("local_2", Some(talk), Some("local_1"), Some("Tests")));
        assert_eq!((c.cwd.as_str(), c.last_ms, c.archived, c.detached), ("D:\\Atlas", 1_798_000_000_000, false, false));
        let c = claude_card(r#"{"sessionId":"local_3","cliSessionId":"../x","isArchived":true,"lineageDetached":true,"spawnedFrom":null,"lastActivityAt":"soon"}"#).unwrap();
        assert_eq!((c.talk, c.parent, c.name, c.last_ms, c.archived, c.detached), (None, None, None, 0, true, true));
        for other in ["[1]", "", "{", r#"{"title":"no identifier"}"#, r#"{"sessionId":7}"#] {
            assert_eq!(claude_card(other), None, "{other}");
        }
    }

    #[test]
    fn the_first_line_of_a_codex_thread() {
        let line = |more: Value| {
            let mut p = json!({"id": format!("{UID}2"), "cwd": "/home/me/atlas", "originator": "codex_cli", "source": "cli"});
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            codex_card(json!({"type": "session_meta", "payload": p}).to_string().as_bytes())
        };
        let lead = line(json!({})).unwrap();
        assert_eq!((lead.ai, lead.parent, lead.name, lead.cwd.as_str()), (Ai::Codex, None, None, "/home/me/atlas"));
        let up = format!("{UID}1");
        let spawn = json!({"subagent": {"thread_spawn": {"parent_thread_id": up, "depth": 1, "agent_nickname": "Robin", "agent_role": "tester"}}});
        let inside = line(json!({ "source": spawn })).unwrap();
        assert_eq!((inside.parent.as_deref(), inside.name.as_deref()), (Some(up.as_str()), Some("Robin")));
        let beside = line(json!({"source": {"subagent": {"thread_spawn": {}}}, "parent_thread_id": up, "agent_role": "tester"})).unwrap();
        assert_eq!((beside.parent.as_deref(), beside.name.as_deref()), (Some(up.as_str()), Some("tester")));
        // Codex's own helpers name a parent too.
        for own in [json!({"subagent": {"other": "guardian"}}), json!({"subagent": "review"}), json!({"subagent": "compact"})] {
            assert_eq!(line(json!({"source": own, "parent_thread_id": up})), None);
        }
        assert_eq!(line(json!({"id": "../x"})), None);
        assert_eq!(codex_card(br#"{"type":"event_msg","payload":{"id":"x"}}"#), None);
        assert_eq!(codex_card(b"{\"type\":\"session_meta\",\"payl"), None);
    }
}
