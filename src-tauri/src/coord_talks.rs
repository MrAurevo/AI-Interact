//! Going on with a project that is already there: the projects that have conversations with Claude or Codex, the conversations of one of
//! them, and opening one in its app (`ui/coordination/start-dialog.js`, `board.js`). On the user's action only, never in the background; the
//! files of Claude and Codex are only read, a few kilobytes at each end, and nothing is kept. A title, a date and a folder are all that
//! leaves this module. What the bytes mean, and the links, are in `memcore_core::talks`.
use super::folders::FOLDER;
use super::made::{place_of, project_above, project_for, root_of};
use super::*;
use crate::commands::FaceDto;
use memcore_core::faces::API_ERROR;
use memcore_core::health::is_local_disk;
use memcore_core::projtree::is_scratch;
use memcore_core::sessions::split_agent;
use memcore_core::talks::{self, Ai, AppTalk, CodexHead, Shell, Start, Talk};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri_plugin_opener::OpenerExt;

const MAX_LISTED: usize = 100;
const MAX_TALKS: usize = 60;
/// Transcripts looked at, the latest first.
const MAX_FILES: usize = 4_000;
/// What is read at the start of a transcript: most say all there is to know at once, a few begin with a picture.
const CLAUDE_HEAD: [u64; 3] = [16 << 10, 64 << 10, 256 << 10];
pub(super) const CODEX_HEAD: [u64; 3] = [64 << 10, 256 << 10, 1 << 20];
pub(super) const TAIL: u64 = 64 << 10;
/// What is read at the end of one for its date: a last line may hold a whole picture.
const LAST: [u64; 2] = [TAIL, 1 << 20];
const DAY_MS: i64 = 86_400_000;
pub(super) const MAX_INDEX: u64 = 8 << 20;
/// Files read at the same time: the first look at them is mostly spent waiting for each one to open.
const READERS: usize = 6;
pub(super) const LOOK_TIME: Duration = Duration::from_secs(8);
const RESUME_TIME: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub path: String,
    pub name: String,
    /// The date of its latest conversation; `None` for a project of the settings that has none.
    pub last_ms: Option<i64>,
    /// A forbidden folder is inside it: a new follow-up cannot be kept there.
    pub around: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Projects {
    pub projects: Vec<Listed>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Talks {
    /// The folder that was looked at, links resolved.
    pub folder: String,
    pub private: bool,
    pub talks: Vec<Talk>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opened {
    /// The message is in the conversation already: it only has to be sent.
    pub filled: bool,
    /// It is archived in the Claude app: it has to be taken out of there before anything can be written in it.
    pub archived: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    /// Ready to paste in a terminal; "" when the program of this AI is not on this PC.
    pub command: String,
}

/// Where the conversations are kept on this PC, and the places that are never a project.
#[derive(Clone)]
pub struct Sources {
    /// `~/.claude/projects`
    pub claude: PathBuf,
    /// `~/.codex`
    pub codex: Option<PathBuf>,
    /// The files of the Claude app.
    pub app: Vec<PathBuf>,
    pub home: Option<PathBuf>,
    pub temp: PathBuf,
    /// The conversations an AI is at work in, as the faces show it.
    pub busy: HashSet<(Ai, String)>,
}
impl Sources {
    pub(super) fn now(live: &Live) -> Sources {
        let home = super::crew::home();
        let codex = std::env::var_os("CODEX_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| home.as_ref().map(|h| h.join(".codex")));
        // On its own line: the lock would be kept to the end of the whole expression, and `faces` takes the same one.
        let claude = live.lock().paths.projects.clone();
        Sources { claude, codex, app: crate::control::roots_now(), home, temp: std::env::temp_dir(), busy: at_work(live.faces().sessions) }
    }
}

/// Somebody is at work there: a turn has begun and is not over, a question asked to the user included.
pub(super) fn at_work(faces: Vec<FaceDto>) -> HashSet<(Ai, String)> {
    let works = |s: &FaceDto| !matches!(s.state.as_str(), "idle" | "done" | "sleep") && !(s.state == "error" && s.detail == API_ERROR);
    faces.iter().filter(|s| works(s)).filter_map(|s| match split_agent(&s.id) {
        (None, id) => Some((Ai::Claude, id.to_string())),
        (Some("codex"), id) => Some((Ai::Codex, id.to_string())),
        _ => None,
    }).collect()
}

/// What must stay out: the forbidden folders, and what is private.
pub(super) struct Fence {
    /// The central folder of the settings: see `project_above`.
    root: Vec<String>,
    denied: Vec<Vec<String>>,
    private: Vec<Vec<String>>,
    words: Vec<String>,
    pub(super) pr: Privacy,
}
impl Fence {
    /// The project a folder is about: see `project_above`.
    pub(super) fn project(&self, folder: PathBuf) -> PathBuf {
        project_above(folder, &self.root)
    }
    pub(super) fn forbids(&self, folder: &[String]) -> bool {
        in_denied(folder, &self.denied)
    }
    pub(super) fn is_private(&self, folder: &[String]) -> bool {
        in_denied(folder, &self.private)
    }
    fn is_out(&self, folder: &[String]) -> bool {
        self.forbids(folder) || self.is_private(folder)
    }
    /// A private word in the name of the folder, or as the whole name of a folder around it.
    pub(super) fn says_private(&self, folder: &[String]) -> bool {
        folder.last().is_some_and(|n| self.pr.found(n).iter().any(|f| f.kind == "private")) || self.words.iter().any(|w| folder.contains(w))
    }
}

/// The same for the folders named in the conversations: as they are written there, and where their links lead. Each one is looked at once.
pub(super) struct Hidden<'a> {
    f: &'a Fence,
    /// Forbidden, private.
    known: RefCell<HashMap<String, (bool, bool)>>,
}
impl<'a> Hidden<'a> {
    pub(super) fn new(f: &'a Fence) -> Hidden<'a> {
        Hidden { f, known: RefCell::default() }
    }
    /// Whether it is forbidden, and whether it is private.
    pub(super) fn why(&self, raw: &str) -> (bool, bool) {
        let look = || {
            let both = [Some(components(raw)), resolve_dir(raw).ok().map(|d| comps(&d))];
            let any = |is: &dyn Fn(&[String]) -> bool| both.iter().flatten().any(|c| is(c));
            (any(&|c| self.f.forbids(c)), any(&|c| self.f.is_private(c)))
        };
        *self.known.borrow_mut().entry(raw.to_string()).or_insert_with(look)
    }
    fn has(&self, raw: &str) -> bool {
        let (forbidden, private) = self.why(raw);
        forbidden || private
    }
    fn any(&self, all: &[String]) -> bool {
        all.iter().any(|raw| self.has(raw))
    }
}

// ---------------------------------------------------------------- reading

/// A plain file, its size and its date; a link is not followed, and a writer is never blocked.
pub(super) fn open_plain(path: &Path) -> Option<(File, u64)> {
    let f = open_safe(path).ok()?;
    let m = f.metadata().ok()?;
    (m.is_file() && !is_link(&m)).then_some((f, m.len()))
}

/// It is there, and cannot be read right now: another program keeps it for itself.
fn is_held(path: &Path) -> bool {
    open_safe(path).and_then(|mut f| f.read(&mut [0])).is_err() && fs::symlink_metadata(path).is_ok()
}

/// Reads the start of a file, further at each step until `look` finds what it wants. It is told when there is nothing more to come.
pub(super) fn at_start<T>(path: &Path, steps: &[u64], look: &mut dyn FnMut(&[u8], bool) -> Option<T>) -> Option<T> {
    let (mut f, _) = open_plain(path)?;
    let mut bytes = Vec::new();
    for (n, upto) in steps.iter().enumerate() {
        f.by_ref().take(upto - bytes.len() as u64).read_to_end(&mut bytes).ok()?;
        let last = (bytes.len() as u64) < *upto || n + 1 == steps.len();
        match look(&bytes, last) {
            None if !last => {}
            found => return found,
        }
    }
    None
}

pub(super) fn at_end(path: &Path, size: u64) -> Option<Vec<u8>> {
    let (mut f, len) = open_plain(path)?;
    f.seek(SeekFrom::Start(len.saturating_sub(size))).ok()?;
    let mut bytes = Vec::new();
    f.take(size).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// When something was last said in this transcript, else the date of its file. One that is still to come is not believed.
pub(super) fn said_at(path: &Path, file_ms: i64) -> i64 {
    LAST.iter().find_map(|size| talks::last_said(&at_end(path, *size)?)).filter(|ms| *ms <= now_ms() + DAY_MS).unwrap_or(file_ms)
}

/// The folders and the files of a folder, links left out.
pub(super) fn inside(dir: &Path) -> impl Iterator<Item = (Metadata, PathBuf, String)> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let m = e.metadata().ok().filter(|m| !is_link(m))?;
        Some((m, e.path(), e.file_name().to_string_lossy().into_owned()))
    })
}

/// A transcript of Claude: its date, its file, its identifier and the name of the folder it is kept in.
pub(super) struct Transcript {
    pub ms: i64,
    pub path: PathBuf,
    pub id: String,
    pub slug: String,
}

/// The transcripts of Claude, the latest first. Those of its agents are one level further, or have another name.
pub(super) fn transcripts(root: &Path, id: Option<&str>) -> Vec<Transcript> {
    let mut out = Vec::new();
    for (_, dir, slug) in inside(root).filter(|(m, _, n)| m.is_dir() && !is_scratch(n)) {
        out.extend(inside(&dir).filter(|(m, _, _)| m.is_file()).filter_map(|(m, path, name)| {
            let own = name.strip_suffix(".jsonl").filter(|n| talks::is_session_id(n) && id.is_none_or(|i| i == *n))?.to_string();
            Some(Transcript { ms: mtime_ms(&m), path, id: own, slug: slug.clone() })
        }));
    }
    out.sort_by_key(|t| Reverse(t.ms));
    out
}

/// What the Claude app knows of its conversations, by their identifier. Read once, and only when it is needed.
pub(super) struct AppFiles<'a> {
    roots: &'a [PathBuf],
    end: Instant,
    /// With `true` when there was no time to read them all.
    all: OnceLock<(HashMap<String, AppTalk>, bool)>,
}
impl<'a> AppFiles<'a> {
    pub(super) fn new(roots: &'a [PathBuf], end: Instant) -> AppFiles<'a> {
        AppFiles { roots, end, all: OnceLock::new() }
    }
    fn get(&self, id: &str) -> Option<&AppTalk> {
        let read = || {
            #[cfg(test)]
            APP_READS.lock().unwrap().extend(self.roots.first().cloned());
            let (files, mut time) = (crate::control::app_files(self.roots).collect::<Vec<_>>(), Patience::new(self.end));
            let all = at_once(&files, &mut time, |p| talks::app_talk(&fs::read_to_string(p).ok()?));
            let mut kept: HashMap<String, AppTalk> = HashMap::new();
            // Kept by two accounts: the one used last, as when it is opened (`control::app_place`).
            for a in all.into_iter().flatten() {
                if kept.get(&a.cli_session_id).is_none_or(|k| a.used() > k.used()) {
                    kept.insert(a.cli_session_id.clone(), a);
                }
            }
            (kept, time.more)
        };
        self.all.get_or_init(read).0.get(id)
    }
    fn more(&self) -> bool {
        self.all.get().is_some_and(|a| a.1)
    }
    /// Time ran out while they were read: one that was not found may be in those that are left.
    pub(super) fn late(&self) -> bool {
        self.more() && Instant::now() >= self.end
    }
}

/// For the tests: where the files of the Claude app were each time all of them were read.
#[cfg(test)]
pub(super) static APP_READS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// What a transcript of Claude says of itself.
pub(super) struct Head {
    /// The folder it is kept for.
    pub cwd: String,
    /// The other ones it speaks of: where it was before it was carried on here.
    pub others: Vec<String>,
    /// `None`: started by a program.
    pub from: Option<Start>,
    /// When something was last said in it.
    pub ms: i64,
}

/// Its start says it all, unless it was carried on from another folder: then its end does, and then the Claude app. One whose start names
/// no folder is left out: it may come from a private one, and nothing would say so.
pub(super) fn claude_head(t: &Transcript, app: &AppFiles) -> Option<Head> {
    let mine = |all: &[String]| all.iter().position(|c| talks::kept_as(c, &t.slug));
    let (mut all, mut entry) = at_start(&t.path, &CLAUDE_HEAD, &mut |b, last| {
        let (all, entry) = (talks::claude_folders(b), talks::claude_entry(b));
        let enough = mine(&all).is_some() && (entry.is_some() || b.len() as u64 >= CLAUDE_HEAD[1]);
        (enough || last).then_some((all, entry))
    })?;
    if all.is_empty() {
        return None;
    }
    if mine(&all).is_none() {
        let end = at_end(&t.path, TAIL).unwrap_or_default();
        all.extend(talks::claude_folders(&end));
        entry = entry.or_else(|| talks::claude_entry(&end));
    }
    if mine(&all).is_none() {
        all.extend(app.get(&t.id).and_then(|a| a.cwd.clone()));
    }
    let cwd = all.remove(mine(&all)?);
    let from = talks::claude_start(entry.as_deref());
    Some(Head { cwd, others: all, ms: from.map_or(t.ms, |_| said_at(&t.path, t.ms)), from })
}

/// The threads of Codex, the latest first: `sessions/2026/12/31/rollout-….jsonl`. The archived ones are kept elsewhere.
pub(super) fn rollouts(codex: &Path) -> Vec<(i64, PathBuf)> {
    fn walk(dir: &Path, deep: usize, out: &mut Vec<(i64, PathBuf)>) {
        for (m, path, name) in inside(dir) {
            if m.is_dir() && deep > 0 {
                walk(&path, deep - 1, out);
            } else if m.is_file() && name.starts_with("rollout-") && name.ends_with(".jsonl") {
                out.push((mtime_ms(&m), path));
            }
        }
    }
    let (mut out, top) = (Vec::new(), codex.join("sessions"));
    if super::folders::plain_dir(&top) {
        walk(&top, 3, &mut out);
    }
    out.sort_by_key(|r| Reverse(r.0));
    out
}

/// With the date of what was last said in it.
fn codex_head(path: &Path, file_ms: i64) -> Option<(CodexHead, i64)> {
    let head = at_start(path, &CODEX_HEAD, &mut |b, last| {
        let end = b.iter().position(|c| *c == b'\n').or(last.then_some(b.len()))?;
        Some(talks::codex_head(&b[..end]))
    })??;
    Some((head, said_at(path, file_ms)))
}

/// Ends a look that takes too long, or that has too much to go through: what was found is given, and it is said that there is more.
pub(super) struct Patience {
    end: Instant,
    left: usize,
    more: bool,
}
impl Patience {
    pub(super) fn new(end: Instant) -> Patience {
        Patience { end, left: MAX_FILES, more: false }
    }
    /// One for each AI: many conversations with the first never hide those with the second.
    pub(super) fn shares(end: Instant, both: bool) -> [Patience; 2] {
        let now = Instant::now();
        let half = if both { now + end.saturating_duration_since(now) / 2 } else { end };
        [Patience::new(half), Patience::new(end)]
    }
}

/// Reads several files at once, in the order they are given: `None` for one that says nothing, or that was left for want of time.
pub(super) fn at_once<T: Sync, R: Send>(all: &[T], time: &mut Patience, read: impl Fn(&T) -> Option<R> + Sync) -> Vec<Option<R>> {
    let some = &all[..all.len().min(time.left)];
    time.left -= some.len();
    let (next, seen) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let out = Mutex::new(all.iter().map(|_| None).collect::<Vec<Option<R>>>());
    let hand = || {
        while let Some((n, x)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, some.get(n)?))).filter(|_| Instant::now() < time.end) {
            let got = read(x);
            seen.fetch_add(1, Ordering::Relaxed);
            out.lock().unwrap_or_else(|e| e.into_inner())[n] = got;
        }
    };
    // One that fails badly fails the whole look: the scope passes it on.
    std::thread::scope(|s| (0..READERS.min(some.len())).for_each(|_| drop(s.spawn(hand))));
    time.more |= seen.into_inner() < all.len();
    out.into_inner().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------- the projects

pub(super) fn projects_at(f: &Fence, set: &[ProjectCfg], src: &Sources, end: Instant) -> Projects {
    let threads = src.codex.as_deref().map(rollouts).unwrap_or_default();
    let [mut time, mut later] = Patience::shares(end, !threads.is_empty());
    let (app, hidden) = (AppFiles::new(&src.app, end), Hidden::new(f));
    // A folder as it is written in a transcript, and a date.
    let mut seen: HashMap<String, Option<i64>> = HashMap::new();
    let mut note = |folder: &str, ms: Option<i64>| {
        let at = seen.entry(folder.to_string()).or_default();
        *at = (*at).max(ms);
    };
    let files = transcripts(&src.claude, None);
    for h in at_once(&files, &mut time, |t| claude_head(t, &app)) {
        if let Some(h) = h.filter(|h| h.from.is_some() && !hidden.has(&h.cwd) && !hidden.any(&h.others)) {
            note(talks::owner_of(&h.cwd).0, Some(h.ms));
        }
    }
    for h in at_once(&threads, &mut later, |(ms, path)| codex_head(path, *ms)) {
        if let Some((h, ms)) = h.filter(|(h, _)| !hidden.has(&h.cwd)) {
            note(talks::owner_of(&h.cwd).0, Some(ms));
        }
    }
    set.iter().filter(|p| !p.private).for_each(|p| note(&p.path, None));

    let real = |p: &Path| resolve_dir(&p.to_string_lossy()).map(|d| comps(&d)).ok();
    let (home, temp) = (src.home.as_deref().and_then(real), real(&src.temp));
    let mut all: HashMap<Vec<String>, Listed> = HashMap::new();
    for (raw, ms) in seen {
        if is_scratch(&raw) || f.is_out(&components(&raw)) {
            continue;
        }
        let Ok(at) = resolve_dir(&raw).map(|at| project_above(at, &f.root)) else { continue };
        let c = comps(&at);
        if at.parent().is_none() || home.as_ref() == Some(&c) || temp.as_ref().is_some_and(|t| c.starts_with(t)) || f.is_out(&c) || f.says_private(&c) {
            continue;
        }
        let path = at.to_string_lossy().into_owned();
        let one = all.entry(place_of(&path)).or_insert_with(|| {
            let label = set.iter().find(|p| !p.private && resolve_dir(&p.path).is_ok_and(|d| comps(&d) == c)).map(|p| f.pr.clean(&p.label));
            let name = label.filter(|l| !l.trim().is_empty()).unwrap_or_else(|| f.pr.clean_path(&at.file_name().unwrap_or_default().to_string_lossy()));
            Listed { path, name, last_ms: None, around: hits_denied(&at, &f.denied) }
        });
        one.last_ms = one.last_ms.max(ms);
    }
    let mut projects: Vec<Listed> = all.into_values().collect();
    projects.sort_by(|a, b| b.last_ms.cmp(&a.last_ms).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())).then_with(|| a.path.cmp(&b.path)));
    let more = time.more || later.more || app.more() || projects.len() > MAX_LISTED;
    projects.truncate(MAX_LISTED);
    Projects { projects, more }
}

// ---------------------------------------------------------------- the conversations of a project

/// A conversation of this folder, with the folder it was started in and its transcript.
struct Found {
    talk: Talk,
    cwd: String,
    file: PathBuf,
}

/// The conversations of `folder` (links resolved) or of one of its worktrees, the latest first, without their titles, and whether there may
/// be more of them. `only`: this one and no other. One that was carried on from a folder to keep out stays out with it: it speaks of it.
fn gather(folder: &Path, f: &Fence, src: &Sources, app: &AppFiles, only: Option<(Ai, &str)>, end: Instant) -> (Vec<Found>, bool) {
    let (shown, here, hidden) = (folder.to_string_lossy(), place_of(&folder.to_string_lossy()), Hidden::new(f));
    let mut known: HashMap<String, bool> = HashMap::new();
    let mut same = |raw: &str| *known.entry(raw.to_string()).or_insert_with(|| place_of(raw) == here || resolve_dir(raw).is_ok_and(|d| place_of(&d.to_string_lossy()) == here));
    // The folder of its follow-up is part of it, unless that is the central folder of the settings.
    let follow_up = folder.join(FOLDER);
    let follow_up = Some(place_of(&follow_up.to_string_lossy())).filter(|_| comps(&follow_up) != f.root);
    // The name of the worktree, "" in the folder itself; `None`: it is about another folder.
    let mut sub_of = |cwd: &str| {
        let (owner, sub) = talks::owner_of(cwd);
        if hidden.has(cwd) {
            None
        } else if same(cwd) || follow_up.as_ref() == Some(&place_of(cwd)) {
            Some(String::new())
        } else {
            (!sub.is_empty() && same(owner)).then(|| f.pr.clean_path(sub))
        }
    };
    let wanted = |ai: Ai| only.is_none_or(|o| o.0 == ai);
    let threads = src.codex.as_deref().filter(|_| wanted(Ai::Codex)).map(rollouts).unwrap_or_default();
    let [mut time, mut later] = Patience::shares(end, !threads.is_empty());
    let mut out = Vec::new();
    // The one that is looked for is there, and could not be read.
    let held = AtomicBool::new(false);
    let unread = |path: &Path| held.fetch_or(is_held(path), Ordering::Relaxed);
    if wanted(Ai::Claude) {
        let mut read = |some: Vec<Transcript>| -> Vec<(Transcript, Head)> {
            let heads = at_once(&some, &mut time, |t| {
                let head = claude_head(t, app);
                if only.is_some() && head.is_none() {
                    unread(&t.path);
                }
                head
            });
            some.into_iter().zip(heads).filter_map(|(t, h)| Some((t, h?))).collect()
        };
        let (near, far): (Vec<_>, Vec<_>) = transcripts(&src.claude, only.map(|o| o.1)).into_iter().partition(|t| talks::may_hold(&t.slug, &shown));
        let mut heads = read(near);
        // A project opened through a link to its folder is kept under another name: one transcript tells where that is, the first that can.
        let mut elsewhere: HashMap<String, VecDeque<Transcript>> = HashMap::new();
        for t in far {
            elsewhere.entry(t.slug.clone()).or_default().push_back(t);
        }
        while !elsewhere.is_empty() {
            for (t, h) in read(elsewhere.values_mut().filter_map(VecDeque::pop_front).collect()) {
                let rest = elsewhere.remove(&t.slug).unwrap_or_default();
                if sub_of(&h.cwd).is_some() {
                    heads.push((t, h));
                    heads.extend(read(rest.into()));
                }
            }
            elsewhere.retain(|_, left| !left.is_empty());
        }
        for (t, h) in heads {
            if let (Some(sub), Some(from), false) = (sub_of(&h.cwd), h.from, hidden.any(&h.others)) {
                out.push(Found { talk: Talk { ai: Ai::Claude, id: t.id, title: None, last_ms: h.ms, from, sub, busy: false, archived: false }, cwd: h.cwd, file: t.path });
            }
        }
    }
    // The name of its file ends with its identifier.
    let named = |file: &Path| only.is_some_and(|o| file.file_stem().is_some_and(|n| n.to_string_lossy().ends_with(o.1)));
    let heads = at_once(&threads, &mut later, |(ms, file)| {
        let head = codex_head(file, *ms);
        if head.is_none() && named(file) {
            unread(file);
        }
        head
    });
    for ((_, file), h) in threads.into_iter().zip(heads) {
        let Some((h, ms)) = h.filter(|(h, _)| only.is_none_or(|o| o.1 == h.id)) else { continue };
        if let Some(sub) = sub_of(&h.cwd) {
            out.push(Found { talk: Talk { ai: Ai::Codex, id: h.id, title: None, last_ms: ms, from: h.from, sub, busy: false, archived: false }, cwd: h.cwd, file });
        }
    }
    out.sort_by_key(|x| Reverse(x.talk.last_ms));
    let mut once = HashSet::new();
    out.retain(|x| once.insert((x.talk.ai, x.talk.id.clone())));
    (out, time.more || later.more || app.more() || held.into_inner())
}

pub(super) fn talks_at(f: &Fence, src: &Sources, path: &str, end: Instant) -> Result<Talks, &'static str> {
    let at = resolve_dir(path).map_err(|e| if e == DirErr::Missing { "missing" } else { "refused" })?;
    let at = project_above(at, &f.root);
    let folder = at.to_string_lossy().into_owned();
    if f.forbids(&comps(&at)) {
        return Err("refused");
    }
    if f.is_private(&comps(&at)) {
        return Ok(Talks { folder, private: true, talks: Vec::new(), more: false });
    }
    let app = AppFiles::new(&src.app, end);
    let (mut found, more) = gather(&at, f, src, &app, None, end);
    let more = more || found.len() > MAX_TALKS;
    found.truncate(MAX_TALKS);

    // The titles, of those that are shown only.
    let index = src.codex.as_ref().filter(|_| found.iter().any(|x| x.talk.ai == Ai::Codex)).and_then(|c| at_end(&c.join("session_index.jsonl"), MAX_INDEX)).unwrap_or_default();
    let mut names = talks::codex_names(&String::from_utf8_lossy(&index));
    let own = at_once(&found, &mut Patience::new(end), |x| (x.talk.ai == Ai::Claude).then(|| at_end(&x.file, TAIL)).flatten().and_then(|b| talks::claude_title(&b)));
    let list = found.into_iter().zip(own).map(|(x, own)| {
        let mut t = x.talk;
        t.busy = src.busy.contains(&(t.ai, t.id.clone()));
        let title = match t.ai {
            Ai::Claude => {
                let known = app.get(&t.id);
                if let Some(a) = known {
                    (t.from, t.archived) = (Start::App, a.archived());
                }
                own.or_else(|| known.and_then(|a| a.title.clone()))
            }
            Ai::Codex => names.remove(&t.id),
        };
        t.title = title.map(|s| f.pr.clean(&s).trim().to_string()).filter(|s| !s.is_empty());
        t
    });
    Ok(Talks { folder, private: false, talks: list.collect(), more })
}

// ---------------------------------------------------------------- opening one

/// What opens something on the screen: the tests have their own, so that nothing is ever opened by them.
pub(super) trait Door {
    /// An app answers to this kind of link.
    fn answers(&self, scheme: &str) -> bool;
    fn open(&self, link: &str) -> bool;
    /// Asks Claude Code to hand this conversation of `project`, started in `dir`, over to the Claude app.
    fn hand_over(&self, project: &Path, dir: &Path, id: &str) -> bool;
}

/// The folder of the project of this tile.
fn folder_of(made: &[Made], f: &Fence, key: &str) -> Result<PathBuf, &'static str> {
    let m = made.iter().find(|m| m.key == key).ok_or("gone")?;
    // The folder was accepted when the tile was made: a disk that is not there any more is a missing folder.
    let at = resolve_dir(&m.folder).map_err(|_| "missing")?;
    if f.forbids(&comps(&at)) { Err("failed") } else { Ok(at) }
}

/// Looked for again: the page gives an identifier, and only a conversation of this very folder is gone on with. Its own folder, as it is
/// written there: that is where its program looks for it.
pub(super) fn find_again(f: &Fence, src: &Sources, at: &Path, ai: Ai, id: &str, end: Instant) -> Result<PathBuf, &'static str> {
    if f.is_private(&comps(at)) {
        return Err("private");
    }
    if !talks::is_session_id(id) {
        return Err("gone");
    }
    let (found, more) = gather(at, f, src, &AppFiles::new(&src.app, end), Some((ai, id)), end);
    // A look that had to stop, or a file that another program holds: it was not seen, which is not the same as gone.
    let found = found.into_iter().next().ok_or(if more { "failed" } else { "gone" })?;
    // A worktree may be gone by now; its conversation is not.
    let dir = resolve_dir(&found.cwd).is_ok_and(|d| !f.is_out(&comps(&d)));
    Ok(if dir { PathBuf::from(found.cwd) } else { at.to_path_buf() })
}

/// `id` empty: a new conversation in the folder of this tile, with `text` in it when it fits.
pub(super) fn open_at(made: &[Made], f: &Fence, src: &Sources, door: &dyn Door, key: &str, ai: &str, id: &str, text: &str) -> Result<Opened, &'static str> {
    let ai = Ai::named(ai).ok_or("failed")?;
    let at = folder_of(made, f, key)?;
    if id.is_empty() {
        if !door.answers(ai.scheme()) {
            return Err("no_app");
        }
        let folder = at.to_string_lossy();
        if talks::message_link(ai, &folder, text).is_some_and(|l| door.open(&l)) {
            return Ok(Opened { filled: true, archived: false });
        }
        return if door.open(&talks::folder_link(ai, &folder)) { Ok(Opened { filled: false, archived: false }) } else { Err("failed") };
    }
    let dir = find_again(f, src, &at, ai, id, Instant::now() + LOOK_TIME)?;
    go_on(&src.app, door, ai, id, &at, &dir)
}

/// Shows this conversation in the app of its AI. One of Claude that the app does not have was begun in a terminal: it is handed over to it.
/// `at`: its project, `dir`: the folder it was started in, `app`: the files of the Claude app.
pub(super) fn go_on(app: &[PathBuf], door: &dyn Door, ai: Ai, id: &str, at: &Path, dir: &Path) -> Result<Opened, &'static str> {
    if !door.answers(ai.scheme()) {
        return Err("no_app");
    }
    let place = match ai {
        // The archived ones of Codex are kept elsewhere: they are not found again.
        Ai::Codex => talks::thread_link(id).map(|l| (l, false)),
        Ai::Claude => crate::control::app_place(app, id),
    };
    match place {
        Some((l, archived)) => if door.open(&l) { Ok(Opened { filled: false, archived }) } else { Err("failed") },
        None => if door.hand_over(at, dir, id) { Ok(Opened { filled: false, archived: false }) } else { Err("not_in_app") },
    }
}

/// Whether the conversation this tile goes on with is archived in the Claude app, whose files are `app`. Of a private project, always no.
pub(super) fn archived_at(made: &[Made], f: &Fence, app: &[PathBuf], key: &str) -> Result<bool, &'static str> {
    let at = comps(&folder_of(made, f, key)?);
    let talk = made.iter().find(|m| m.key == key).map(|m| &m.draft["talk"]).filter(|t| t["ai"] == "Claude" && !f.is_private(&at));
    let id = talk.and_then(|t| t["id"].as_str()).filter(|i| talks::is_session_id(i));
    Ok(id.and_then(|i| crate::control::app_place(app, i)).is_some_and(|p| p.1))
}

/// The line that goes on with it in a terminal. `program`: where the program of an AI is, never in this project.
pub(super) fn command_at(made: &[Made], f: &Fence, src: &Sources, program: &dyn Fn(Ai, &Path) -> Option<PathBuf>, key: &str, ai: &str, id: &str) -> Result<Line, &'static str> {
    let ai = Ai::named(ai).ok_or("failed")?;
    let at = folder_of(made, f, key)?;
    let dir = find_again(f, src, &at, ai, id, Instant::now() + LOOK_TIME)?;
    let shell = if cfg!(windows) { Shell::PowerShell } else { Shell::Sh };
    let Some(program) = program(ai, &at) else { return Ok(Line { command: String::new() }) };
    // A folder that cannot be written on one line is no reason to give a line that leads elsewhere.
    talks::resume_line(shell, ai, &dir.to_string_lossy(), &program.to_string_lossy(), id).map(|command| Line { command }).ok_or("failed")
}

/// An app answers to `claude:` or `codex:` links on this PC.
#[cfg(windows)]
fn has_app(scheme: &str) -> bool {
    use windows_sys::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID};
    let name: Vec<u16> = scheme.encode_utf16().chain([0]).collect();
    let (mut out, mut len) = ([0u16; 512], 512u32);
    // SAFETY: `name` ends with a zero, and `len` is the size of `out`; both outlive the call.
    unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, name.as_ptr(), std::ptr::null(), out.as_mut_ptr(), &mut len) == 0 }
}

/// Not known beforehand here: opening the link tells.
#[cfg(not(windows))]
fn has_app(_scheme: &str) -> bool {
    true
}

/// Where programs are looked for on this PC.
pub(super) struct Places {
    pub home: Option<PathBuf>,
    pub path: Option<OsString>,
    /// `%APPDATA%`, where npm puts its own.
    pub roaming: Option<PathBuf>,
}
impl Places {
    fn now() -> Places {
        Places { home: super::crew::home(), path: std::env::var_os("PATH"), roaming: std::env::var_os("APPDATA").map(PathBuf::from) }
    }
    /// The program of this AI, by its full path: where the installer of Claude Code puts it, then `PATH`, then npm. Never one found in the
    /// project.
    pub(super) fn program(&self, ai: Ai, project: &Path) -> Option<PathBuf> {
        let name = ai.scheme();
        let names: Vec<String> = if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd")] } else { vec![name.to_string()] };
        let mut all: Vec<PathBuf> = self.home.iter().filter(|_| ai == Ai::Claude).map(|h| h.join(".local").join("bin").join(&names[0])).collect();
        all.extend(self.path.iter().flat_map(std::env::split_paths).flat_map(|d| names.iter().map(move |n| d.join(n))));
        all.extend(self.roaming.iter().map(|r| r.join("npm").join(format!("{name}.cmd"))));
        let project = comps(project);
        let ours = |p: &Path| comps(p).starts_with(&project);
        all.into_iter().find(|p| {
            is_local_disk(p, crate::live::drive_is_local)
                && fs::metadata(p).is_ok_and(|m| m.is_file())
                && !ours(p)
                && !fs::canonicalize(p).ok().and_then(strip_verbatim).is_some_and(|r| ours(&r))
        })
    }
}

/// The command ended by itself, in time, and said that all went well. Nothing it writes is read: the app it opens may go on holding it.
pub(super) fn ends_well(mut cmd: Command, limit: Duration) -> bool {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let Ok(mut child) = cmd.spawn() else { return false };
    let end = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return st.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            // Only the command itself: what it started may be the app of the user, with their work in it.
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Claude Code hands this conversation, started in `dir`, over to its app.
pub(super) fn resume_command(program: &Path, dir: &Path, id: &str) -> Command {
    let mut cmd = Command::new(program);
    // The one npm installs is a small script that looks for `node`: without this, Windows would take one that lies in the project first.
    cmd.args(["--desktop", "--resume", id]).current_dir(dir).env("NoDefaultCurrentDirectoryInExePath", "1");
    cmd
}

pub(super) struct Desktop(pub tauri::AppHandle);
impl Door for Desktop {
    fn answers(&self, scheme: &str) -> bool {
        has_app(scheme)
    }
    fn open(&self, link: &str) -> bool {
        self.0.opener().open_url(link, None::<&str>).is_ok()
    }
    fn hand_over(&self, project: &Path, dir: &Path, id: &str) -> bool {
        let Some(program) = Places::now().program(Ai::Claude, project) else { return false };
        ends_well(resume_command(&program, dir, id), RESUME_TIME)
    }
}

// ---------------------------------------------------------------- commands

impl Coord {
    /// `typed`: forbidden folders typed in the form and not saved yet.
    pub(super) fn fence(&self, s: &Settings, typed: &[String]) -> Fence {
        let mut private: Vec<String> = s.projects.iter().filter(|p| p.private).map(|p| p.path.clone()).collect();
        private.extend(self.0.made().list.iter().filter(|m| project_for(m, &s.projects).map_or(m.private, |p| p.private)).map(|m| m.folder.clone()));
        let words = self.0.private_names(s).into_iter().map(|w| w.to_lowercase()).collect();
        Fence { root: root_of(s), denied: super::look::forbidden(s, typed), private: denied_comps(&private), words, pr: self.0.privacy(s) }
    }

    fn settings_of_now(&self) -> Settings {
        self.0.st().settings.clone()
    }
}

async fn apart<T: Send + 'static>(work: impl FnOnce() -> Result<T, &'static str> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| "failed".to_string())?.map_err(String::from)
}

/// The projects that already have conversations, the latest first, then those of the settings.
#[tauri::command]
pub async fn list_coordination_projects(coord: tauri::State<'_, Coord>) -> Result<Projects, String> {
    let c = coord.inner().clone();
    apart(move || {
        let s = c.settings_of_now();
        Ok(projects_at(&c.fence(&s, &[]), &s.projects, &Sources::now(&c.0.live), Instant::now() + LOOK_TIME))
    })
    .await
}

/// The conversations of one project: titles and dates.
#[tauri::command]
pub async fn list_coordination_talks(coord: tauri::State<'_, Coord>, path: String, denied: Option<Vec<String>>) -> Result<Talks, String> {
    let c = coord.inner().clone();
    apart(move || {
        let f = c.fence(&c.settings_of_now(), &denied.unwrap_or_default());
        talks_at(&f, &Sources::now(&c.0.live), &path, Instant::now() + LOOK_TIME)
    })
    .await
}

/// Opens one of them, or a new one, in the app of its AI. Nothing is ever sent: that stays with the user.
#[tauri::command]
pub async fn open_coordination_talk(app: tauri::AppHandle, coord: tauri::State<'_, Coord>, key: String, ai: String, id: Option<String>, text: Option<String>) -> Result<Opened, String> {
    let c = coord.inner().clone();
    apart(move || {
        let f = c.fence(&c.settings_of_now(), &[]);
        let made = c.0.made().list.clone();
        open_at(&made, &f, &Sources::now(&c.0.live), &Desktop(app), &key, &ai, &id.unwrap_or_default(), &text.unwrap_or_default())
    })
    .await
}

/// Whether the conversation of this tile is archived now: the page says so before it is opened. Yes or no, and nothing else.
#[tauri::command]
pub async fn is_coordination_talk_archived(coord: tauri::State<'_, Coord>, key: String) -> Result<bool, String> {
    let c = coord.inner().clone();
    apart(move || {
        let made = c.0.made().list.clone();
        archived_at(&made, &c.fence(&c.settings_of_now(), &[]), &crate::control::roots_now(), &key)
    })
    .await
}

/// The line to go on with one of them in a terminal, when its app cannot show it. Nothing is started.
#[tauri::command]
pub async fn coordination_talk_command(coord: tauri::State<'_, Coord>, key: String, ai: String, id: String) -> Result<Line, String> {
    let c = coord.inner().clone();
    apart(move || {
        let f = c.fence(&c.settings_of_now(), &[]);
        let made = c.0.made().list.clone();
        command_at(&made, &f, &Sources::now(&c.0.live), &|ai, project| Places::now().program(ai, project), &key, &ai, &id)
    })
    .await
}
