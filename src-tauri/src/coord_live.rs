//! The teams at work right now, found without anything to set up: conversations that started others, one with its agents, or several opened
//! in the same project; and the conversation behind each card that is not closed. Looked for while the page is open, and only then. The
//! files of Claude and Codex are only read: names, folders, dates, and the state of the steps they list, never what a step or a message
//! says. What the user chose (follow, a name, who leads, the conversation of a card) is in `<data>/coordination-teams.json`, written on a
//! click only. Following a team adds its folder to the projects of the settings too: see `with_folder`. Who belongs to what is in
//! `memcore_core::coord::team`, the steps in `memcore_core::coord::steps`.
use super::folders::plain_dir;
use super::talks::{at_end, at_once, at_start, claude_head, go_on as show, inside, open_plain, rollouts, said_at, transcripts, AppFiles, Desktop, Door, Fence, Hidden, Opened, Patience, Sources, Transcript, CODEX_HEAD, LOOK_TIME, MAX_INDEX, TAIL};
use super::*;
use crate::commands::FaceDto;
use memcore_core::coord::steps::{go_on, last_plan, Plan, Whose};
use memcore_core::coord::team::{claude_agent, claude_card, codex_card, families, says_lead, short, talk_of, teams, Agent, At, Card, How, Maybe, Rank, Sought, DAY_MS, SIDE_MS, WEEK_MS};
use memcore_core::faces::API_ERROR;
use memcore_core::projtree::is_scratch;
use memcore_core::talks::{self, Ai};
use serde::Deserialize;
use std::cmp::Reverse;
use std::io::{Seek, SeekFrom};

/// Two readings of the disk are never closer than this.
const READ_EVERY_MS: i64 = 2_000;
/// How far up the last list of steps is looked for, from the end of a transcript.
const WINDOWS: [u64; 4] = [1 << 20, 4 << 20, 16 << 20, 64 << 20];
/// An agent whose transcript did not move for longer is not at work.
const AGENT_MS: i64 = 10 * 60_000;
/// Without a hook, a conversation where nothing was written for longer is at rest. A command may take a while.
const QUIET_MS: i64 = 10 * 60_000;
/// Teams the user chose something for.
const MAX_ROWS: usize = 40;
const MAX_KEYS: usize = 60;
const MAX_OTHERS: usize = 20;
const MAX_AGENTS: usize = 12;
const MAX_THREADS: usize = 200;
const MAX_TITLE: usize = 120;
/// Cards, and the conversations listed for one that have nothing in common with it.
const MAX_SHEETS: usize = 200;
const MAX_FAR: usize = 8;
/// Cards the user picked a conversation for.
const MAX_PICKS: usize = 200;

// ---------------------------------------------------------------- what the page gets

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMember {
    /// What the page sends back to name it: nothing can be read from it.
    pub key: String,
    pub ai: Ai,
    pub name: Option<String>,
    /// doing | decision (it waits for the user) | done | rest
    pub state: &'static str,
    /// Both, or none of them: it has no list of steps.
    pub done: Option<usize>,
    pub total: Option<usize>,
    pub last_ms: i64,
    /// An agent inside a conversation, not a conversation: it cannot lead.
    pub sub: bool,
    /// Archived in the Claude app: it opens with no place to write in.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// The name it has without the one the user gave.
    #[serde(skip)]
    own: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTeam {
    pub key: String,
    pub how: How,
    /// The project of the settings, when it is one of them.
    pub project: Option<String>,
    /// These three are left out for a private project.
    pub project_name: Option<String>,
    pub private: bool,
    pub folder: Option<String>,
    pub title: Option<String>,
    pub lead: LiveMember,
    pub agents: Vec<LiveMember>,
    /// Conversations of the same project that are not in the team.
    pub others: Vec<LiveMember>,
    pub state: &'static str,
    pub followed: bool,
    pub updated_ms: i64,
}
impl LiveTeam {
    /// What the whole team does, and its title, from its members.
    fn sum_up(&mut self) {
        let any = |s: &str| self.lead.state == s || self.agents.iter().any(|a| a.state == s);
        self.state = if any("decision") {
            "decision"
        } else if any("doing") {
            "doing"
        } else if self.lead.state == "done" {
            "done"
        } else {
            "rest"
        };
        self.title = self.lead.name.clone().filter(|_| !self.private);
        self.updated_ms = self.agents.iter().chain([&self.lead]).map(|m| m.last_ms).max().unwrap_or(0);
    }
    fn keys(&self) -> Vec<String> {
        [&self.lead].into_iter().chain(&self.agents).map(|m| m.key.clone()).take(MAX_KEYS).collect()
    }
}

/// The conversation behind a card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardTalk {
    /// The key of the card on the page.
    pub card: String,
    /// The one to open. `None`: it is not sure, and the user picks.
    pub talk: Option<LiveMember>,
    /// Those it may be instead, the most likely first.
    pub others: Vec<LiveMember>,
    /// The user picked it.
    pub chosen: bool,
    /// The first of the others has something in common with the card.
    pub likely: bool,
    /// The missions that follow each other: see `Sheet`.
    #[serde(skip)]
    line: String,
    /// All of them, those that have something in common with the card (`near` of them) first, and the one that was found.
    #[serde(skip)]
    all: Vec<LiveMember>,
    #[serde(skip)]
    near: usize,
    #[serde(skip)]
    found: Option<String>,
}
impl CardTalk {
    /// What the user picked comes first, as long as it is there.
    fn settle(&mut self, picks: &[Pick]) {
        let at = |k: &str| self.all.iter().position(|m| m.key == k);
        let pick = picked(picks, &self.card, &self.line).and_then(at);
        let one = pick.or_else(|| self.found.as_deref().and_then(at));
        let others: Vec<usize> = (0..self.all.len()).filter(|i| Some(*i) != one).take(MAX_OTHERS).collect();
        self.chosen = pick.is_some();
        self.likely = others.first().is_some_and(|i| *i < self.near);
        self.talk = one.map(|i| self.all[i].clone());
        self.others = others.into_iter().map(|i| self.all[i].clone()).collect();
    }
}

/// What a key of the page opens.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Goal {
    ai: Ai,
    /// The identifier of its transcript, and that file when it was seen.
    id: String,
    file: Option<PathBuf>,
    cwd: String,
    /// Its project. Empty when it is in none.
    home: PathBuf,
}

// ---------------------------------------------------------------- what the user chose

/// One team the user follows, or does not want to hear of. Its conversations are kept as keys, not as what the apps call them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub key: String,
    pub how: How,
    /// `false`: it is not offered any more.
    pub followed: bool,
    pub lead: String,
    /// Those that were in it at the last choice: they stay a team when the one that had started them is gone.
    pub members: Vec<String>,
    pub added: Vec<String>,
    pub dropped: Vec<String>,
    /// The names the user gave.
    pub names: BTreeMap<String, String>,
    pub since_ms: i64,
}
/// The conversation of a card, for this card and for the missions that follow it. Keys only: neither the card nor its project can be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pick {
    card: String,
    /// Empty: no other mission follows it.
    line: String,
    talk: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    pub teams: Vec<Row>,
    pub talks: Vec<Pick>,
}

/// The one of this very card, else the last one of the missions it follows.
fn picked<'a>(picks: &'a [Pick], card: &str, line: &str) -> Option<&'a str> {
    let card = key_of("card", card);
    let last = |is: &dyn Fn(&Pick) -> bool| picks.iter().rev().find(|p| is(p));
    last(&|p| p.card == card).or_else(|| last(&|p| !line.is_empty() && p.line == line)).map(|p| p.talk.as_str())
}
/// `None`: it is looked for again, for this card and for those that had it from the same line.
fn pick(picks: &mut Vec<Pick>, card: &str, line: &str, talk: Option<&str>) {
    let card = key_of("card", card);
    picks.retain(|p| p.card != card && !(talk.is_none() && !line.is_empty() && p.line == line));
    if let Some(talk) = talk {
        if picks.len() >= MAX_PICKS {
            picks.remove(0);
        }
        picks.push(Pick { card, line: line.to_string(), talk: talk.to_string() });
    }
}

fn is_key(k: &str) -> bool {
    k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit())
}
/// What the file says, with nothing in it that this app would not have written.
pub(super) fn read(path: &Path) -> Result<Chosen, ()> {
    let mut c: Chosen = read_json(path, made::MAX_STORE)?.unwrap_or_default();
    c.teams.retain(|r| is_key(&r.key));
    c.teams.truncate(MAX_ROWS);
    for r in &mut c.teams {
        for list in [&mut r.members, &mut r.added, &mut r.dropped] {
            list.retain(|k| is_key(k));
            list.truncate(MAX_KEYS);
        }
        r.names.retain(|k, _| is_key(k));
        r.names.values_mut().for_each(|n| *n = short(n));
    }
    c.talks.retain(|p| is_key(&p.card) && is_key(&p.talk) && (p.line.is_empty() || is_key(&p.line)));
    c.talks.truncate(MAX_PICKS);
    Ok(c)
}
pub(super) fn load(path: &Path) -> Chosen {
    read(path).unwrap_or_default()
}

// ---------------------------------------------------------------- what was read

/// A file, and what it looked like.
#[derive(Clone)]
struct Seen {
    path: PathBuf,
    size: u64,
    ms: i64,
}
fn seen(path: PathBuf) -> Option<Seen> {
    stat_file(&path).map(|(size, ms)| Seen { path, size, ms })
}

/// What was read in each file, kept as long as its size and its date do not move.
struct Kept<T>(HashMap<PathBuf, (u64, i64, Option<T>)>);
impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept(HashMap::new())
    }
}
impl<T: Send + Sync> Kept<T> {
    fn get(&self, path: &Path) -> Option<&T> {
        self.0.get(path)?.2.as_ref()
    }
    /// Reads those that are new or that changed, with what was known of them, and forgets those that are not asked for any more. How many
    /// were read.
    fn refresh(&mut self, files: &[Seen], end: Instant, read: impl Fn(&Seen, Option<&T>) -> Option<T> + Sync) -> usize {
        let new: Vec<&Seen> = files.iter().filter(|f| self.0.get(&f.path).is_none_or(|k| (k.0, k.1) != (f.size, f.ms))).collect();
        let got = at_once(&new, &mut Patience::new(end), |f| Some(read(f, self.get(&f.path))));
        let asked: HashSet<&PathBuf> = files.iter().map(|f| &f.path).collect();
        self.0.retain(|p, _| asked.contains(p));
        // One that was left for want of time is read the next time.
        for (f, got) in new.iter().zip(got) {
            if let Some(got) = got {
                self.0.insert(f.path.clone(), (f.size, f.ms, got));
            }
        }
        new.len()
    }
}

/// What a transcript says of itself.
struct Log {
    cwd: String,
    others: Vec<String>,
    /// Started by a program, not by somebody.
    program: bool,
    title: Option<String>,
    said: i64,
    /// The card of a thread of Codex, which has no other.
    card: Option<Card>,
}

fn claude_log(f: &Seen, old: Option<&Log>, app: &AppFiles) -> Option<Log> {
    let (cwd, others, program) = match old {
        Some(o) => (o.cwd.clone(), o.others.clone(), o.program),
        None => {
            let name = |p: Option<&std::ffi::OsStr>| p.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let t = Transcript { ms: f.ms, path: f.path.clone(), id: name(f.path.file_stem()), slug: name(f.path.parent().and_then(Path::file_name)) };
            let h = claude_head(&t, app)?;
            (h.cwd, h.others, h.from.is_none())
        }
    };
    let title = at_end(&f.path, TAIL).and_then(|b| talks::claude_title(&b)).or_else(|| old.and_then(|o| o.title.clone()));
    Some(Log { cwd, others, program, title, said: said_at(&f.path, f.ms), card: None })
}

fn codex_log(f: &Seen, old: Option<&Log>) -> Option<Log> {
    let (card, program) = match old {
        Some(o) => (o.card.clone()?, o.program),
        None => at_start(&f.path, &CODEX_HEAD, &mut |b, last| {
            let line = &b[..b.iter().position(|c| *c == b'\n').or(last.then_some(b.len()))?];
            Some(codex_card(line).map(|c| {
                let program = c.parent.is_none() && talks::codex_head(line).is_none();
                (c, program)
            }))
        })??,
    };
    Some(Log { cwd: card.cwd.clone(), others: Vec::new(), program, title: None, said: said_at(&f.path, f.ms), card: Some(card) })
}

/// A list of steps, and how far its transcript was read.
#[derive(Clone)]
pub(super) struct Track {
    plan: Option<Plan>,
    upto: u64,
}

/// Several files are read at once, but only one of the long parts: each of them is in memory as a whole.
pub(super) static LONG: Mutex<()> = Mutex::new(());
fn one_long<T>(size: u64, read: impl FnOnce() -> T) -> T {
    let _one = (size > WINDOWS[1]).then(|| LONG.lock().unwrap_or_else(|p| p.into_inner()));
    read()
}

/// The steps of a transcript: from its end the first time, then only what was added. A line that is being written waits for the next time.
pub(super) fn track(path: &Path, old: Option<&Track>, whose: Whose) -> Option<Track> {
    let (mut f, len) = open_plain(path)?;
    let mut part = |from: u64| {
        f.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        f.by_ref().take(len - from).read_to_end(&mut bytes).ok()?;
        bytes.truncate(bytes.iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1));
        Some(bytes)
    };
    if let Some(t) = old.filter(|t| t.upto <= len && len - t.upto <= WINDOWS[3]) {
        return one_long(len - t.upto, || {
            let (mut t, new) = (t.clone(), part(t.upto)?);
            go_on(&mut t.plan, whose, &new);
            t.upto += new.len() as u64;
            Some(t)
        });
    }
    let mut out = None;
    for size in WINDOWS {
        let from = len.saturating_sub(size);
        let (plan, upto) = one_long(len - from, || part(from).map(|bytes| (last_plan(whose, &bytes, from > 0), from + bytes.len() as u64)))?;
        let over = plan.is_some() || from == 0;
        out = Some(Track { plan, upto });
        if over {
            break;
        }
    }
    out
}

/// Where a conversation works, for the page.
struct Place {
    at: At,
    private: bool,
    path: PathBuf,
    comps: Vec<String>,
}
impl Place {
    fn none(at: At, private: bool) -> Place {
        Place { at, private, path: PathBuf::new(), comps: Vec::new() }
    }
}

/// The places that are no project: the folder of the user, the temporary one.
struct Bounds {
    home: Option<Vec<String>>,
    temp: Option<Vec<String>>,
}

/// As `coord_talks.rs` sees it: what is forbidden is nowhere to be seen, and a conversation that was carried on from a forbidden folder, or
/// from a private one, stays out with it. What is private is there, without a word of it.
fn place(cwd: &str, others: &[String], f: &Fence, hidden: &Hidden, b: &Bounds) -> Place {
    let (forbidden, mut private) = hidden.why(cwd);
    let bad = |o: &String| {
        let (forbidden, other) = hidden.why(o);
        forbidden || other && !private
    };
    if cwd.is_empty() || forbidden || others.iter().any(bad) {
        return Place::none(At::Out, false);
    }
    // A private project that was moved leaves its old folder in its conversations: only the name of that one still tells.
    let moved = |raw: &str| {
        let old = talks::owner_of(raw).0;
        f.says_private(&components(old)) && matches!(resolve_dir(old), Err(DirErr::Missing))
    };
    if !private && others.iter().map(String::as_str).chain([cwd]).any(moved) {
        return Place::none(At::Out, false);
    }
    let owner = talks::owner_of(cwd).0;
    if is_scratch(owner) {
        return Place::none(At::Nowhere, private);
    }
    let path = match resolve_dir(owner) {
        Ok(p) => f.project(p),
        Err(DirErr::Missing) => return Place::none(At::Nowhere, private),
        Err(_) => return Place::none(At::Out, false),
    };
    let c = comps(&path);
    private |= f.is_private(&c);
    if f.forbids(&c) || !private && f.says_private(&c) {
        return Place::none(At::Out, false);
    }
    if path.parent().is_none() || b.home.as_ref() == Some(&c) || b.temp.as_ref().is_some_and(|t| c.starts_with(t)) {
        return Place::none(At::Nowhere, private);
    }
    Place { at: At::Home(c.join("\0")), private, path, comps: c }
}

/// A conversation, as it was at the last reading.
struct Seat {
    card: Card,
    key: String,
    file: Option<PathBuf>,
    /// `None`: nobody asked where it is.
    place: Option<Place>,
}
/// An agent inside a conversation.
struct Aide {
    key: String,
    note: Agent,
    file: PathBuf,
    ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    Seat(usize),
    /// Of this seat, the one at that place.
    Aide(usize, usize),
}

pub(super) fn key_of(kind: &str, id: &str) -> String {
    format!("{:016x}", hash_of(0, format!("{kind}\0{id}").as_bytes()))
}
fn talk_key(ai: Ai, id: &str) -> String {
    key_of(ai.scheme(), id)
}

/// A team before its steps are read.
struct Draft<'a> {
    key: String,
    how: How,
    row: Option<&'a Row>,
    lead: usize,
    members: Vec<Who>,
}

/// What each conversation does, as the faces show it: by its AI and its identifier, with the date of its last sign.
pub(super) type Faces = HashMap<(Ai, String), (&'static str, i64)>;
pub(super) fn faces_of(all: &[FaceDto]) -> Faces {
    let state = |s: &FaceDto| match s.state.as_str() {
        "wait" => "decision",
        "done" => "done",
        "idle" | "sleep" => "rest",
        "error" if s.detail == API_ERROR => "rest",
        _ => "doing",
    };
    let id = |s: &FaceDto| match split_agent(&s.id) {
        (None, id) => Some((Ai::Claude, id.to_string())),
        (Some("codex"), id) => Some((Ai::Codex, id.to_string())),
        _ => None,
    };
    all.iter().filter_map(|s| Some((id(s)?, (state(s), s.last_ms)))).collect()
}

/// A card of the page that is not closed, for the conversation behind it.
pub(super) struct Sheet {
    pub key: String,
    /// The same for the missions that may follow each other (`next::line_of`): a conversation picked for one is for the next ones too. Empty:
    /// no other one follows it.
    pub line: String,
    pub private: bool,
    /// The folder of its project, links resolved. Empty when nobody knows.
    pub home: Vec<String>,
    pub sought: Sought,
    /// The conversation its tile goes on with.
    pub talk: Option<(Ai, String)>,
    /// Its mission is at work: the team in its project has a card already.
    pub open: bool,
}

/// What one look needs to know besides the files.
pub(super) struct Around<'a> {
    pub fence: &'a Fence,
    pub faces: &'a Faces,
    pub rows: &'a [Row],
    pub picks: &'a [Pick],
    /// The projects of the settings, with the folder of each one.
    pub projects: &'a [(ProjectCfg, Result<PathBuf, &'static str>)],
    /// Asked for when the disk is read, and only then: where the conversations are, and the cards (what the documents say counts).
    pub fresh: &'a dyn Fn() -> (Sources, Vec<Sheet>),
}

/// Keeps what was read between two looks.
#[derive(Default)]
pub(super) struct Watch {
    last: Option<i64>,
    cards: Kept<Card>,
    logs: Kept<Log>,
    notes: Kept<Agent>,
    tracks: Kept<Track>,
    index: Kept<HashMap<String, String>>,
    seats: Vec<Seat>,
    aides: HashMap<usize, Vec<Aide>>,
    found: Vec<(String, memcore_core::coord::team::Found)>,
    sheets: Vec<Sheet>,
    /// Who was said to lead among conversations side by side: it does not change each time another one is used.
    leads: HashMap<String, String>,
    pub list: Vec<LiveTeam>,
    pub talks: Vec<CardTalk>,
    pub goals: HashMap<String, Goal>,
    /// Files read since the start, for the tests and the measures.
    pub reads: usize,
}

impl Watch {
    /// The teams now. The disk is read when the last time is old enough; the faces, the choices of the user and the cards always count.
    pub(super) fn look(&mut self, now: i64, x: &Around) {
        let (clock, end) = (now_ms(), Instant::now() + LOOK_TIME);
        let due = self.last.is_none_or(|l| !(0..READ_EVERY_MS).contains(&(now - l)));
        if due {
            self.last = Some(now);
            let (src, sheets) = (x.fresh)();
            self.sheets = sheets;
            self.gather(clock, end, &src, x);
        }
        let mut leads = std::mem::take(&mut self.leads);
        let drafts = self.drafts(clock, x, &mut leads);
        if due {
            let mut files = Vec::new();
            let mut whose = HashMap::new();
            for who in drafts.iter().flat_map(|d| d.members.iter().copied().chain([Who::Seat(d.lead)])) {
                if let Some((path, w)) = self.transcript(who) {
                    whose.insert(path.clone(), w);
                    files.extend(seen(path));
                }
            }
            let mut tracks = std::mem::take(&mut self.tracks);
            self.reads += tracks.refresh(&files, end, |f, old| track(&f.path, old, whose[&f.path]));
            self.tracks = tracks;
        }
        let mut list: Vec<LiveTeam> = drafts.iter().map(|d| self.team(d, &drafts, clock, x)).collect();
        drop(drafts);
        // An order that does not move while they work.
        list.sort_by_cached_key(|t| (!t.followed, t.project_name.clone().unwrap_or_default().to_lowercase(), t.key.clone()));
        (self.list, self.leads) = (list, leads);
        self.talks = self.behind(clock, x);
        self.goals = self.goals();
    }

    fn transcript(&self, who: Who) -> Option<(PathBuf, Whose)> {
        match who {
            Who::Seat(i) => Some((self.seats[i].file.clone()?, Whose::Talk(self.seats[i].card.ai))),
            Who::Aide(i, n) => Some((self.aides[&i][n].file.clone(), Whose::Agent)),
        }
    }

    fn read_logs(&mut self, ask: &[Seen], codex: &HashSet<PathBuf>, app: &AppFiles, end: Instant) {
        self.reads += self.logs.refresh(ask, end, |f, old| if codex.contains(&f.path) { codex_log(f, old) } else { claude_log(f, old, app) });
        // Those that say nothing may only have missed what the app keeps of them: read again the next time.
        if app.late() {
            self.logs.0.retain(|_, k| k.2.is_some());
        }
    }

    /// Reads what changed on the disk since the last time.
    fn gather(&mut self, clock: i64, end: Instant, src: &Sources, x: &Around) {
        let lately = |ms: i64| clock - ms < DAY_MS;
        let wanted: HashSet<&str> = x.rows.iter().filter(|r| r.followed).flat_map(|r| r.members.iter().chain(&r.added).chain([&r.lead])).map(String::as_str).collect();
        // Those of the cards, even old or archived: picked by the user, or the one a tile goes on with.
        let picks: HashSet<&str> = x.picks.iter().map(|p| p.talk.as_str()).collect();
        let tiles: HashSet<(Ai, &str)> = self.sheets.iter().filter_map(|s| s.talk.as_ref()).map(|(ai, id)| (*ai, id.as_str())).collect();
        let named = |key: &str, ai: Ai, talk: &str| picks.contains(key) || tiles.contains(&(ai, talk));

        // What the Claude app keeps of its conversations.
        let mut files: Vec<Seen> = crate::control::app_files(&src.app).filter_map(seen).collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        self.reads += self.cards.refresh(&files, end, |f, _| claude_card(&fs::read_to_string(&f.path).ok()?));
        // Kept by two accounts: the one used last.
        let mut kept: BTreeMap<&str, &Card> = BTreeMap::new();
        for c in files.iter().filter_map(|f| self.cards.get(&f.path)) {
            let k = kept.entry(&c.id).or_insert(c);
            if c.last_ms > k.last_ms {
                *k = c;
            }
        }
        let mut seats: Vec<Seat> = kept.into_values().map(|c| Seat { key: talk_key(c.ai, &c.id), card: c.clone(), file: None, place: None }).collect();
        let related: HashSet<usize> = {
            let cards: Vec<Card> = seats.iter().map(|s| s.card.clone()).collect();
            families(&cards).into_iter().flat_map(|f| f.members.into_iter().map(|m| m.card).chain([f.lead])).collect()
        };

        // The transcripts of those that may be in a team, and of those that have no card there: started in a terminal or an editor.
        let logs = transcripts(&src.claude, None);
        let by_id: HashMap<&str, &Transcript> = logs.iter().rev().map(|t| (t.id.as_str(), t)).collect();
        let carded: HashSet<String> = seats.iter().filter_map(|s| s.card.talk.clone()).collect();
        let mut ask: Vec<Seen> = Vec::new();
        let mut of: HashMap<usize, PathBuf> = HashMap::new();
        for (i, s) in seats.iter().enumerate() {
            let mine = named(&s.key, s.card.ai, s.card.talk.as_deref().unwrap_or(""));
            if s.card.archived && !mine {
                continue;
            }
            let t = s.card.talk.as_deref().and_then(|t| by_id.get(t));
            if mine || related.contains(&i) || lately(s.card.last_ms) || t.is_some_and(|t| lately(t.ms)) || wanted.contains(s.key.as_str()) {
                of.insert(i, t.map(|t| t.path.clone()).unwrap_or_default());
                ask.extend(t.and_then(|t| seen(t.path.clone())));
            }
        }
        let asked = |ai: Ai, id: &str| {
            let key = talk_key(ai, id);
            wanted.contains(key.as_str()) || named(&key, ai, id)
        };
        let mut alone: Vec<&Transcript> = logs.iter().filter(|t| !carded.contains(&t.id) && (lately(t.ms) || asked(Ai::Claude, &t.id))).collect();
        alone.sort_by(|a, b| a.id.cmp(&b.id));
        ask.extend(alone.iter().filter_map(|t| seen(t.path.clone())));
        // Codex keeps the file of a thread open: only the file itself tells its date, not the folder.
        let id_of = |p: &Path| p.file_stem().map(|n| n.to_string_lossy()).and_then(|n| n.get(n.len().checked_sub(36)?..).map(String::from)).unwrap_or_default();
        let threads = src.codex.as_deref().map(rollouts).unwrap_or_default();
        let mut threads: Vec<Seen> = threads.into_iter().take(MAX_THREADS).filter_map(|(_, p)| seen(p)).filter(|f| clock - f.ms < WEEK_MS || asked(Ai::Codex, &id_of(&f.path))).collect();
        threads.sort_by(|a, b| a.path.cmp(&b.path));
        let codex: HashSet<PathBuf> = threads.iter().map(|f| f.path.clone()).collect();
        ask.extend(threads.iter().cloned());
        // For those that do not say where they are: read once, for all of them.
        let app = AppFiles::new(&src.app, end);
        self.read_logs(&ask, &codex, &app, end);

        let index: Vec<Seen> = src.codex.iter().filter(|_| !threads.is_empty()).filter_map(|c| seen(c.join("session_index.jsonl"))).collect();
        self.reads += self.index.refresh(&index, end, |f, _| Some(talks::codex_names(&String::from_utf8_lossy(&at_end(&f.path, MAX_INDEX)?))));
        let names = index.first().and_then(|f| self.index.get(&f.path));

        for t in alone {
            if let Some(l) = self.logs.get(&t.path).filter(|l| !l.program) {
                let card = Card { ai: Ai::Claude, id: t.id.clone(), talk: Some(t.id.clone()), parent: None, name: None, cwd: l.cwd.clone(), last_ms: l.said, archived: false, detached: false };
                of.insert(seats.len(), t.path.clone());
                seats.push(Seat { key: talk_key(Ai::Claude, &card.id), card, file: None, place: None });
            }
        }
        for f in &threads {
            if let Some((l, card)) = self.logs.get(&f.path).filter(|l| !l.program).and_then(|l| Some((l, l.card.clone()?))) {
                let name = names.and_then(|n| n.get(&card.id).cloned()).filter(|n| !n.is_empty()).or(card.name.clone());
                of.insert(seats.len(), f.path.clone());
                seats.push(Seat { key: talk_key(Ai::Codex, &card.id), card: Card { name, last_ms: l.said, ..card }, file: None, place: None });
            }
        }

        let real = |p: &Path| resolve_dir(&p.to_string_lossy()).map(|d| comps(&d)).ok();
        let (hidden, bounds) = (Hidden::new(x.fence), Bounds { home: src.home.as_deref().and_then(real), temp: real(&src.temp) });
        for (i, path) in of {
            let s = &mut seats[i];
            let log = self.logs.get(&path);
            // It is there and does not say where it comes from: it may be a private place.
            if log.is_none() && !path.as_os_str().is_empty() {
                s.place = Some(Place::none(At::Out, false));
                continue;
            }
            let mut others = Vec::new();
            if let Some(l) = log {
                s.card.last_ms = s.card.last_ms.max(l.said);
                s.card.name = l.title.clone().or(s.card.name.take());
                others = l.others.iter().chain([&l.cwd]).cloned().collect();
                s.file = Some(path);
            }
            s.place = Some(place(&s.card.cwd, &others, x.fence, &hidden, &bounds));
        }

        // The agents at work inside the ones that are in use and that no other one started.
        self.aides.clear();
        let (mut notes, mut aides) = (Vec::new(), Vec::new());
        for (i, s) in seats.iter().enumerate().filter(|(i, s)| s.card.ai == Ai::Claude && !s.card.archived && !related.contains(i) && clock - s.card.last_ms < SIDE_MS) {
            let Some(dir) = s.file.as_ref().filter(|_| matches!(s.place, Some(Place { at: At::Home(_), .. }))).map(|f| f.with_extension("").join("subagents")).filter(|d| plain_dir(d)) else { continue };
            let mut all: Vec<(Metadata, PathBuf, String)> = inside(&dir).filter(|(m, _, n)| m.is_file() && n.starts_with("agent-") && n.ends_with(".jsonl") && clock - mtime_ms(m) < SIDE_MS).collect();
            all.sort_by_key(|a| Reverse(mtime_ms(&a.0)));
            all.truncate(MAX_AGENTS * 2); // some of them are no mates
            let born = |m: &Metadata| m.created().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
            all.sort_by_key(|a| (born(&a.0), a.2.clone()));
            for (m, file, name) in all {
                let note = file.with_file_name(format!("{}.meta.json", name.trim_end_matches(".jsonl")));
                notes.extend(seen(note.clone()));
                aides.push((i, note, file, key_of("agent", &format!("{}\0{name}", s.card.id)), mtime_ms(&m)));
            }
        }
        self.reads += self.notes.refresh(&notes, end, |f, _| claude_agent(&fs::read_to_string(&f.path).ok()?));
        for (i, note, file, key, ms) in aides {
            if let Some(note) = self.notes.get(&note).cloned() {
                self.aides.entry(i).or_default().push(Aide { key, note, file, ms });
            }
        }
        for all in self.aides.values_mut().filter(|a| a.len() > MAX_AGENTS) {
            let mut dates: Vec<i64> = all.iter().map(|a| a.ms).collect();
            dates.sort_unstable_by_key(|ms| Reverse(*ms));
            all.retain(|a| a.ms >= dates[MAX_AGENTS - 1]);
            all.truncate(MAX_AGENTS);
        }

        let cards: Vec<Card> = seats.iter().map(|s| s.card.clone()).collect();
        let found = teams(&cards, clock, &|i| seats[i].place.as_ref().map_or(At::Out, |p| p.at.clone()), &|i| self.aides.contains_key(&i));
        let key = |f: &memcore_core::coord::team::Found| match (f.how, seats[f.lead].place.as_ref().map(|p| &p.at)) {
            (How::Family, _) => key_of("family", &seats[f.lead].key),
            (How::Project, Some(At::Home(h))) => key_of("project", h),
            _ => key_of("agents", &seats[f.lead].key),
        };
        self.found = found.into_iter().map(|f| (key(&f), f)).collect();
        self.seats = seats;
    }

    fn key(&self, who: Who) -> &str {
        match who {
            Who::Seat(i) => &self.seats[i].key,
            Who::Aide(i, n) => &self.aides[&i][n].key,
        }
    }
    fn last_ms(&self, who: Who) -> i64 {
        match who {
            Who::Seat(i) => self.seats[i].card.last_ms,
            Who::Aide(i, n) => self.aides[&i][n].ms,
        }
    }
    fn home(&self, i: usize) -> Option<&Place> {
        self.seats[i].place.as_ref().filter(|p| matches!(p.at, At::Home(_)))
    }

    fn is_private(&self, i: usize) -> bool {
        self.seats[i].place.as_ref().is_some_and(|p| p.private)
    }
    /// What the keys stand for, of those that are at work and may be shown.
    fn there(&self) -> HashMap<&str, Who> {
        let mut there: HashMap<&str, Who> = HashMap::new();
        for (i, s) in self.seats.iter().enumerate().filter(|(_, s)| !s.card.archived && s.place.as_ref().is_some_and(|p| p.at != At::Out)) {
            there.insert(&s.key, Who::Seat(i));
        }
        for (i, all) in &self.aides {
            there.extend(all.iter().enumerate().map(|(n, a)| (a.key.as_str(), Who::Aide(*i, n))));
        }
        there
    }
    /// The ones this lead works with.
    fn base(&self, f: &memcore_core::coord::team::Found) -> Vec<Who> {
        let own = self.aides.get(&f.lead).filter(|_| f.how == How::Agents).map_or(0, Vec::len);
        f.members.iter().map(|i| Who::Seat(*i)).chain((0..own).map(|n| Who::Aide(f.lead, n))).collect()
    }

    /// The teams to show: those that are followed, then those to offer, and no conversation in two of them.
    fn drafts<'a>(&self, clock: i64, x: &Around<'a>, leads: &mut HashMap<String, String>) -> Vec<Draft<'a>> {
        let (there, base) = (self.there(), |f: &memcore_core::coord::team::Found| self.base(f));
        let private = |w: Who| matches!(w, Who::Seat(i) | Who::Aide(i, _) if self.is_private(i));
        let taken: HashSet<&[String]> = self.sheets.iter().filter(|s| s.open && !s.home.is_empty()).map(|s| &s.home[..]).collect();
        let free = |i: usize| self.home(i).is_none_or(|p| !taken.contains(&p.comps[..]));
        // The one that was said to lead stays, unless a name says that it is another one.
        let mut first = |key: &str, lead: usize, all: &[Who]| {
            let named = self.seats[lead].card.name.as_deref().is_some_and(says_lead);
            let before = leads.get(key).and_then(|k| there.get(k.as_str())).filter(|w| !named && all.contains(w));
            let lead = if let Some(Who::Seat(i)) = before { *i } else { lead };
            leads.insert(key.to_string(), self.seats[lead].key.clone());
            lead
        };
        let (mut out, mut used): (Vec<Draft>, HashSet<Who>) = (Vec::new(), HashSet::new());
        for row in x.rows.iter().filter(|r| r.followed) {
            let found = self.found.iter().find(|f| f.0 == row.key).map(|f| &f.1);
            let mut all: Vec<Who> = found.map(|f| [Who::Seat(f.lead)].into_iter().chain(base(f)).collect()).unwrap_or_default();
            // The one that had started them is gone: those that were with it are still the team. Side by side, one that is idle for a while too.
            if found.is_none() || row.how == How::Project {
                all.extend(row.members.iter().filter_map(|k| there.get(k.as_str())).filter(|w| found.is_none() || clock - self.last_ms(**w) < DAY_MS));
            }
            all.extend(row.added.iter().filter_map(|k| there.get(k.as_str())));
            let mut once = HashSet::new();
            all.retain(|w| !used.contains(w) && !row.dropped.iter().any(|k| k == self.key(*w)) && once.insert(*w));
            let said = there.get(row.lead.as_str()).copied().filter(|w| all.contains(w));
            let lead = match (said, found) {
                (Some(Who::Seat(i)), _) => i,
                (_, Some(f)) if all.contains(&Who::Seat(f.lead)) => first(&row.key, f.lead, &all),
                _ => match all.iter().find_map(|w| if let Who::Seat(i) = w { Some(*i) } else { None }) {
                    Some(i) => i,
                    None => continue,
                },
            };
            all.retain(|w| *w != Who::Seat(lead) && (private(Who::Seat(lead)) || !private(*w)));
            used.extend(all.iter().copied().chain([Who::Seat(lead)]));
            if free(lead) {
                out.push(Draft { key: row.key.clone(), how: row.how, row: Some(row), lead, members: all });
            }
        }
        // One that is not wanted stays away, and so does any other made of the same ones. With somebody new in it, it is another team; but not
        // the one of a lead that started one more, or that has a new agent.
        let unwanted = |key: &str, how: How, all: &[Who]| {
            let among = |r: &Row| all.iter().map(|w| self.key(*w)).all(|k| k == r.lead || r.members.iter().any(|m| m == k));
            x.rows.iter().filter(|r| !r.followed).any(|r| r.key == key && how != How::Project || among(r))
        };
        for (key, f) in &self.found {
            let mut all: Vec<Who> = [Who::Seat(f.lead)].into_iter().chain(base(f)).collect();
            if all.iter().any(|w| used.contains(w)) || unwanted(key, f.how, &all) || all.iter().all(|w| clock - self.last_ms(*w) >= DAY_MS) || !free(f.lead) {
                continue;
            }
            let lead = if f.how == How::Project { first(key, f.lead, &all) } else { f.lead };
            all.retain(|w| *w != Who::Seat(lead) && (private(Who::Seat(lead)) || !private(*w)));
            if !all.is_empty() {
                used.extend(all.iter().copied().chain([Who::Seat(lead)]));
                out.push(Draft { key: key.clone(), how: f.how, row: None, lead, members: all });
            }
        }
        out
    }

    fn team(&self, d: &Draft, all: &[Draft], clock: i64, x: &Around) -> LiveTeam {
        let (pr, home) = (&x.fence.pr, self.home(d.lead));
        let private = self.seats[d.lead].place.as_ref().is_some_and(|p| p.private);
        let member = |w: Who| self.member(w, private, d.row, clock, x);
        let cfg = home.and_then(|h| x.projects.iter().find(|p| p.1.as_ref().is_ok_and(|r| comps(r) == h.comps))).map(|p| &p.0);
        let label = cfg.map(|p| pr.clean(&p.label)).filter(|l| !l.trim().is_empty());
        let name = home.map(|h| label.unwrap_or_else(|| pr.clean_path(&h.path.file_name().unwrap_or_default().to_string_lossy())));
        let busy = |i: usize| all.iter().any(|d| d.lead == i || d.members.contains(&Who::Seat(i)));
        let mut others: Vec<usize> = match home {
            // One may be private in a project that is not: kept in a worktree that is.
            Some(h) => (0..self.seats.len()).filter(|i| self.home(*i).is_some_and(|p| p.comps == h.comps && (private || !p.private)) && !self.seats[*i].card.archived && clock - self.seats[*i].card.last_ms < DAY_MS && !busy(*i)).collect(),
            None => Vec::new(),
        };
        others.sort_by_key(|i| Reverse(self.seats[*i].card.last_ms));
        others.truncate(MAX_OTHERS);
        let mut others: Vec<LiveMember> = others.into_iter().map(|i| member(Who::Seat(i))).collect();
        others.sort_by_cached_key(|m| (m.name.is_none(), m.name.clone().unwrap_or_default().to_lowercase(), m.key.clone()));
        // `01 · Code`, `02 · Window`: in the order of their names, then the agents in the order they were started.
        let mut agents: Vec<LiveMember> = d.members.iter().map(|w| member(*w)).collect();
        agents.sort_by_cached_key(|m| (m.sub, m.name.clone().filter(|_| !m.sub).unwrap_or_default().to_lowercase(), if m.sub { String::new() } else { m.key.clone() }));
        let mut t = LiveTeam {
            key: d.key.clone(),
            how: d.how,
            project: cfg.map(|p| p.id.clone()),
            project_name: name.filter(|_| !private),
            private,
            folder: home.filter(|_| !private).map(|h| h.path.to_string_lossy().into_owned()),
            title: None,
            lead: member(Who::Seat(d.lead)),
            agents,
            others,
            state: "rest",
            followed: d.row.is_some(),
            updated_ms: 0,
        };
        t.sum_up();
        t
    }

    /// Every conversation that may be the one of a card, with the choices of the user for its team. The teams of the projects that have a card
    /// count here: that card is the one they are looked for.
    fn cast<'a>(&self, x: &Around<'a>) -> Vec<(usize, Maybe, Option<&'a Row>)> {
        let (there, rows) = (self.there(), x.rows);
        let projects: HashSet<Vec<String>> = x.projects.iter().filter_map(|p| p.1.as_ref().ok()).map(|p| comps(p)).collect();
        let name = |w: &Who, row: Option<&Row>| {
            let own = match w {
                Who::Seat(i) => self.seats[*i].card.name.clone(),
                Who::Aide(i, n) => Some(self.aides[i][*n].note.name.clone()),
            };
            [row.and_then(|r| r.names.get(self.key(*w)).cloned()), own].into_iter().flatten().collect::<Vec<_>>().join(" ")
        };
        let (mut leads, mut led): (HashMap<usize, (Vec<Who>, Option<&Row>)>, HashMap<usize, Option<&Row>>) = (HashMap::new(), HashMap::new());
        let mut note = |lead: usize, mut team: Vec<Who>, row: Option<&'a Row>| {
            team.retain(|w| *w != Who::Seat(lead) && !row.is_some_and(|r| r.dropped.iter().any(|k| k == self.key(*w))));
            led.extend(team.iter().filter_map(|w| if let Who::Seat(i) = w { Some((*i, row)) } else { None }));
            leads.insert(lead, (team, row));
        };
        let seat = |k: &String| match there.get(k.as_str()) {
            Some(Who::Seat(i)) => Some(*i),
            _ => None,
        };
        let more = |keys: &[String]| keys.iter().filter_map(|k| there.get(k.as_str()).copied()).collect::<Vec<_>>();
        for (key, f) in &self.found {
            let row = rows.iter().find(|r| r.followed && r.key == *key);
            let mut team = self.base(f);
            team.extend(row.into_iter().flat_map(|r| more(&r.added)));
            let said = row.and_then(|r| seat(&r.lead)).filter(|i| *i == f.lead || team.contains(&Who::Seat(*i)));
            // Side by side, nobody leads until a name or the user says so.
            if f.how != How::Project || said.is_some() || self.seats[f.lead].card.name.as_deref().is_some_and(says_lead) {
                team.push(Who::Seat(f.lead));
                note(said.unwrap_or(f.lead), team, row);
            }
        }
        for row in rows.iter().filter(|r| r.followed && !self.found.iter().any(|f| f.0 == r.key)) {
            if let Some(lead) = seat(&row.lead) {
                note(lead, more(&row.members).into_iter().chain(more(&row.added)).collect(), Some(row));
            }
        }
        let mut all: Vec<usize> = there.values().filter_map(|w| if let Who::Seat(i) = w { Some(*i) } else { None }).filter(|i| self.seats[*i].card.talk.is_some()).collect();
        all.sort_unstable();
        let one = |i: usize| {
            let home = self.home(i);
            let (rank, team, row) = match (leads.get(&i), led.get(&i)) {
                (Some((team, row)), _) => (Rank::Lead, &team[..], *row),
                (_, Some(row)) => (Rank::Mate, &[][..], *row),
                _ => (Rank::Alone, &[][..], None),
            };
            let names: Vec<String> = team.iter().map(|w| name(w, row)).collect();
            let last = team.iter().map(|w| self.last_ms(*w)).chain([self.seats[i].card.last_ms]).max().unwrap_or(0);
            let mut one = Maybe::new(home.map(|p| p.comps.join("\0")), rank, last, &name(&Who::Seat(i), row), &names.iter().map(String::as_str).collect::<Vec<_>>());
            one.known = home.is_some_and(|p| projects.contains(&p.comps));
            (i, one, row)
        };
        all.into_iter().map(one).collect()
    }

    /// The conversation behind each card. A card of a forbidden folder has none, and a private one gives no name.
    fn behind(&self, clock: i64, x: &Around) -> Vec<CardTalk> {
        if self.sheets.is_empty() {
            return Vec::new();
        }
        let cast = self.cast(x);
        let row_of: HashMap<usize, Option<&Row>> = cast.iter().map(|c| (c.0, c.2)).collect();
        let mut said: HashMap<(usize, bool), LiveMember> = HashMap::new();
        let mut out = Vec::new();
        for s in self.sheets.iter().filter(|s| !x.fence.forbids(&s.home)).take(MAX_SHEETS) {
            // What is private is only for the cards of its own project.
            let fits = |i: usize| self.seats[i].place.as_ref().is_some_and(|p| p.at != At::Out && (!p.private || s.private && !s.home.is_empty() && p.comps == s.home));
            let may: Vec<&(usize, Maybe, Option<&Row>)> = cast.iter().filter(|c| fits(c.0)).collect();
            let found = talk_of(&s.sought, &may.iter().map(|c| &c.1).collect::<Vec<_>>(), clock);
            let tile = s.talk.as_ref().and_then(|(ai, id)| self.seats.iter().position(|c| c.card.ai == *ai && c.card.talk.as_ref() == Some(id))).filter(|i| fits(*i));
            let sure = tile.or(found.sure.map(|n| may[n].0));
            let mut all: Vec<usize> = sure.into_iter().chain(found.near.iter().map(|n| may[*n].0)).collect();
            let mut once = HashSet::new();
            all.retain(|i| once.insert(*i));
            all.truncate(MAX_OTHERS + 1);
            let near = all.len();
            all.extend(found.far.iter().map(|n| may[*n].0).filter(|i| once.insert(*i)).take(MAX_FAR));
            let pick = picked(x.picks, &s.key, &s.line).and_then(|k| self.seats.iter().position(|c| c.key == k && c.card.talk.is_some())).filter(|i| fits(*i));
            all.extend(pick.filter(|i| !all.contains(i)));
            let mut one = |i: usize| said.entry((i, s.private)).or_insert_with(|| self.member(Who::Seat(i), s.private, row_of.get(&i).copied().flatten(), clock, x)).clone();
            let mut t = CardTalk {
                card: s.key.clone(), talk: None, others: Vec::new(), chosen: false, likely: false, line: s.line.clone(),
                all: all.into_iter().map(&mut one).collect(), near, found: sure.map(|i| self.seats[i].key.clone()),
            };
            t.settle(x.picks);
            out.push(t);
        }
        out
    }

    /// What the page may ask to open: only what it was shown. An agent inside a conversation opens that one.
    fn goals(&self) -> HashMap<String, Goal> {
        let mut seat: HashMap<&str, usize> = self.seats.iter().enumerate().map(|(i, s)| (s.key.as_str(), i)).collect();
        for (i, all) in &self.aides {
            seat.extend(all.iter().map(|a| (a.key.as_str(), *i)));
        }
        let goal = |m: &LiveMember| {
            let s = &self.seats[*seat.get(m.key.as_str())?];
            let home = s.place.as_ref().map(|p| p.path.clone()).unwrap_or_default();
            Some((m.key.clone(), Goal { ai: s.card.ai, id: s.card.talk.clone()?, file: s.file.clone(), cwd: s.card.cwd.clone(), home }))
        };
        let teams = self.list.iter().flat_map(|t| [&t.lead].into_iter().chain(&t.agents).chain(&t.others));
        teams.chain(self.talks.iter().flat_map(|t| &t.all)).filter_map(goal).collect()
    }

    fn member(&self, who: Who, private: bool, row: Option<&Row>, clock: i64, x: &Around) -> LiveMember {
        let face = |i: usize| self.seats[i].card.talk.as_ref().and_then(|t| x.faces.get(&(self.seats[i].card.ai, t.clone())).copied());
        let (ai, raw, state, last_ms, rest) = match who {
            Who::Seat(i) => {
                let (c, f) = (&self.seats[i].card, face(i));
                let (state, last) = (f.map_or("rest", |f| f.0), c.last_ms.max(f.map_or(0, |f| f.1)));
                // Nobody tells what it does: its last step is taken for finished once nothing is written any more.
                (c.ai, c.name.as_deref(), state, last, if f.is_some() { matches!(state, "done" | "rest") } else { clock - last > QUIET_MS })
            }
            Who::Aide(i, n) => {
                let a = &self.aides[&i][n];
                let works = !a.note.finished && clock - a.ms < AGENT_MS && face(i).is_none_or(|f| f.0 == "doing");
                (Ai::Claude, Some(a.note.name.as_str()), if a.note.finished { "done" } else if works { "doing" } else { "rest" }, a.ms, !works)
            }
        };
        let clean = |s: &str| Some(x.fence.pr.clean(s).trim().chars().take(MAX_TITLE).collect::<String>()).filter(|s| !s.is_empty());
        let own = raw.filter(|_| !private).and_then(clean);
        let key = self.key(who).to_string();
        let given = row.and_then(|r| r.names.get(&key)).and_then(|n| clean(n));
        let track = self.transcript(who).and_then(|(path, _)| self.tracks.get(&path)?.plan.as_ref().map(Plan::steps));
        let steps = track.map(|s| if rest { s.at_rest() } else { s }).filter(|s| s.total > 0);
        LiveMember { name: given.or_else(|| own.clone()), key, ai, state, done: steps.map(|s| s.done), total: steps.map(|s| s.total), last_ms, sub: matches!(who, Who::Aide(..)), archived: matches!(who, Who::Seat(i) if self.seats[i].card.archived), own }
    }
}

// ---------------------------------------------------------------- the worker

impl Worker {
    /// The teams at work, while the page is open.
    pub(super) fn look_for_teams(&mut self, now: i64, s: &Settings, projects: &[(ProjectCfg, Result<PathBuf, &'static str>)]) {
        let sh = self.sh.clone();
        self.teams_gen = sh.teams_gen.load(Ordering::SeqCst); // before the choices are read: one made meanwhile is seen
        let chosen = sh.teams().clone();
        let fence = Coord(sh.clone()).fence(s, &[]);
        let faces = faces_of(&sh.live.faces().sessions);
        let (folders, missions) = (&self.folders.list, &self.missions);
        let fresh = || {
            let store = sh.made().clone();
            (sh.sources(), next::sheets(folders, missions, &store, s))
        };
        self.teams.look(now, &Around { fence: &fence, faces: &faces, rows: &chosen.teams, picks: &chosen.talks, projects, fresh: &fresh });
    }
}

// ---------------------------------------------------------------- the choices of the user

impl Shared {
    pub(super) fn teams(&self) -> MutexGuard<'_, Chosen> {
        self.chosen.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub(super) fn teams_file(&self) -> PathBuf {
        self.data.join("coordination-teams.json")
    }
    #[cfg(not(test))]
    fn sources(&self) -> Sources {
        Sources::now(&self.live)
    }
    /// The tests never look at the conversations of this PC.
    #[cfg(test)]
    fn sources(&self) -> Sources {
        let none = || Sources { claude: self.live.lock().paths.projects.clone(), codex: None, app: Vec::new(), home: None, temp: std::env::temp_dir().join("none"), busy: HashSet::new() };
        self.places.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_else(none)
    }
}

/// Room for one more team: one that is not wanted goes first, then one that is not there any more.
pub(super) fn make_room(rows: &mut Vec<Row>, shown: &[LiveTeam]) -> Result<(), &'static str> {
    if rows.len() < MAX_ROWS {
        return Ok(());
    }
    let oldest = |which: &dyn Fn(&Row) -> bool| rows.iter().enumerate().filter(|(_, r)| which(r)).min_by_key(|(_, r)| r.since_ms).map(|(i, _)| i);
    let i = oldest(&|r| !r.followed).or_else(|| oldest(&|r| !shown.iter().any(|t| t.key == r.key))).ok_or("full")?;
    rows.remove(i);
    Ok(())
}

fn choose(rows: &mut Vec<Row>, shown: &[LiveTeam], t: &LiveTeam, followed: bool) -> Result<(), &'static str> {
    let before = rows.iter().position(|r| r.key == t.key).map(|i| rows.remove(i));
    make_room(rows, shown)?;
    rows.push(Row { key: t.key.clone(), how: t.how, followed, lead: t.lead.key.clone(), members: t.keys(), since_ms: now_ms(), ..before.unwrap_or_default() });
    Ok(())
}

impl Coord {
    /// Changes what is kept of a team the page shows, and the team itself so that the page sees it at once. No conversation is read, and the
    /// only files written are this app's own. `change` gives the settings that go with its choice, when they change too.
    fn on_team(&self, key: &str, change: impl FnOnce(&mut Vec<LiveTeam>, usize, &mut Vec<Row>) -> Result<Option<Settings>, &'static str>) -> Result<Snapshot, String> {
        let sh = &self.0;
        let _one = sh.set_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut list = sh.st().body.teams.clone();
        let i = list.iter().position(|t| t.key == key).ok_or("gone")?;
        let mut next = sh.teams().clone();
        let more = change(&mut list, i, &mut next.teams)?;
        self.keep_choices(next, more, |body| body.teams = list)
    }

    /// Writes these choices, and the settings that go with them, then shows what comes of them. All or nothing: both files are written, the
    /// settings first, before anything changes here, and the settings go back to what they were when the choices cannot be. Called with
    /// `set_lock` held.
    fn keep_choices(&self, next: Chosen, more: Option<Settings>, show: impl FnOnce(&mut Body)) -> Result<Snapshot, String> {
        let sh = &self.0;
        let before = if more.is_some() { Some(self.settings_now().map_err(|_| "not_saved")?) } else { None };
        if let Some(s) = &more {
            self.save(s).map_err(|_| "not_saved")?;
        }
        if let Err(e) = save_json(&sh.teams_file(), &next) {
            log(&format!("coordination: teams not saved: {e}"));
            if let Some(s) = &before {
                let _ = self.save(s);
            }
            return Err("not_saved".into());
        }
        *sh.teams() = next;
        {
            let mut st = sh.st();
            sh.teams_gen.fetch_add(1, Ordering::SeqCst); // a round that read the choices before this one keeps its list to itself
            show(&mut st.body);
        }
        if let Some(s) = more {
            self.take(s, true);
        }
        Ok(self.changed(false)) // the next round comes at once
    }

    /// The settings with the folder of this team among the projects, without letters, as a coordination adds it: the file that its AI is asked
    /// for is looked for there, and nowhere else. One inside a project is added too: only the follow-up of the project itself is read with it,
    /// and what is in the inner one belongs to the inner one. `None`: it is a project already, or it cannot be one. Nothing is added inside a
    /// private project, whose folders are not even known here, and a team that works in no project has no folder.
    fn with_folder(&self, t: &LiveTeam) -> Result<Option<Settings>, &'static str> {
        let (s, sure) = self.settings_now().map_or_else(|_| (self.0.st().settings.clone(), false), |s| (s, true));
        let Some(folder) = &t.folder else { return Ok(None) };
        // As it is now: it may be gone since the last look, or lead somewhere else.
        let (at, c) = (PathBuf::from(folder), components(folder));
        if !plain_dir(&at) || !resolve_dir(folder).is_ok_and(|d| comps(&d) == c) {
            return Ok(None);
        }
        let (f, projects) = (self.fence(&s, &[]), denied_comps(&s.projects.iter().map(|p| p.path.clone()).collect::<Vec<_>>()));
        let out = f.forbids(&c) || f.is_private(&c) || f.says_private(&c) || hits_denied(&at, &denied_comps(&s.denied)); // around a forbidden one, nothing would be read
        if out || projects.contains(&c) || c == made::root_of(&s) || s.projects.len() >= MAX_PROJECTS {
            return Ok(None);
        }
        if !sure {
            return Err("not_saved"); // a file that cannot be read is not written over
        }
        let name = at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(Some(made::with_project(&s, &name, &at, false)))
    }

    /// The conversation of this card from now on, and of the missions that follow it: one of those the page shows for it. `None`: the app looks
    /// for it again.
    pub fn choose_talk(&self, card: &str, key: Option<&str>) -> Result<Snapshot, String> {
        let sh = &self.0;
        let _one = sh.set_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut list = sh.st().body.talks.clone();
        let t = list.iter().find(|t| t.card == card).ok_or("gone")?;
        if key.is_some_and(|k| !t.all.iter().any(|m| m.key == k)) {
            return Err("gone".into());
        }
        let mut next = sh.teams().clone();
        pick(&mut next.talks, card, &t.line, key);
        list.iter_mut().for_each(|t| t.settle(&next.talks));
        self.keep_choices(next, None, |body| body.talks = list)
    }

    /// Opens the conversation this key stands for, in the app of its AI. Only one the page was shown, and looked at again: its folder may be
    /// forbidden since, and its file gone. Nothing is written in it.
    pub(super) fn open_talk(&self, door: &dyn Door, key: &str) -> Result<Opened, &'static str> {
        let (goal, s) = {
            let st = self.0.st();
            (st.body.goals.get(key).cloned().ok_or("gone")?, st.settings.clone())
        };
        let f = self.fence(&s, &[]);
        if Hidden::new(&f).why(&goal.cwd).0 || f.forbids(&comps(&goal.home)) || goal.file.as_ref().is_some_and(|p| !p.is_file()) {
            return Err("gone");
        }
        // A worktree may be gone by now; its conversation is not.
        let cwd = PathBuf::from(&goal.cwd);
        let none = goal.home.as_os_str().is_empty();
        let dir = if none || resolve_dir(&goal.cwd).is_ok() { cwd.clone() } else { goal.home.clone() };
        let at = if none { cwd } else { goal.home };
        show(&self.0.sources().app, door, goal.ai, &goal.id, &at, &dir)
    }

    /// The same for a team that is followed. Who is in it now is kept with it.
    fn on_followed(&self, key: &str, change: impl FnOnce(&mut LiveTeam, &mut Row) -> Result<(), &'static str>) -> Result<Snapshot, String> {
        self.on_team(key, |list, i, rows| {
            let r = rows.iter_mut().find(|r| r.key == key && r.followed).ok_or("gone")?;
            change(&mut list[i], r)?;
            list[i].sum_up();
            r.members = list[i].keys();
            Ok(None)
        })
    }

    /// Its folder becomes a project when it can: see `with_folder`. When it cannot, the team is followed all the same.
    pub fn follow_team(&self, key: &str) -> Result<Snapshot, String> {
        self.on_team(key, |list, i, rows| {
            if list[i].followed {
                return Ok(None);
            }
            choose(rows, list, &list[i], true)?;
            list[i].followed = true;
            let more = self.with_folder(&list[i])?;
            if let Some(p) = more.as_ref().and_then(|s| s.projects.last()) {
                let folder = list[i].folder.clone();
                list.iter_mut().filter(|t| t.folder == folder).for_each(|t| t.project = Some(p.id.clone()));
            }
            Ok(more)
        })
    }

    pub fn ignore_team(&self, key: &str) -> Result<Snapshot, String> {
        self.on_team(key, |list, i, rows| {
            choose(rows, list, &list[i], false)?;
            list.remove(i);
            Ok(None)
        })
    }

    pub fn leave_team(&self, key: &str) -> Result<Snapshot, String> {
        self.on_team(key, |list, i, rows| {
            let n = rows.iter().position(|r| r.key == key && r.followed).ok_or("gone")?;
            rows.remove(n);
            list[i].followed = false;
            Ok(None)
        })
    }

    /// An empty name gives back the one it had.
    pub fn name_teammate(&self, team: &str, member: &str, name: &str) -> Result<Snapshot, String> {
        let s = self.0.st().settings.clone();
        let name = short(&self.0.privacy(&s).clean(name));
        self.on_followed(team, |t, r| {
            let m = [&mut t.lead].into_iter().chain(&mut t.agents).find(|m| m.key == member).ok_or("gone")?;
            if name.is_empty() {
                r.names.remove(member);
                m.name = m.own.clone();
            } else {
                r.names.insert(member.to_string(), name.clone());
                m.name = Some(name);
            }
            Ok(())
        })
    }

    pub fn add_teammate(&self, team: &str, other: &str) -> Result<Snapshot, String> {
        self.on_followed(team, |t, r| {
            let i = t.others.iter().position(|m| m.key == other).ok_or("gone")?;
            if t.agents.len() + 1 >= MAX_KEYS {
                return Err("refused"); // `full` is for the list of teams
            }
            r.dropped.retain(|k| k != other);
            r.added.retain(|k| k != other);
            r.added.push(other.to_string());
            t.agents.push(t.others.remove(i));
            Ok(())
        })
    }

    pub fn drop_teammate(&self, team: &str, member: &str) -> Result<Snapshot, String> {
        self.on_followed(team, |t, r| {
            if t.lead.key == member {
                return Err("refused"); // another one has to lead first
            }
            let i = t.agents.iter().position(|m| m.key == member).ok_or("gone")?;
            r.added.retain(|k| k != member);
            r.dropped.retain(|k| k != member);
            r.dropped.push(member.to_string());
            if r.dropped.len() > MAX_KEYS {
                r.dropped.remove(0);
            }
            r.names.remove(member);
            let mut m = t.agents.remove(i);
            m.name = m.own.clone();
            if !m.sub {
                t.others.push(m);
            }
            Ok(())
        })
    }

    pub fn lead_team(&self, team: &str, member: &str) -> Result<Snapshot, String> {
        self.on_followed(team, |t, r| {
            if t.lead.key == member {
                return Ok(());
            }
            let m = t.agents.iter_mut().find(|m| m.key == member).ok_or("gone")?;
            if m.sub {
                return Err("refused");
            }
            std::mem::swap(&mut t.lead, m);
            r.lead = member.to_string();
            Ok(())
        })
    }
}

async fn apart<T: Send + 'static>(coord: &Coord, work: impl FnOnce(&Coord) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let c = coord.clone();
    tauri::async_runtime::spawn_blocking(move || work(&c)).await.map_err(|_| "busy".to_string())?
}

/// A card for this team from now on. Errors of these commands: `gone`, `full`, `refused`, `not_saved`.
#[tauri::command]
pub async fn follow_team(coord: tauri::State<'_, Coord>, key: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.follow_team(&key)).await
}

/// It is not offered any more.
#[tauri::command]
pub async fn ignore_team(coord: tauri::State<'_, Coord>, key: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.ignore_team(&key)).await
}

#[tauri::command]
pub async fn leave_team(coord: tauri::State<'_, Coord>, key: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.leave_team(&key)).await
}

/// The name this app shows; the conversation keeps its own.
#[tauri::command]
pub async fn name_teammate(coord: tauri::State<'_, Coord>, team: String, member: String, name: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.name_teammate(&team, &member, &name)).await
}

#[tauri::command]
pub async fn add_teammate(coord: tauri::State<'_, Coord>, team: String, other: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.add_teammate(&team, &other)).await
}

#[tauri::command]
pub async fn drop_teammate(coord: tauri::State<'_, Coord>, team: String, member: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.drop_teammate(&team, &member)).await
}

/// Whose steps are the bar of the card.
#[tauri::command]
pub async fn lead_team(coord: tauri::State<'_, Coord>, team: String, member: String) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.lead_team(&team, &member)).await
}

/// Shows a conversation of the page in its app. Errors: `gone`, `no_app`, `not_in_app`, `failed`.
#[tauri::command]
pub async fn open_talk(app: tauri::AppHandle, coord: tauri::State<'_, Coord>, key: String) -> Result<Opened, String> {
    apart(&coord, move |c| c.open_talk(&Desktop(app), &key).map_err(String::from)).await
}

/// The conversation of a card; without a key, the app finds it again by itself. Errors: `gone`, `not_saved`.
#[tauri::command]
pub async fn choose_talk(coord: tauri::State<'_, Coord>, card: String, key: Option<String>) -> Result<Snapshot, String> {
    apart(&coord, move |c| c.choose_talk(&card, key.as_deref())).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_needs_the_files_of_the_app_is_read_again_when_there_was_no_time_for_them() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |n: &str| tmp.path().join(n);
        let (id, home) = ("00000001-1111-4222-8333-444455556666", at("Atlas").to_string_lossy().into_owned());
        let log = at("projects").join(memcore_core::faces::project_slug(&home)).join(format!("{id}.jsonl"));
        let card = at("app").join("acc").join("org").join("local_1.json");
        // It is kept for one folder and names another one: only the app says where it is.
        let says = serde_json::json!({ "cwd": at("Other").to_string_lossy(), "entrypoint": "cli" });
        let keeps = serde_json::json!({ "sessionId": "local_1", "cliSessionId": id, "title": "Shown", "cwd": home, "lastActivityAt": now_ms() });
        for (p, v) in [(&log, says), (&card, keeps)] {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, format!("{v}\n")).unwrap();
        }
        let (ask, roots, end) = ([seen(log.clone()).unwrap()], [at("app")], Instant::now() + LOOK_TIME);
        let read = |w: &mut Watch, until: Instant| {
            w.read_logs(&ask, &HashSet::new(), &AppFiles::new(&roots, until), end);
            (w.reads, w.logs.get(&log).map(|l| l.cwd.clone()))
        };
        let mut w = Watch::default();
        assert_eq!(read(&mut w, Instant::now()), (1, None), "no time for them");
        assert_eq!(read(&mut w, end), (2, Some(home.clone())));
        assert_eq!(read(&mut w, Instant::now()), (2, Some(home)), "what is known stays");
        // With time for all of them, one that says nothing is not read each time.
        fs::remove_file(&card).unwrap();
        let mut w = Watch::default();
        assert_eq!([read(&mut w, end), read(&mut w, end)], [(1, None), (1, None)]);
    }
}
