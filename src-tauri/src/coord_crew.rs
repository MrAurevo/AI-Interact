//! Looks for the team a project already has: the files that describe its agents, in the folders of the tools (`.claude/agents`,
//! `.codex/agents`…) or in folders of their own, and the texts that say who does what. One look on the user's action, never in the
//! background: nothing is written and nothing is kept. Only names and a short line on each agent leave this module. No link is
//! followed and the forbidden folders stay out. What the names and the texts mean is in `memcore_core::coord::{agents, crew}`.
use super::folders::plain_dir;
use super::look::under;
use super::*;
use memcore_core::coord::agents::{self, Def};
use memcore_core::coord::crew::{self, Crew, Filed, Told};
use memcore_core::coord::{existing, own};
use serde::Deserialize;

const MAX_LISTED: usize = 2_000;
/// Agent files and texts opened in one look.
const MAX_OPENED: usize = 400;
const MAX_AGENT: u64 = 512 * 1024;
const MAX_DEPTH: usize = 3;
const CREW_TIME: Duration = Duration::from_secs(4);

/// How much the place where an agent was found says about it.
#[derive(Clone, Copy, PartialEq)]
enum Trust {
    /// Made for agents: everything there is one.
    Sure,
    /// Offered when nothing in the file says that it is one.
    Offered,
    /// Only what says by itself that it is one.
    Clear,
}

/// What the user adds to the folder of the project.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Also {
    /// The files and the folders chosen to follow the work.
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    /// The folders given because they hold agents.
    pub agent_dirs: Vec<String>,
}

struct Search<'a> {
    denied: &'a [Vec<String>],
    end: Instant,
    left: usize,
    more: bool,
    scope: &'static str,
    files: Vec<Filed>,
    texts: Vec<Told>,
    read: HashSet<Vec<String>>,
}

impl Search<'_> {
    /// The folders and the files right inside, by name.
    fn list(&mut self, dir: &Path) -> (Vec<String>, Vec<String>) {
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        if Instant::now() > self.end {
            self.more = true;
            return (dirs, files);
        }
        let Ok(all) = fs::read_dir(dir) else { return (dirs, files) };
        for (n, e) in all.flatten().enumerate() {
            if n >= MAX_LISTED {
                self.more = true;
                break;
            }
            let Ok(m) = e.metadata() else { continue };
            if is_link(&m) || in_denied(&comps(&e.path()), self.denied) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if m.is_dir() { dirs.push(name) } else { files.push(name) }
        }
        dirs.sort();
        files.sort();
        (dirs, files)
    }
    /// The text of a file, once in a look.
    fn text(&mut self, at: &Path, max: u64) -> Option<String> {
        if self.left == 0 || Instant::now() > self.end {
            self.more = true;
            return None;
        }
        if in_denied(&comps(at), self.denied) || stat_file(at).is_none() || !self.read.insert(comps(at)) {
            return None;
        }
        self.left -= 1;
        let g = read_limited(at, max).ok()?;
        (!own::is_binary(&g.bytes)).then(|| own::decode(&g.bytes))
    }
    fn add(&mut self, def: Def, from: String, ai: &str, on: bool) {
        self.files.push(Filed { def, from, ai: ai.to_string(), scope: self.scope, on: on && self.scope != "user" });
    }

    /// A folder made for agents: a file each, or a folder each.
    fn agents_dir(&mut self, dir: &Path, from: &str, ai: &str, trust: Trust, depth: usize) {
        let (dirs, files) = self.list(dir);
        let mut found: Vec<(Def, String)> = Vec::new();
        for f in files {
            let Some(stem) = agents::stem_of(&f).filter(|s| !agents::is_aside(s)) else { continue };
            let Some(text) = self.text(&dir.join(&f), MAX_AGENT) else { continue };
            found.extend(agents::read(&f, &stem, &text).into_iter().map(|d| (d, under(from, &f))));
        }
        // Beside files that say what they are, one that does not is a note on them.
        let any = found.iter().any(|(d, _)| d.clear);
        for (d, from) in found {
            let on = d.clear || agents::is_role(&d.name) || (trust == Trust::Sure && !any);
            if on || trust != Trust::Clear {
                self.add(d, from, ai, on);
            }
        }
        for d in dirs.into_iter().filter(|d| !agents::is_other(d) && !existing::is_skipped(d)) {
            let (at, name) = (dir.join(&d), under(from, &d));
            if agents::is_agents_dir(&d, true) && depth < MAX_DEPTH {
                self.agents_dir(&at, &name, ai, trust, depth + 1);
            } else {
                self.one_or_many(&at, &d, &name, ai, trust, depth + 1);
            }
        }
    }

    /// A folder among agents: one of them with its papers (`dev/AGENT.md`), or several that go together (`web/react.md`).
    fn one_or_many(&mut self, dir: &Path, name: &str, from: &str, ai: &str, trust: Trust, depth: usize) {
        let (dirs, files) = self.list(dir);
        let (mut main, mut others) = (None::<(usize, Def, String)>, Vec::new());
        for f in files {
            let Some(stem) = agents::stem_of(&f) else { continue };
            let rank = agents::main_rank(&stem, name);
            if rank.is_none() && agents::is_aside(&stem) {
                continue;
            }
            let Some(text) = self.text(&dir.join(&f), MAX_AGENT) else { continue };
            let own = if rank.is_some() { name } else { stem.as_str() };
            for d in agents::read(&f, own, &text) {
                match rank {
                    Some(r) if main.as_ref().is_none_or(|m| r < m.0) => main = Some((r, d, under(from, &f))),
                    Some(_) => {}
                    None => others.push((d, under(from, &f))),
                }
            }
        }
        let job = agents::is_role(name);
        let group: Vec<(Def, String)> = others.iter().filter(|(d, _)| d.clear || (agents::is_role(&d.name) && main.is_none())).cloned().collect();
        if !group.is_empty() {
            for (d, f) in group.into_iter().chain(main.filter(|m| m.1.clear).map(|m| (m.1, m.2))) {
                self.add(d, f, ai, true);
            }
        } else if let Some((rank, d, f)) = main {
            let on = d.clear || job || (rank < agents::LOOSE && trust != Trust::Clear);
            if on {
                self.add(d, f, ai, true);
                return;
            }
        } else if let Some((d, _)) = others.into_iter().next().filter(|_| job) {
            self.add(Def { name: name.to_string(), ..d }, from.to_string(), ai, true);
            return;
        }
        if depth < MAX_DEPTH {
            for d in dirs.into_iter().filter(|d| !agents::is_other(d) && !existing::is_skipped(d)) {
                self.one_or_many(&dir.join(&d), &d, &under(from, &d), ai, trust, depth + 1);
            }
        }
    }

    /// The folder of a tool: where it keeps its agents, and those somebody put there under a name of their own (`.claude/dev`).
    fn tool_dir(&mut self, dir: &Path, name: &str, from: &str, ai: &str) {
        let (dirs, files) = self.list(dir);
        for d in dirs {
            let (at, sub) = (dir.join(&d), under(from, &d));
            if agents::is_agents_dir(&d, true) {
                self.agents_dir(&at, &sub, ai, Trust::Sure, 0);
            } else if agents::may_be_one(name, &d) {
                self.one_or_many(&at, &d, &sub, ai, Trust::Offered, 1);
            } else if d.eq_ignore_ascii_case("rules") {
                self.team_texts(&at, &sub, ai);
            }
        }
        for f in files.iter().filter(|f| existing::is_text(f)) {
            let Some(stem) = agents::stem_of(f).filter(|s| !agents::is_aside(s) && (agents::is_role(s) || crew::is_team_text(s))) else { continue };
            let Some(text) = self.text(&dir.join(f), MAX_AGENT) else { continue };
            self.either(f, &stem, &text, under(from, f), ai);
        }
    }
    /// A text that is an agent, or that speaks of them.
    fn either(&mut self, file: &str, stem: &str, text: &str, from: String, ai: &str) {
        let said = crew::team_in(text, ai);
        let defs = agents::read(file, stem, text);
        let one = defs.iter().any(|d| d.clear) || (said.is_empty() && agents::is_role(stem) && !crew::is_team_text(stem));
        if one {
            defs.into_iter().for_each(|d| self.add(d, from.clone(), ai, true));
        }
        self.texts.push(Told { from, ai: ai.to_string(), said });
    }
    /// The texts of a folder whose name says that they hold the team.
    fn team_texts(&mut self, dir: &Path, from: &str, ai: &str) {
        for f in self.list(dir).1.into_iter().filter(|f| existing::is_text(f) && agents::stem_of(f).is_some_and(|s| crew::is_team_text(&s))) {
            if let Some(text) = self.text(&dir.join(&f), MAX_DOC) {
                self.texts.push(Told { from: under(from, &f), ai: ai.to_string(), said: crew::team_in(&text, ai) });
            }
        }
    }

    /// A project, or a folder that holds the same things. `at`: how its files are named to the user.
    fn project(&mut self, base: &Path, at: &dyn Fn(&str) -> String) {
        let (dirs, files) = self.list(base);
        let mut inside = HashMap::new();
        // What the AIs read by themselves, with the texts these ask to read.
        for (path, ai) in existing::RULES.iter().chain([(".github/AGENTS.md", "Copilot")].iter()) {
            let file = base.join(path);
            if stat_file(&file).is_none() || !stays_inside(base, &file, &mut inside) {
                continue;
            }
            let shown = files.iter().find(|f| f.eq_ignore_ascii_case(path)).cloned().unwrap_or_else(|| path.replace('/', std::path::MAIN_SEPARATOR_STR));
            let Some(text) = self.text(&file, MAX_DOC) else { continue };
            self.texts.push(Told { from: at(&shown), ai: ai.to_string(), said: crew::team_in(&text, ai) });
            for more in crew::imports(&text).into_iter().filter(|p| !p.starts_with(['~', '/'])) {
                let to = file.parent().unwrap_or(base).join(more.trim_start_matches("./"));
                let Some(to) = fs::canonicalize(&to).ok().and_then(strip_verbatim).filter(|t| t.starts_with(base)) else { continue };
                if let (Some(text), Some(rel)) = (self.text(&to, MAX_DOC), to.strip_prefix(base).ok().map(|r| r.to_string_lossy().into_owned())) {
                    self.texts.push(Told { from: at(&rel), ai: ai.to_string(), said: crew::team_in(&text, ai) });
                }
            }
        }
        for (f, ai) in agents::IN_ONE.iter().filter_map(|(n, ai)| files.iter().find(|f| f.eq_ignore_ascii_case(n)).map(|f| (f.clone(), *ai))) {
            let Some(text) = self.text(&base.join(&f), MAX_AGENT) else { continue };
            let stem = agents::stem_of(&f).unwrap_or_else(|| f.clone());
            agents::read(&f, &stem, &text).into_iter().for_each(|d| self.add(d, at(&f), ai, true));
        }
        for d in dirs {
            let (dir, from) = (base.join(&d), at(&d));
            if let Some(ai) = agents::tool(&d) {
                self.tool_dir(&dir, &d, &from, ai);
            } else if agents::is_agents_dir(&d, false) {
                self.agents_dir(&dir, &from, "", Trust::Sure, 0);
            } else if agents::may_be_tool(&d) || agents::may_hold(&d) {
                for x in self.list(&dir).0.into_iter().filter(|x| agents::is_agents_dir(x, !agents::may_hold(&d))) {
                    self.agents_dir(&dir.join(&x), &under(&from, &x), "", if agents::may_hold(&d) { Trust::Offered } else { Trust::Sure }, 0);
                }
                if agents::may_hold(&d) {
                    self.team_texts(&dir, &from, "");
                }
            }
        }
        for f in files.iter().filter(|f| existing::is_text(f) && agents::stem_of(f).is_some_and(|s| crew::is_team_text(&s))) {
            if let Some(text) = self.text(&base.join(f), MAX_DOC) {
                self.texts.push(Told { from: at(f), ai: String::new(), said: crew::team_in(&text, "") });
            }
        }
    }
}

/// The AI a path belongs to: the one of the tool whose folder it is in.
fn ai_of_path(p: &Path) -> &'static str {
    p.components().rev().find_map(|c| agents::tool(&c.as_os_str().to_string_lossy())).unwrap_or("")
}

/// `base`: the project, links resolved. `home`: where the agents of every project are. `denied`: every forbidden folder.
pub fn crew_of(base: Option<&Path>, also: &Also, home: Option<&Path>, denied: &[Vec<String>], pr: &Privacy) -> Crew {
    let mut s = Search { denied, end: Instant::now() + CREW_TIME, left: MAX_OPENED, more: false, scope: "project", files: Vec::new(), texts: Vec::new(), read: HashSet::new() };
    if let Some(b) = base {
        s.project(b, &|f| f.to_string());
    }
    s.scope = "added";
    let full = |p: &Path| p.to_string_lossy().into_owned();
    // From the project when it is inside: the same name as the one found there.
    let shown = |p: &Path| base.and_then(|b| p.strip_prefix(b).ok()).filter(|r| !r.as_os_str().is_empty()).map_or_else(|| full(p), |r| full(r));
    for f in also.files.iter().take(memcore_core::coord::made::MAX_FILES) {
        let at = PathBuf::from(f);
        let Some(name) = at.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|_| is_full_path(f)) else { continue };
        if let (Some(text), Some(stem)) = (s.text(&at, MAX_DOC), agents::stem_of(&name)) {
            s.either(&name, &stem, &text, shown(&at), ai_of_path(&at));
        }
    }
    let dirs = also.agent_dirs.iter().map(|d| (d, Trust::Offered)).chain(also.dirs.iter().map(|d| (d, Trust::Clear)));
    for (d, trust) in dirs.take(20) {
        let Ok(at) = resolve_dir(d) else { continue };
        if in_denied(&comps(&at), denied) || base == Some(&at) {
            continue;
        }
        let (name, from, ai) = (at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), shown(&at), ai_of_path(&at));
        if agents::tool(&name).is_some() {
            s.tool_dir(&at, &name, &from, ai);
            continue;
        }
        s.project(&at, &|f| under(&from, f));
        s.agents_dir(&at, &from, ai, if trust == Trust::Offered && agents::is_agents_dir(&name, true) { Trust::Sure } else { trust }, 0);
        s.team_texts(&at, &from, ai);
    }
    s.scope = "user";
    for (p, ai) in agents::AT_HOME.iter().filter(|_| home.is_some()) {
        let at = home.unwrap().join(p);
        if plain_dir(&at) && !hits_denied(&at, denied) {
            s.agents_dir(&at, &under("~", &p.replace('/', std::path::MAIN_SEPARATOR_STR)), ai, Trust::Sure, 0);
        }
    }
    let mut out = crew::gather(s.files, s.texts, pr);
    out.more |= s.more;
    out
}

/// The home folder of the user, where the tools keep the agents of every project.
pub(super) fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// The team once the user added files or folders to the project: looked at again as a whole.
#[tauri::command]
pub async fn look_for_agents(coord: tauri::State<'_, Coord>, path: String, also: Also, denied: Option<Vec<String>>) -> Result<Crew, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = c.0.st().settings.clone();
        let out = super::look::forbidden(&s, &denied.unwrap_or_default());
        let base = resolve_dir(&path).ok().filter(|b| !in_denied(&comps(b), &out));
        crew_of(base.as_deref(), &also, home().as_deref(), &out, &Privacy::new(&private_words(&s)))
    })
    .await
    .map_err(|_| "busy".to_string())
}
