//! Coordination view, the button "Create": one click adds the project when it is not followed yet, gives the coordination its
//! identifier (`atlas-004`), and keeps it, so that its tile is there before any AI has written a word. The prompt is in the tile.
//! Nothing is written in the project and nothing is sent: the only files written are the settings and `<data>/coordination-made.json`.
//! When the user already works with files of their own, those are followed as they are, whatever their names, one by one or a whole
//! folder at a time: see `own` below and `memcore_core::coord::own`.
use super::folders::{listing, plain_dir, FileDto, FolderDto, Folders, OwnFiles, Spot, FOLDER};
use super::next::{shown, Begun};
use super::*;
use memcore_core::coord::next::Row;
use memcore_core::coord::made::{base_of, highest_in, id_for, letters_of, split_id, Helper, Made, Mate, Store, MAX_AGENTS, MAX_DIRS, MAX_FILES, MAX_MADE};
use memcore_core::coord::{existing, folder, own};
use serde::Deserialize;
use std::collections::VecDeque;
use std::path::MAIN_SEPARATOR_STR;

pub(super) const MAX_STORE: u64 = 4 << 20;
const MAX_DRAFT: usize = 48 << 10;
const MAX_MEMBERS: usize = 12;
/// Read in the files of one coordination.
const MAX_OWN_READ: u64 = 4 << 20;
/// A folder followed whole: the texts followed in it, and what is listed to find them.
const MAX_TEXTS: usize = 60;
const MAX_WALK: usize = 3_000;
const MAX_WALK_DIRS: usize = 200;

/// What the form sends.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ask {
    /// The folder of the project, and the name to give it when it is new here.
    pub path: String,
    pub name: String,
    pub private: bool,
    pub title: String,
    pub level: String,
    pub members: Vec<Mate>,
    /// Full paths of the user's own files, and of the folders to follow whole. None of either: the documents of this app.
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    /// The identifier of a mission that is already there, to go on with it.
    pub again: String,
    /// The tile whose form is changed: this one takes its place.
    pub replaces: String,
    pub draft: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub key: String,
    pub id: String,
    pub snapshot: Snapshot,
}

/// A file or a folder the user picked: can it be followed?
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picked {
    pub path: String,
    /// ok | gone | refused | too_big | not_text; for a folder: ok | gone | refused | empty | too_many
    pub state: &'static str,
    /// The texts of a folder, as full paths.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

/// The agents of an AI, as the form gives them.
fn helpers(list: &[Helper]) -> Vec<Helper> {
    let short = |s: &str, n: usize| clip(s).chars().take(n).collect::<String>();
    list.iter().map(|a| Helper { name: short(&a.name, 60), about: short(&a.about, 160) }).filter(|a| !a.name.is_empty()).take(MAX_AGENTS).collect()
}

/// When the app starts: a list that cannot be read is started again.
pub(super) fn load(path: &Path) -> Store {
    read(path).unwrap_or_default()
}
pub(super) fn read(path: &Path) -> Result<Store, ()> {
    let mut s: Store = read_json(path, MAX_STORE)?.unwrap_or_default();
    s.list.retain(|m| !m.key.is_empty() && is_name(&m.id) && m.files.len() <= MAX_FILES && m.dirs.len() <= MAX_DIRS);
    s.list.truncate(MAX_MADE);
    s.follow = s.follow.bounded();
    Ok(s)
}

/// An identifier that can be written in a document and read back.
pub(super) fn is_name(id: &str) -> bool {
    !id.trim().is_empty() && id.trim() == id && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b' '))
}

/// A full path on a disk of this PC, links resolved.
#[cfg(not(windows))]
fn real_file(raw: &str) -> Result<PathBuf, &'static str> {
    use memcore_place::Refusal;
    memcore_place::resolve(Path::new(raw.trim())).map_err(|e| if matches!(e, Refusal::Refused) { "refused" } else { "gone" })
}

#[cfg(windows)]
fn real_file(raw: &str) -> Result<PathBuf, &'static str> {
    let b = raw.trim().as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || b[1] != b':' || !matches!(b[2], b'\\' | b'/') || !drive_is_local(b[0] as char) {
        return Err("refused");
    }
    let at = fs::canonicalize(raw.trim()).map_err(|_| "gone")?;
    let at = strip_verbatim(at).ok_or("refused")?;
    let drive = at.to_string_lossy().bytes().next().unwrap_or(0);
    if drive.is_ascii_alphabetic() && drive_is_local(drive as char) { Ok(at) } else { Err("refused") }
}

/// The real place of a file the user names, when it may be followed.
fn check_file(raw: &str, denied: &[Vec<String>]) -> Result<PathBuf, &'static str> {
    let at = real_file(raw)?;
    if in_denied(&comps(&at), denied) {
        return Err("refused");
    }
    match read_limited(&at, MAX_DOC) {
        Ok(g) if own::is_binary(&g.bytes) => Err("not_text"),
        // Being written at this very moment is no reason to refuse it.
        Ok(_) | Err(DocErr::Waiting | DocErr::Unreadable) => Ok(at),
        Err(DocErr::TooBig) => Err("too_big"),
        Err(DocErr::Missing) => Err("gone"),
        Err(DocErr::Invalid) => Err("refused"),
    }
}

/// The texts of a folder and of its folders, the newest first when there are too many: links, hidden folders, those a tool made and
/// the forbidden places stay out. `true`: there is more than what is followed. `None`: it cannot be listed.
fn texts_in(dir: &Path, denied: &[Vec<String>]) -> Option<(Vec<PathBuf>, bool)> {
    let (mut out, mut more, mut left, mut dirs) = (Vec::new(), false, MAX_WALK, 1);
    let mut todo = VecDeque::from([dir.to_path_buf()]);
    while let Some(at) = todo.pop_front() {
        let list = match fs::read_dir(&at) {
            Ok(l) => l,
            Err(_) if at == dir => return None,
            Err(_) => continue,
        };
        for e in list.flatten() {
            if left == 0 {
                more = true;
                break;
            }
            left -= 1;
            let (Ok(m), path, name) = (e.metadata(), e.path(), e.file_name().to_string_lossy().into_owned()) else { continue };
            if is_link(&m) || in_denied(&comps(&path), denied) {
                continue;
            }
            if !m.is_dir() {
                if existing::is_followed_whole(&name) {
                    out.push((mtime_ms(&m), path));
                }
            } else if !existing::is_skipped(&name) {
                if dirs < MAX_WALK_DIRS { todo.push_back(path) } else { more = true }
                dirs += 1;
            }
        }
    }
    if out.len() > MAX_TEXTS {
        more = true;
        out.sort_by(|a, b| b.cmp(a));
        out.truncate(MAX_TEXTS);
    }
    let mut out: Vec<PathBuf> = out.into_iter().map(|x| x.1).collect();
    out.sort_by_key(|p| comps(p));
    Some((out, more))
}

/// The real place of a folder the user names, and its texts, when it may be followed whole.
fn check_dir(raw: &str, denied: &[Vec<String>]) -> Result<(PathBuf, Vec<PathBuf>), &'static str> {
    let at = resolve_dir(raw).map_err(|e| if e == DirErr::Missing { "gone" } else { "refused" })?;
    if in_denied(&comps(&at), denied) {
        return Err("refused");
    }
    match texts_in(&at, denied) {
        None => Err("refused"),
        Some((_, true)) => Err("too_many"),
        Some((t, _)) if t.is_empty() => Err("empty"),
        Some((t, _)) => Ok((at, t)),
    }
}

/// The texts of these files, as many as are read for one coordination.
fn texts_of(files: &[PathBuf]) -> Vec<(String, String)> {
    let (mut left, mut out) = (MAX_OWN_READ, Vec::new());
    for f in files {
        let Ok(g) = read_limited(f, MAX_DOC.min(left)) else { continue };
        if !own::is_binary(&g.bytes) {
            left -= g.size.min(left);
            out.push((f.to_string_lossy().into_owned(), own::decode(&g.bytes)));
        }
    }
    out
}

/// The texts a tile follows now, by their full paths: what may be read of its files and of its folders.
pub(super) fn file_texts(m: &Made, denied: &[Vec<String>]) -> Vec<(String, String)> {
    let files: Vec<PathBuf> = followed(m, denied).into_iter().filter(|f| f.note.is_none() && allowed(&f.path, denied)).map(|f| f.path).collect();
    texts_of(&files)
}

/// The disk or the share of this path is there.
pub(super) fn has_disk(path: &Path) -> bool {
    path.ancestors().last().is_some_and(|d| fs::metadata(d).is_ok())
}

/// One of its files is held by another program, or on a disk that is away: what it holds cannot be known now. One that was deleted, with
/// its folder or not, holds nothing any more.
pub(super) fn is_held(m: &Made, denied: &[Vec<String>]) -> bool {
    followed(m, denied).iter().any(|f| match f.note {
        Some(n) => n == "unreadable" || n == "missing" && !has_disk(&f.path),
        None if fs::symlink_metadata(&f.path).is_err() => !has_disk(&f.path),
        None => allowed(&f.path, denied) && matches!(read_limited(&f.path, MAX_DOC), Err(DocErr::Unreadable | DocErr::Waiting)),
    })
}

/// The project of a coordination in the settings of now: the one of its folder, written as it is or as it was in the settings. Never
/// the id alone: a project added later may have the same one.
pub(super) fn project_for<'a>(m: &Made, projects: &'a [ProjectCfg]) -> Option<&'a ProjectCfg> {
    let (at, was) = (place_of(&m.folder), place_of(&m.project_path));
    projects.iter().find(|p| !at.is_empty() && place_of(&p.path) == at).or_else(|| projects.iter().find(|p| !was.is_empty() && place_of(&p.path) == was))
}

/// A path, to compare it: Windows makes no difference between `App` and `app`, the other systems do.
pub(super) fn place_of(p: &str) -> Vec<String> {
    if cfg!(windows) { components(p) } else { p.split('/').filter(|c| !c.is_empty() && *c != ".").map(String::from).collect() }
}

/// The folder of the follow-up was given instead of its project: its project is the one above. `root`: the central folder of the
/// settings, which stands for itself.
pub(super) fn project_above(given: PathBuf, root: &[String]) -> PathBuf {
    match given.parent() {
        Some(up) if comps(&given) != root && up.parent().is_some() && given.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FOLDER)) => up.to_path_buf(),
        _ => given,
    }
}

/// The central folder of the settings, links resolved; nothing when it is not there.
pub(super) fn root_of(s: &Settings) -> Vec<String> {
    resolve_dir(&s.root).map(|r| comps(&r)).unwrap_or_default()
}

/// The title of a tile for the page. Without what was asked, it is the one of the conversation that goes on (`titleOf` in
/// `ui/coordination/create.js` puts it between quotation marks), and a private project keeps that to itself.
fn title_of(m: &Made, private: bool) -> &str {
    let plain = |s: &str| s.replace(['"', '“', '”', '«', '»', '…'], "'").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let talk = plain(m.draft["talk"]["title"].as_str().unwrap_or(""));
    let (title, quoted) = (m.title.trim(), m.title.trim().starts_with('“') && m.title.trim().ends_with('”'));
    if private && (quoted || m.inherited || !talk.is_empty() && plain(title).contains(&talk)) { &m.id } else { &m.title }
}

/// The form of a tile for the page: the title of its conversation is cleaned again, and left out for a private project.
fn draft_of(m: &Made, private: bool, pr: &Privacy) -> Value {
    let mut d = m.draft.clone();
    if let Some(t) = d.get_mut("talk").and_then(|t| t.get_mut("title")) {
        *t = t.as_str().filter(|_| !private).map(|s| pr.clean(s)).map_or(Value::Null, Value::String);
    }
    d
}

/// The same label for two projects would mix them up: the second one says so.
fn free_label(wanted: &str, projects: &[ProjectCfg]) -> String {
    let taken = |l: &str| projects.iter().any(|p| p.label.trim().to_lowercase() == l.to_lowercase());
    let base: String = wanted.chars().take(70).collect();
    (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} ({n})") }).find(|l| !taken(l)).unwrap_or(base)
}

/// These settings with one more project, the last one, without letters. `at` was checked by the one who asks.
pub(super) fn with_project(s: &Settings, name: &str, at: &Path, private: bool) -> Settings {
    let mut next = s.clone();
    next.projects.push(ProjectCfg { id: String::new(), label: free_label(name, &s.projects), path: at.to_string_lossy().into_owned(), prefixes: vec![], private });
    normalize(next)
}

impl Shared {
    pub(super) fn made_file(&self) -> PathBuf {
        self.data.join("coordination-made.json")
    }
    pub(super) fn made(&self) -> MutexGuard<'_, Store> {
        self.made.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// For the page: each with the project it belongs to now.
    pub(super) fn made_list(&self, s: &Settings) -> Vec<Made> {
        let pr = self.privacy(s);
        let store = self.made();
        let after: HashMap<String, String> = store.follow.links.iter().filter_map(|l| Some((l.key.get(2..)?.to_string(), l.after.clone()))).collect();
        let show = |m: &Made| {
            let p = project_for(m, &s.projects);
            let private = p.map_or(m.private, |p| p.private);
            Made { project: p.map(|p| p.id.clone()), private, title: pr.clean(title_of(m, private)), draft: draft_of(m, private, &pr), members: m.members.iter().map(|x| shown(x, &pr)).collect(), after: after.get(&m.key).cloned(), ..m.clone() }
        };
        store.list.iter().map(show).collect()
    }
    /// What is never shown: the private names of the settings, and those of the tiles whose private project is no longer there.
    pub(super) fn privacy(&self, s: &Settings) -> Privacy {
        Privacy::new(&self.private_names(s))
    }
    pub(super) fn private_names(&self, s: &Settings) -> Vec<String> {
        let mut words = private_words(s);
        let store = self.made();
        let last = |p: &str| p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("").to_string();
        let gone = |r: &Row| r.private && !s.projects.iter().any(|p| place_of(&p.path) == place_of(&r.project_path));
        words.extend(store.follow.rows.iter().filter(|r| gone(r)).map(|r| last(&r.project_path)).filter(|w| w.chars().count() >= 3));
        for m in store.list.iter().filter(|m| m.private && project_for(m, &s.projects).is_none()) {
            let folder = m.folder.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
            words.extend([folder, m.draft["name"].as_str().unwrap_or("").trim()].into_iter().filter(|w| w.chars().count() >= 3).map(String::from));
        }
        words
    }
    /// A project made private, or public again, before it leaves the settings: its tiles remember it.
    pub(super) fn note_private(&self, s: &Settings) {
        if self.mark_private(s) {
            if let Err(e) = save_json(&self.made_file(), &*self.made()) {
                log(&format!("coordination: list not saved: {e}"));
            }
        }
    }
    pub(super) fn mark_private(&self, s: &Settings) -> bool {
        let mut moved = false;
        let mut store = self.made();
        for m in store.list.iter_mut() {
            if let Some(p) = project_for(m, &s.projects).filter(|p| p.private != m.private) {
                (m.private, moved) = (p.private, true);
                if m.inherited {
                    m.title.clear(); // read in the documents, not in a form: never kept for a private project
                }
            }
        }
        for r in store.follow.rows.iter_mut() {
            if let Some(p) = s.projects.iter().find(|p| !r.project_path.is_empty() && place_of(&p.path) == place_of(&r.project_path)).filter(|p| p.private != r.private) {
                (r.private, moved) = (p.private, true);
                r.title.clear(); // never kept for a private project; read again in its documents for another one
                r.named.clear();
            }
        }
        moved
    }
}

impl Shared {
    /// Keeps in mind which coordinations have documents of their own by now.
    pub(super) fn note_found(&self, body: &Body, s: &Settings) {
        // Being changed right now: the next round looks again.
        let Ok(_one) = self.set_lock.try_lock() else { return };
        let mut store = self.made();
        let mut moved = false;
        for m in store.list.iter_mut().filter(|m| !m.found && !m.is_own()) {
            let project = project_for(m, &s.projects).map(|p| p.id.as_str());
            let same = |id: &str, p: Option<&str>| id.eq_ignore_ascii_case(&m.id) && (p.is_none() || project.is_none() || p == project);
            m.found = body.folders.iter().any(|f| f.base != "files" && same(&f.info.id, f.project.as_deref())) || body.missions.iter().any(|x| same(&x.id, x.project.as_ref().map(|p| p.value.as_str())));
            moved |= m.found;
        }
        if moved {
            if let Err(e) = save_json(&self.made_file(), &*store) {
                log(&format!("coordination: list not saved: {e}"));
            }
        }
    }
}

impl Coord {
    /// The highest number already used for this project, in the folders, in the root and in the files of the user.
    fn last_number(&self, base: &str, at: &Path, project: Option<&ProjectCfg>, root: &str, files: &[PathBuf]) -> u32 {
        let typed: HashSet<String> = project.iter().flat_map(|p| p.prefixes.iter().cloned()).collect();
        let old = |name: &str, any: bool| -> u32 {
            let Some(id) = Some(name.to_string()).filter(|n| words::is_code(n)).or_else(|| words::first_id(name, &typed)) else { return 0 };
            let ours = any || project.is_some_and(|p| letters_of(&id).iter().any(|l| p.prefixes.iter().any(|x| x.eq_ignore_ascii_case(l))));
            id.rsplit('-').next().unwrap_or("").chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok().filter(|n| ours && *n < 1000).unwrap_or(0)
        };
        let of_folder = |dir: &Path, any: bool| -> u32 {
            let dirs = Some(dir).filter(|d| plain_dir(d)).and_then(listing).map(|l| l.1).unwrap_or_default();
            dirs.iter().filter_map(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).map(|n| highest_in(&n, base).max(old(&n, any))).max().unwrap_or(0)
        };
        let in_text = |p: &Path| read_limited(p, MAX_DOC).map(|g| highest_in(&own::decode(&g.bytes), base)).unwrap_or(0);
        let mut top = of_folder(&at.join(FOLDER), true);
        top = top.max(in_text(&at.join(FOLDER).join("TASKS.md")));
        if let Ok(root) = resolve_dir(root) {
            top = top.max(of_folder(&root, false)).max(in_text(&root.join("TASKS.md")));
        }
        top = files.iter().map(|f| in_text(f)).fold(top, u32::max);
        let st = self.0.st();
        let known = st.body.folders.iter().filter(|f| project.is_some() && f.project.as_deref() == project.map(|p| p.id.as_str())).map(|f| highest_in(&f.info.id, base).max(old(&f.info.id, true)));
        let lines = st.body.missions.iter().filter(|m| project.is_some() && m.project.as_ref().map(|p| p.value.as_str()) == project.map(|p| p.id.as_str())).map(|m| highest_in(&m.id, base).max(old(&m.id, true)));
        known.chain(lines).fold(top, u32::max)
    }

    /// One click: the project, the identifier and the tile. The error is a code the page puts into words.
    pub fn create(&self, ask: Ask) -> Result<Created, String> {
        let sh = self.0.clone();
        let _one = sh.set_lock.lock().unwrap_or_else(|p| p.into_inner());
        let cur = self.settings_now()?;
        let denied = denied_comps(&cur.denied);
        let given = resolve_dir(&ask.path).map_err(|e| if e == DirErr::Missing { "missing" } else { "refused" })?;
        let root = root_of(&cur);
        let is_root = comps(&given) == root;
        let at = project_above(given, &root);
        if in_denied(&comps(&at), &denied) {
            return Err("refused".into());
        }
        if ask.files.is_empty() && ask.dirs.is_empty() && hits_denied(&at, &denied) {
            return Err("around_denied".into()); // its documents would never be read
        }
        let mut files: Vec<PathBuf> = Vec::new();
        for f in ask.files.iter().take(MAX_FILES + 1) {
            let f = check_file(f, &denied).map_err(|e| format!("file_{e}"))?;
            if !files.iter().any(|x| comps(x) == comps(&f)) {
                files.push(f);
            }
        }
        // A folder inside another one is followed with it.
        let (mut dirs, mut texts): (Vec<PathBuf>, Vec<PathBuf>) = (Vec::new(), files.clone());
        for d in ask.dirs.iter().take(MAX_DIRS + 1) {
            let (d, inside) = check_dir(d, &denied).map_err(|e| format!("dir_{e}"))?;
            if !dirs.iter().any(|x| comps(&d).starts_with(&comps(x))) {
                dirs.retain(|x| !comps(x).starts_with(&comps(&d)));
                dirs.push(d);
            }
            for t in inside {
                if !texts.iter().any(|x| comps(x) == comps(&t)) {
                    texts.push(t);
                }
            }
        }
        let title = clip(&ask.title).chars().take(200).collect::<String>();
        let members: Vec<Mate> = ask.members.iter().take(MAX_MEMBERS).map(|m| Mate { name: clip(&m.name).chars().take(60).collect(), role: clip(&m.role).chars().take(120).collect(), lead: m.lead, agents: helpers(&m.agents) }).filter(|m| !m.name.is_empty()).collect();
        let again = ask.again.trim().to_string();
        let too_long = serde_json::to_string(&ask.draft).map_or(true, |t| t.len() > MAX_DRAFT);
        if files.len() > MAX_FILES || ask.dirs.len() > MAX_DIRS || title.is_empty() || members.is_empty() || too_long || (!again.is_empty() && !is_name(&again)) {
            return Err("invalid".into());
        }

        // The project: already followed, or added now.
        let mut next = cur.clone();
        let same = |p: &ProjectCfg| components(&p.path) == comps(&at) || resolve_dir(&p.path).is_ok_and(|d| comps(&d) == comps(&at));
        let project = match cur.projects.iter().position(same) {
            Some(i) => Some(i),
            None if is_root => None,
            None => {
                if cur.projects.len() >= MAX_PROJECTS {
                    return Err("too_many_projects".into());
                }
                let folder_name = at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                next = with_project(&cur, Some(clip(&ask.name)).filter(|n| !n.is_empty()).unwrap_or(folder_name).as_str(), &at, ask.private);
                Some(next.projects.len() - 1)
            }
        };
        let project = project.map(|i| next.projects[i].clone());
        let base = base_of(project.as_ref().map_or(&*at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), |p| &p.id));

        let before = sh.made().clone();
        let mut store = before.clone();
        let id = if again.is_empty() {
            let kept = store.list.iter().filter_map(|m| split_id(&m.id)).filter(|(b, _)| *b == base).map(|(_, n)| n).max().unwrap_or(0);
            let n = self.last_number(&base, &at, project.as_ref(), &cur.root, &texts).max(kept).max(store.numbers.get(&base).copied().unwrap_or(0)) + 1;
            if n > 9999 {
                return Err("invalid".into());
            }
            store.numbers.insert(base.clone(), n);
            id_for(&base, n)
        } else {
            again
        };
        let now = now_ms();
        let folder = at.to_string_lossy().into_owned();
        let plain = |v: &[PathBuf]| -> Vec<String> { v.iter().map(|f| f.to_string_lossy().into_owned()).collect() };
        let (files, dirs, docs) = (plain(&files), plain(&dirs), texts_of(&texts));
        let old = own::finished(&docs, &own::Own { id: &id, title: "", level: None, members: &members, since: now, ..own::Own::default() });
        // Asked twice for the same mission, or its form was changed: one tile, with the latest prompt.
        store.list.retain(|m| (ask.replaces.is_empty() || m.key != ask.replaces) && !(m.id.eq_ignore_ascii_case(&id) && components(&m.folder) == comps(&at)));
        while store.list.len() >= MAX_MADE {
            // The oldest one that has documents of its own by now: they are its tile. One that was never started is not dropped in silence.
            let Some(i) = store.list.iter().position(|m| m.found || m.over.is_some()) else { return Err("too_many".into()) };
            store.list.remove(i);
        }
        let key = format!("{:016x}", hash_of(now as u64, format!("made\0{}\0{id}", folder.to_lowercase()).as_bytes()));
        store.list.push(Made {
            key: key.clone(), id: id.clone(), project: project.as_ref().map(|p| p.id.clone()), project_path: project.as_ref().map(|p| p.path.clone()).unwrap_or_default(),
            private: project.as_ref().map_or(ask.private, |p| p.private), folder, title, level: ask.level.chars().take(20).collect(), members, files, dirs, old, draft: ask.draft, created_ms: now, ..Made::default()
        });
        self.keep(&store)?;
        *sh.made() = store;
        let snapshot = match if next == cur { Ok(self.changed(true)) } else { self.apply(next, false) } {
            Ok(s) => s,
            Err(e) => {
                // All or nothing: no tile for a project that could not be added.
                let _ = self.keep(&before);
                *sh.made() = before;
                return Err(if e == "settings_invalid" { "not_saved".into() } else { e });
            }
        };
        Ok(Created { key, id, snapshot })
    }

    fn keep(&self, s: &Store) -> Result<(), String> {
        save_json(&self.0.made_file(), s).map_err(|e| {
            log(&format!("coordination: list not saved: {e}"));
            "not_saved".to_string()
        })
    }

    /// Takes a tile off the screen. No file of the project is touched.
    pub fn forget(&self, key: &str) -> Result<Snapshot, String> {
        let sh = self.0.clone();
        let _one = sh.set_lock.lock().unwrap_or_else(|p| p.into_inner());
        let mut store = sh.made().clone();
        let n = store.list.len();
        store.list.retain(|m| m.key != key);
        if store.list.len() == n {
            return Err("gone".into());
        }
        let here = |k: &str| k.get(2..) == Some(key);
        store.follow.rows.retain(|r| !here(&r.key));
        store.follow.links.retain(|l| !here(&l.key));
        store.follow.open.retain(|k, _| !here(k));
        self.keep(&store)?;
        *sh.made() = store;
        let mut st = sh.st();
        st.body.folders.retain(|f| f.key != key);
        st.spots.remove(key);
        drop(st);
        Ok(self.changed(true))
    }

    /// The files named in the form or picked in the window: can each be followed?
    pub fn check_files(&self, paths: &[String]) -> Vec<Picked> {
        let denied = denied_comps(&self.0.st().settings.denied);
        paths.iter().take(MAX_FILES).map(|p| match check_file(p, &denied) {
            Ok(at) => Picked { path: at.to_string_lossy().into_owned(), state: "ok", files: vec![] },
            Err(state) => Picked { path: p.clone(), state, files: vec![] },
        }).collect()
    }

    /// The same for a whole folder, with the texts that are followed in it.
    pub fn check_folder(&self, path: &str) -> Picked {
        let denied = denied_comps(&self.0.st().settings.denied);
        match check_dir(path, &denied) {
            Ok((at, texts)) => Picked { path: at.to_string_lossy().into_owned(), state: "ok", files: texts.iter().map(|t| t.to_string_lossy().into_owned()).collect() },
            Err(state) => Picked { path: path.to_string(), state, files: vec![] },
        }
    }
}

/// The files of one coordination as they were last read.
pub(super) struct OwnKnown {
    /// Each file with its size and its date; `None`: one was being written, look again.
    sig: Option<Vec<(PathBuf, u64, i64)>>,
    /// Whether it was over, and since when it waits for the next mission: read again when that changes.
    stand: (bool, Option<i64>),
    info: Coordination,
    files: Vec<FileDto>,
}
use memcore_core::coord::folder::Coordination;

/// Something followed for a coordination: a file the user chose, a text of a folder they chose whole (`dir`), or, with a `note`, what
/// there is to say of such a folder.
struct Followed {
    path: PathBuf,
    dir: Option<PathBuf>,
    note: Option<&'static str>,
}

/// What is followed now: the folders are listed again at each look. A file the user chose is never there twice.
fn followed(m: &Made, denied: &[Vec<String>]) -> Vec<Followed> {
    let mut out: Vec<Followed> = m.files.iter().map(|f| Followed { path: PathBuf::from(f), dir: None, note: None }).collect();
    let mut known: HashSet<Vec<String>> = out.iter().map(|f| comps(&f.path)).collect();
    for d in m.dirs.iter().map(PathBuf::from) {
        let note = match Some(&d).filter(|d| allowed_dir(d, denied)).and_then(|d| texts_in(d, denied)) {
            None => Some(if fs::symlink_metadata(&d).is_ok() { "unreadable" } else { "missing" }),
            Some((texts, more)) => {
                let note = if more { Some("more") } else { Some("empty").filter(|_| texts.is_empty()) };
                out.extend(texts.into_iter().filter(|t| known.insert(comps(t))).map(|path| Followed { path, dir: Some(d.clone()), note: None }));
                note
            }
        };
        out.extend(note.map(|n| Followed { path: d, dir: None, note: Some(n) }));
    }
    out
}

/// How each file is shown: from the project when it is there, else from the folder that was chosen, else its name; never the same one
/// twice. The names found in a folder were not chosen one by one: what is private in them stays hidden.
fn names_of(m: &Made, all: &[Followed], pr: &Privacy) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for f in all {
        let path = f.path.as_path();
        let last = |p: &Path| p.file_name().map_or_else(|| p.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
        let (name, parts) = (last(path), |r: String| r.replace('/', MAIN_SEPARATOR_STR));
        let in_dir = || f.dir.as_deref().and_then(|d| Some(format!("{}{MAIN_SEPARATOR_STR}{}", last(d).trim_end_matches(['/', '\\']), parts(relative_in(d, path)?))));
        let short = relative_in(Path::new(&m.folder), path).map(parts).or_else(in_dir).unwrap_or(name.clone());
        let longer = path.parent().and_then(Path::file_name).map_or(name.clone(), |d| format!("{}{MAIN_SEPARATOR_STR}{name}", d.to_string_lossy()));
        let shown = |n: String| if f.dir.is_some() { pr.clean(&n) } else { n };
        let free = |n: &String| !out.iter().any(|o| o.to_lowercase() == n.to_lowercase());
        let (short, longer) = (shown(short), shown(longer));
        let counted = (2..).map(|i| format!("{short} ({i})")).find(|n| free(n));
        let pick = [Some(short.clone()), Some(longer), Some(path.to_string_lossy().into_owned()).filter(|_| f.dir.is_none()), counted].into_iter().flatten().find(|n| free(n));
        out.push(pick.unwrap_or(short));
    }
    out
}

impl Folders {
    /// The next look reads every document again; until then, what was understood of them stays.
    pub fn look_again(&mut self) {
        self.forget_dates();
        self.own.values_mut().for_each(|k| k.sig = None);
    }
    /// The coordinations that live in the user's own files: read after the folders, because they win over a folder card that
    /// would show the same documents a second time.
    pub fn own(&mut self, now: i64, s: &Settings, c: &Checked, pr: &Privacy, made: &[Made], rows: &[Row], beat: &dyn Fn()) {
        let before = std::mem::take(&mut self.own);
        // Looked at twice in a round when a mission was found in them (`begun`).
        self.list.retain(|f| f.base != "files");
        for m in made.iter().filter(|m| m.is_own()) {
            let wait = rows.iter().find(|r| r.choice == "wait" && r.key.strip_prefix("f:") == Some(m.key.as_str()));
            let stand = (m.over.is_some(), wait.filter(|r| !r.unread).map(|r| r.since_ms));
            let all = followed(m, &c.denied);
            let (mut sig, mut files, mut docs, mut left, mut again) = (Vec::new(), Vec::new(), Vec::new(), MAX_OWN_READ, false);
            let old = before.get(&m.key);
            for (name, x) in names_of(m, &all, pr).into_iter().zip(&all) {
                let seen = stat_file(&x.path).filter(|_| x.note.is_none() && allowed(&x.path, &c.denied));
                let (size, ms) = seen.unwrap_or((0, 0));
                let state = x.note.unwrap_or_else(|| if seen.is_some() { "ok" } else if fs::symlink_metadata(&x.path).is_ok() { "unreadable" } else { "missing" });
                sig.push((x.path.clone(), size, ms));
                files.push(FileDto { name, state, size, ms, path: Some(x.path.to_string_lossy().into_owned()), about: x.dir.as_ref().map(|_| false) });
            }
            if let Some(o) = old.filter(|o| o.sig.as_ref() == Some(&sig) && o.stand == stand) {
                self.add_own(m, s, OwnKnown { sig: Some(sig), stand, info: o.info.clone(), files: o.files.clone() });
                continue;
            }
            for (f, x) in files.iter_mut().zip(&all).filter(|(f, _)| f.state == "ok") {
                match read_limited(&x.path, MAX_DOC.min(left)) {
                    Ok(g) if own::is_binary(&g.bytes) => f.state = "invalid",
                    Ok(g) => {
                        left -= g.size.min(left);
                        let text = own::decode(&g.bytes);
                        f.about = f.about.map(|_| own::names_id(&text, &m.id));
                        docs.push((f.name.clone(), text));
                    }
                    Err(e) => {
                        f.state = match e {
                            DocErr::TooBig => "too_big",
                            DocErr::Invalid => "invalid",
                            DocErr::Unreadable => "unreadable",
                            DocErr::Waiting | DocErr::Missing => "waiting",
                        };
                        again |= matches!(f.state, "waiting" | "unreadable");
                    }
                }
            }
            let level = ["simple", "standard", "advanced"].into_iter().find(|l| *l == m.level);
            // In a folder followed whole, another file that changes does not tell that this work began.
            let files_ms = files.iter().filter(|f| f.about != Some(false) || m.inherited).map(|f| f.ms).filter(|t| *t > 0 && *t <= now).max();
            let private = project_for(m, &s.projects).map_or(m.private, |p| p.private);
            let what = own::Own { id: &m.id, title: title_of(m, private), level, members: &m.members, since: m.created_ms, files_ms, old: &m.old, inherited: m.inherited, past: &m.past, over: m.over.as_ref() };
            if let Some(r) = wait.filter(|r| !r.unread && !again && !docs.is_empty()) {
                // The mission that went on in these files has its tile no more: new tasks are for the next one again.
                let what = own::Own { over: what.over.filter(|_| made.iter().any(|x| x.key != m.key && super::next::share_files(x, m))), ..what };
                let was = own::Before { old: r.old.clone(), left: r.left.clone(), ids: Vec::new() };
                if let Some((id, title)) = own::next_in(&docs, &what, &was, &r.known) {
                    let at_ms = files.iter().map(|f| f.ms).filter(|t| *t > 0 && *t <= now).max().unwrap_or(now);
                    self.begun.push(Begun { key: m.key.clone(), id, title, at_ms });
                }
            }
            let info = own::parse(&docs, &what, &s.owner_name, pr, now);
            // Being written right now: the last good reading stays, and the next round looks again.
            let (sig, info) = match old {
                Some(o) if again => (None, o.info.clone()),
                _ => (Some(sig).filter(|_| !again), info),
            };
            self.add_own(m, s, OwnKnown { sig, stand, info, files });
            beat();
        }
    }

    fn add_own(&mut self, m: &Made, s: &Settings, k: OwnKnown) {
        let files: HashMap<String, PathBuf> = k.files.iter().filter_map(|f| Some((f.name.clone(), PathBuf::from(f.path.as_ref()?)))).collect();
        let ours: HashSet<Vec<String>> = files.values().map(|f| comps(f)).collect();
        let spots = &self.spots;
        // The same documents, read as a folder of this app: one tile is enough. Another mission kept beside stays.
        self.list.retain(|f| {
            let read: Vec<&FileDto> = f.files.iter().filter(|x| folder::is_read(&x.name) || folder::of_one(&x.name).is_some()).collect();
            let same = f.info.id.is_empty() || f.info.id.eq_ignore_ascii_case(&k.info.id);
            let covered = spots.get(&f.key).is_some_and(|sp| !read.is_empty() && read.iter().all(|x| ours.contains(&comps(&sp.dir.join(&x.name)))));
            f.base == "files" || !(same && (covered || f.info.id.eq_ignore_ascii_case(&m.id)))
        });
        let dir = PathBuf::from(&m.folder);
        let project = project_for(m, &s.projects).map(|p| p.id.clone());
        let own = Some(OwnFiles { files, dirs: m.dirs.iter().map(PathBuf::from).collect() });
        self.spots.insert(m.key.clone(), Spot { base: dir.clone(), dir, id: m.id.clone(), project: project.is_some(), own });
        self.list.push(FolderDto { key: m.key.clone(), project, base: "files", sub: String::new(), files: k.files.clone(), after: None, info: k.info.clone() });
        self.own.insert(m.key.clone(), k);
    }
}

/// The folder of this file is still a real one, out of the forbidden folders.
pub(super) fn allowed(file: &Path, denied: &[Vec<String>]) -> bool {
    !in_denied(&comps(file), denied) && file.parent().and_then(|d| fs::canonicalize(d).ok()).and_then(strip_verbatim).is_some_and(|d| !in_denied(&comps(&d), denied))
}

/// The same for a folder followed whole: still a real one, and where it was.
pub(super) fn allowed_dir(dir: &Path, denied: &[Vec<String>]) -> bool {
    plain_dir(dir) && !in_denied(&comps(dir), denied) && fs::canonicalize(dir).ok().and_then(strip_verbatim).is_some_and(|d| !in_denied(&comps(&d), denied))
}

#[tauri::command]
pub async fn create_coordination(coord: tauri::State<'_, Coord>, ask: Ask) -> Result<Created, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.create(ask)).await.map_err(|_| "busy".to_string())?
}

#[tauri::command]
pub async fn forget_coordination(coord: tauri::State<'_, Coord>, key: String) -> Result<Snapshot, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.forget(&key)).await.map_err(|_| "busy".to_string())?
}

/// Windows' own window to pick files, then whether each can be followed. Empty when the user gave up.
#[tauri::command]
pub async fn choose_coordination_files(app: tauri::AppHandle, coord: tauri::State<'_, Coord>, start: Option<String>) -> Result<Vec<Picked>, String> {
    let c = coord.inner().clone();
    let picked = crate::coord_pick::choose_files(app, start).await?;
    tauri::async_runtime::spawn_blocking(move || c.check_files(&picked)).await.map_err(|_| "busy".to_string())
}

/// The same for one whole folder. `None` when the user gave up.
#[tauri::command]
pub async fn choose_coordination_dir(app: tauri::AppHandle, coord: tauri::State<'_, Coord>, start: Option<String>) -> Result<Option<Picked>, String> {
    let c = coord.inner().clone();
    let Some(picked) = crate::coord_pick::choose_folder(app, start).await? else { return Ok(None) };
    tauri::async_runtime::spawn_blocking(move || Some(c.check_folder(&picked))).await.map_err(|_| "busy".to_string())
}
