//! Coordination view, folder side: finds the coordination folders of the projects the user added (`<project>\AI-Coordination` and
//! the folders right inside it) and those right inside the coordination root, reads the few documents that tell the state of a
//! mission, and lists the others. Read-only (`coord_papers.rs` writes, on the user's click only). A folder is never found through a path written in a document, no link is followed,
//! only the expected names are looked at, and nothing is read while the view is closed, unless the user asked for alerts.
//! The meaning of the documents is in `memcore_core::coord::folder`.
use super::*;
use memcore_core::coord::folder::Coordination;
use memcore_core::coord::made::{project_of, shared_by, Made};
use memcore_core::coord::privacy::Found;

pub const FOLDER: &str = "AI-Coordination";
/// Folders looked at in one place, entries listed in one folder, bytes read for one folder.
const MAX_FOLDERS: usize = 60;
const MAX_ENTRIES: usize = 3_000;
const MAX_FOLDER_READ: u64 = 4 << 20;
/// How often git is asked whether a coordination folder would leave with the project.
const EXPOSED_EVERY_MS: i64 = 60_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDto {
    pub name: String,
    /// ok | too_big | unreadable | invalid | waiting | missing (one the user chose, and that is gone). For a whole folder the user
    /// chose: missing | unreadable | empty (no text in it) | more (only its newest texts are followed)
    pub state: &'static str,
    pub size: u64,
    pub ms: i64,
    /// The user's own files only: where it is (they may be anywhere), and for a text found in a whole folder, whether it names the mission.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderDto {
    /// What the page sends back to name this folder: never a path.
    pub key: String,
    pub project: Option<String>,
    /// Where `sub` starts: `project` (its folder) or `coordination` (the root); `files`: the files the user chose (`coord_made.rs`).
    pub base: &'static str,
    pub sub: String,
    pub files: Vec<FileDto>,
    /// The mission whose place this one took; only said in a snapshot (`coord_next.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(flatten)]
    pub info: Coordination,
}

/// One place where coordinations are looked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceDto {
    /// `None`: the coordination root.
    pub project: Option<String>,
    /// ok | none (no coordination folder) | missing | refused
    pub state: &'static str,
    /// git would take the folder along with the project; `None` when it cannot tell.
    pub exposed: Option<bool>,
    /// There were more folders than are read.
    pub more: bool,
    /// Something there could not be read, and never was: it may hold a mission nobody knows of yet.
    #[serde(skip)]
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocText {
    pub name: String,
    pub text: String,
    pub found: Vec<Found>,
}

/// Where a folder of the snapshot is: kept here, never sent.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    pub base: PathBuf,
    pub dir: PathBuf,
    /// The mission of the documents, and whether they are in a project (or in the root).
    pub id: String,
    pub project: bool,
    /// The files the user chose. `None`: the documents of `dir`.
    pub own: Option<OwnFiles>,
}
#[derive(Debug, Clone)]
pub(super) struct OwnFiles {
    /// By the name shown.
    pub files: HashMap<String, PathBuf>,
    /// The folders followed whole.
    pub dirs: Vec<PathBuf>,
}
pub(super) type Spots = HashMap<String, Spot>;

pub(super) type Sig = Vec<(String, u64, i64)>;
pub(super) struct Known {
    sig: Sig,
    /// The teams of the forms it was read with (`print_of`).
    crew: u64,
    pub parsed: Vec<Coordination>,
    pub files: Vec<FileDto>,
    /// The documents said less than before: looked at once more before it is believed (a file being rewritten).
    waited: bool,
    /// One of its documents could not be read, and there is no earlier reading.
    blind: bool,
}

impl Known {
    /// A document was being written, or could not be read.
    pub fn unsure(&self) -> bool {
        self.sig.is_empty() && !self.files.is_empty()
    }
}

#[derive(Default)]
pub(super) struct Folders {
    known: HashMap<PathBuf, Known>,
    exposed: HashMap<PathBuf, (i64, Option<bool>)>,
    pub list: Vec<FolderDto>,
    pub places: Vec<PlaceDto>,
    pub spots: Spots,
    pub own: HashMap<String, super::made::OwnKnown>,
    /// The missions found in the files of one that waits for them.
    pub begun: Vec<super::next::Begun>,
}

impl Folders {
    pub(super) fn forget_dates(&mut self) {
        self.known.values_mut().for_each(|k| k.sig.clear());
        self.exposed.clear();
    }
}

/// The expected files and the folders of `dir`. On Windows the sizes and dates come with the listing: no file is opened.
pub(super) fn listing(dir: &Path) -> Option<(Sig, Vec<PathBuf>, bool)> {
    let (mut files, mut dirs, mut more) = (Vec::new(), Vec::new(), false);
    for (n, e) in fs::read_dir(dir).ok()?.flatten().enumerate() {
        if n >= MAX_ENTRIES {
            more = true;
            break;
        }
        let Ok(m) = e.metadata() else { continue };
        if is_link(&m) {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if m.is_dir() {
            if !name.starts_with('.') {
                dirs.push(e.path());
            }
        } else if folder::is_expected(&name) {
            files.push((name, m.len(), mtime_ms(&m)));
        }
    }
    files.sort();
    dirs.sort();
    Some((files, dirs, more))
}

/// A number that changes when a form says something else of its team.
fn print_of(made: &[Made]) -> u64 {
    made.iter().fold(0, |h, m| m.members.iter().fold(hash_of(h, format!("{}\0{}\0{}", m.id, m.inherited, m.project.as_deref().unwrap_or("")).as_bytes()), |h, x| x.agents.iter().fold(hash_of(h, format!("\0{}\0{}", x.name, x.lead).as_bytes()), |h, a| hash_of(h, format!("\x01{}\x01{}", a.name, a.about).as_bytes()))))
}

pub(super) fn plain_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// git lists the folder, or would add it: it would leave with the project. `None` outside a repository.
pub(super) fn would_leave(project: &Path, stop: &dyn Fn() -> bool) -> Option<bool> {
    let mut cmd = Command::new("git");
    cmd.args(["--no-optional-locks", "-c", "core.fsmonitor=false", "ls-files", "--cached", "--others", "--exclude-standard", "--directory", "--", FOLDER]).current_dir(project);
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(k);
    }
    match run_limited(cmd, GIT_TIMEOUT, stop) {
        Ok(out) => Some(!out.is_empty()),
        Err(RunErr::TooMuch) => Some(true),
        Err(_) => None,
    }
}

/// A new file of this folder would leave with a repository. Nothing sure from git, inside a repository, counts as yes.
pub(super) fn would_go_online(dir: &Path, name: &str) -> bool {
    if !dir.ancestors().any(|a| fs::symlink_metadata(a.join(".git")).is_ok()) {
        return false;
    }
    let mut cmd = Command::new("git");
    cmd.args(["--no-optional-locks", "-c", "core.fsmonitor=false", "check-ignore", "--", name]).current_dir(dir);
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(k);
    }
    // It prints the name when an exclusion rule covers it, and nothing otherwise.
    !run_limited(cmd, GIT_TIMEOUT, &|| false).is_ok_and(|out| !out.is_empty())
}

impl Folders {
    #[allow(clippy::too_many_arguments)]
    pub fn scan(&mut self, now: i64, s: &Settings, c: &Checked, pr: &Privacy, projects: &[(ProjectCfg, Result<PathBuf, &'static str>)], made: &[Made], ask_git: bool, stop: &dyn Fn() -> bool, beat: &dyn Fn()) {
        let before = std::mem::take(&mut self.known);
        let exposed_before = std::mem::take(&mut self.exposed);
        let (mut list, mut places, mut spots) = (Vec::new(), Vec::new(), Spots::new());
        let mut seen: HashSet<Vec<String>> = HashSet::from([comps(&c.root)]);
        let sources = std::iter::once((None, Ok(c.root.clone()))).chain(projects.iter().map(|(p, r)| (Some(p), r.clone())));
        for (project, at) in sources {
            if stop() {
                return;
            }
            let id = project.map(|p| p.id.clone());
            let mut place = PlaceDto { project: id.clone(), state: "ok", exposed: None, more: false, unread: false };
            let base = match at {
                Ok(b) => b,
                Err(e) => {
                    place.state = if e == "missing" { "missing" } else { "refused" };
                    places.push(place);
                    continue;
                }
            };
            let top = if project.is_some() { base.join(FOLDER) } else { base.clone() };
            // The root may itself be the folder of a project: read once.
            if project.is_some() && !seen.insert(comps(&top)) {
                places.push(place);
                continue;
            }
            if !plain_dir(&top) {
                place.state = if fs::symlink_metadata(&top).is_ok() { "refused" } else { "none" };
                places.push(place);
                continue;
            }
            let Some((files, dirs, more)) = listing(&top).filter(|_| !hits_denied(&top, &c.denied)) else {
                place.state = "refused";
                place.unread = !hits_denied(&top, &c.denied);
                places.push(place);
                continue;
            };
            place.more = more || dirs.len() > MAX_FOLDERS;
            let mut todo: Vec<(PathBuf, Sig)> = Vec::new();
            if project.is_some() {
                todo.push((top.clone(), files));
                let last = exposed_before.get(&base).copied().filter(|(t, _)| now - t < EXPOSED_EVERY_MS && now >= *t);
                // Behind a closed view, the last answer stays: git is not started for it.
                let got = last.or_else(|| ask_git.then(|| (now, would_leave(&base, stop)))).or_else(|| exposed_before.get(&base).copied());
                place.exposed = got.and_then(|g| g.1);
                if let Some(g) = got {
                    self.exposed.insert(base.clone(), g);
                }
                beat();
            }
            for d in dirs.into_iter().take(MAX_FOLDERS).filter(|d| !hits_denied(d, &c.denied)) {
                match listing(&d) {
                    Some((f, _, _)) => todo.push((d, f)),
                    None => place.unread = true,
                }
            }
            for (dir, sig) in todo {
                if sig.is_empty() {
                    continue;
                }
                let known = look(&dir, sig, before.get(&dir), s, pr, made, id.as_deref(), now);
                place.unread |= known.blind;
                let sub = dir.strip_prefix(&base).unwrap_or(Path::new("")).to_string_lossy().into_owned();
                for info in &known.parsed {
                    let key = format!("{:016x}", hash_of(0, format!("{}\0{}\0{}", id.as_deref().unwrap_or(""), sub.to_lowercase(), info.id).as_bytes()));
                    // A mission kept in the root belongs to the project it names, or else to the only one its identifier points to.
                    let owner = id.clone().or_else(|| project_of(&s.projects, &info.id, info.project_name.as_deref()).map(|p| p.id.clone()));
                    spots.insert(key.clone(), Spot { base: base.clone(), dir: dir.clone(), id: info.id.clone(), project: id.is_some(), own: None });
                    list.push(FolderDto { key, project: owner, base: if id.is_some() { "project" } else { "coordination" }, sub: sub.clone(), files: known.files.clone(), after: None, info: info.clone() });
                }
                self.known.insert(dir, known);
            }
            places.push(place);
            beat();
        }
        (self.list, self.places, self.spots) = (list, places, spots);
    }
}

impl Folders {
    /// Right after `scan`: the missions and the folders of the root that name no project, and whose letters several projects have. The others
    /// may say which one, and all of them count together: the same answer for a mission and for a folder.
    pub(super) fn share_letters(&mut self, missions: &mut [Mission], s: &Settings) {
        let at_root = |f: &&FolderDto| f.base == "coordination";
        let named = self.list.iter().filter(at_root).filter_map(|f| {
            let name = f.info.project_name.as_deref().filter(|n| !n.trim().is_empty())?;
            Some((f.info.id.clone(), project_named(&s.projects, name).map_or(name, |p| p.id.as_str()).to_string()))
        });
        let shared = docs::share_letters(missions, &s.projects, &named.collect::<Vec<_>>());
        for f in self.list.iter_mut().filter(|f| f.base == "coordination" && f.project.is_none() && f.info.project_name.as_deref().is_none_or(|n| n.trim().is_empty())) {
            f.project = shared_by(&shared, &s.projects, &f.info.id).cloned();
        }
    }
}

/// `project`: the one these documents are in. Those of the root belong to the one they name.
#[allow(clippy::too_many_arguments)]
pub(super) fn look(dir: &Path, sig: Sig, old: Option<&Known>, s: &Settings, pr: &Privacy, made: &[Made], project: Option<&str>, now: i64) -> Known {
    let crew = print_of(made);
    let keep = |o: &Known| (o.parsed.clone(), o.files.clone());
    if let Some(o) = old.filter(|o| o.sig == sig && o.crew == crew) {
        let (parsed, files) = keep(o);
        return Known { sig, crew, parsed, files, waited: o.waited, blind: o.blind };
    }
    let mut left = MAX_FOLDER_READ;
    let mut docs: Vec<(String, String)> = Vec::new();
    let mut again = false;
    let files: Vec<FileDto> = sig
        .iter()
        .map(|(name, size, ms)| {
            let mut state = "ok";
            if folder::is_read(name) {
                match read_limited(&dir.join(name), MAX_DOC.min(left)) {
                    Ok(g) => {
                        left -= g.size.min(left);
                        docs.push((name.clone(), String::from_utf8_lossy(&g.bytes).trim_start_matches('\u{feff}').to_string()));
                    }
                    Err(e) => {
                        state = match e {
                            DocErr::TooBig => "too_big",
                            DocErr::Invalid => "invalid",
                            DocErr::Unreadable => "unreadable",
                            DocErr::Waiting | DocErr::Missing => "waiting",
                        };
                        again |= matches!(state, "waiting" | "unreadable");
                    }
                }
            } else if *size > MAX_DOC {
                state = "too_big";
            }
            FileDto { name: name.clone(), state, size: *size, ms: *ms, path: None, about: None }
        })
        .collect();
    let names: Vec<String> = sig.iter().map(|f| f.0.clone()).collect();
    let mut parsed = folder::parse_with(&docs, &names, made, &s.owner_name, pr, now);
    // The team of a mission of another project, which has the same identifier, is not the one of this one.
    let other = |m: &Made| {
        let home = super::next::home_of(m, s);
        parsed.iter().filter(|c| !c.id.is_empty() && c.id.eq_ignore_ascii_case(&m.id)).any(|c| {
            let owner = project.or_else(|| project_of(&s.projects, &c.id, c.project_name.as_deref()).map(|p| p.id.as_str()));
            home.is_some() && owner.is_some() && home.as_deref() != owner
        })
    };
    let ours: Vec<Made> = made.iter().filter(|m| !other(m)).cloned().collect();
    if ours.len() < made.len() {
        parsed = folder::parse_with(&docs, &names, &ours, &s.owner_name, pr, now);
    }
    if let Some(o) = old {
        let less = o.parsed.iter().any(|p| !p.id.is_empty() && !parsed.iter().any(|n| n.id == p.id && (n.lots.len() >= p.lots.len() || !n.lots.is_empty())));
        if again || (less && !o.waited) {
            // The last good reading stays, and the next round looks again.
            return Known { sig: Vec::new(), crew, parsed: o.parsed.clone(), files, waited: less, blind: o.blind };
        }
    }
    Known { sig: if again { Vec::new() } else { sig }, crew, parsed, files, waited: false, blind: again }
}

impl Coord {
    /// The file or folder the page names by the key of a snapshot, checked again now.
    pub(super) fn spot(&self, key: &str, name: Option<&str>) -> Result<(PathBuf, Settings), &'static str> {
        let (spot, settings) = {
            let st = self.0.st();
            (st.spots.get(key).cloned().ok_or("gone")?, st.settings.clone())
        };
        let denied = denied_comps(&settings.denied);
        if let Some(own) = spot.own.as_ref().filter(|_| settings.enabled) {
            // Only the files the user chose, by the names shown, or the ones of a folder they chose whole.
            let (at, ok) = match (name, own.dirs.first()) {
                (Some(n), _) => own.files.get(n).map(|f| (f, super::made::allowed(f, &denied))).ok_or("refused")?,
                (None, Some(d)) => (d, super::made::allowed_dir(d, &denied)),
                (None, None) => own.files.values().min().map(|f| (f, super::made::allowed(f, &denied))).ok_or("gone")?,
            };
            return if ok { Ok((at.clone(), settings)) } else if at.exists() { Err("refused") } else { Err("gone") };
        }
        if !settings.enabled || name.is_some_and(|n| !folder::is_expected(n)) {
            return Err("refused");
        }
        if !spot.dir.is_dir() {
            return Err("gone");
        }
        // The folder may have become a link since it was listed.
        let inside = plain_dir(&spot.dir) && stays_inside(&spot.base, &spot.dir.join("x"), &mut HashMap::new());
        if !inside || hits_denied(&spot.dir, &denied) {
            return Err("refused");
        }
        Ok((name.map_or(spot.dir.clone(), |n| spot.dir.join(n)), settings))
    }

    /// The text of one document, on the user's click, with what it would give away.
    pub fn document(&self, key: &str, name: &str) -> Result<DocText, &'static str> {
        let (path, settings) = self.spot(key, Some(name))?;
        let got = read_limited(&path, MAX_DOC).map_err(|e| match e {
            DocErr::Missing => "gone",
            DocErr::TooBig => "too_big",
            DocErr::Unreadable | DocErr::Waiting => "busy",
            DocErr::Invalid => "refused",
        })?;
        let text = memcore_core::coord::own::decode(&got.bytes);
        let found = self.0.privacy(&settings).found(&text);
        Ok(DocText { name: name.to_string(), text, found })
    }

    /// The path to show in the file explorer: the document when it is there, its folder otherwise.
    pub fn place_of(&self, key: &str, name: Option<&str>) -> Result<PathBuf, &'static str> {
        let (path, _) = self.spot(key, name)?;
        if name.is_some() && stat_file(&path).is_none() {
            return Err("gone");
        }
        Ok(path)
    }
}

/// One document of a coordination folder, named by the key of the snapshot.
#[tauri::command]
pub async fn read_coordination_doc(coord: tauri::State<'_, Coord>, key: String, name: String) -> Result<DocText, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.document(&key, &name)).await.map_err(|_| "busy".to_string())?.map_err(String::from)
}

/// Shows a document in the file explorer (it is selected, not opened).
#[tauri::command]
pub async fn show_coordination_doc(app: tauri::AppHandle, coord: tauri::State<'_, Coord>, key: String, name: Option<String>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let c = coord.inner().clone();
    let path = tauri::async_runtime::spawn_blocking(move || c.place_of(&key, name.as_deref())).await.map_err(|_| "busy".to_string())?.map_err(String::from)?;
    app.opener().reveal_item_in_dir(path).map_err(|_| "failed".into())
}
