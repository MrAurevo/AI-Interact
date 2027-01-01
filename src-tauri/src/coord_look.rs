//! Looks at one folder the user names, for what is already there to make several AIs work together: so that the page can offer to
//! go on with it instead of starting again (`ui/coordination/existing.js`). One look on the user's action, never in the background;
//! nothing is written, and nothing is kept. No link is followed, the forbidden folders stay out, and only the follow-up documents are
//! opened here; the other texts are named, so that the user can choose among them. What the names mean is in
//! `memcore_core::coord::existing`. The team already there, its agents and the rule files that speak of them: `coord_crew.rs`.
use super::folders::{plain_dir, FOLDER};
use super::*;
use memcore_core::coord::existing;
use memcore_core::coord::folder::{state_of, Coordination};
use std::path::{MAIN_SEPARATOR, MAIN_SEPARATOR_STR};

const MAX_CHILDREN: usize = 200;
const MAX_ENTRIES: usize = 3_000;
const MAX_READ: u64 = 4 << 20;
const MAX_OPEN: usize = 12;
const MAX_PLACES: usize = 20;
const MAX_TEXTS: usize = 40;
const LOOK_TIME: Duration = Duration::from_secs(5);

/// A name under a folder, as this system writes it.
pub(super) fn under(folder: &str, name: &str) -> String {
    format!("{folder}{MAIN_SEPARATOR_STR}{name}")
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RuleSeen {
    pub path: String,
    /// The AI that reads it by itself; "" when several do.
    pub ai: &'static str,
    /// A folder of rules: named, but it cannot be chosen as a file.
    pub dir: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceSeen {
    /// From the folder looked at: "" is that folder.
    pub sub: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MemberSeen {
    pub name: String,
    pub role: Option<String>,
    pub lead: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionSeen {
    pub sub: String,
    pub id: String,
    pub title: Option<String>,
    pub state: &'static str,
    pub level: Option<&'static str>,
    pub members: Vec<MemberSeen>,
    pub updated_ms: Option<i64>,
    /// Written in documents that speak of several missions.
    #[serde(skip)]
    shared: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Seen {
    /// The folder that was looked at, links resolved.
    pub folder: String,
    pub rules: Vec<RuleSeen>,
    pub places: Vec<PlaceSeen>,
    /// Other texts that may be shared between AIs, from the folder looked at: only the user knows.
    pub texts: Vec<String>,
    /// The missions still open, the latest first.
    pub missions: Vec<MissionSeen>,
    pub closed: usize,
    /// The folders right inside that have a coordination folder of their own.
    pub projects: Vec<String>,
    /// The AIs and the agents already there.
    pub crew: memcore_core::coord::crew::Crew,
    /// Nothing is in it yet, but what tools hide (`.git`): a new project.
    pub blank: bool,
    /// There was more than what is looked at.
    pub more: bool,
}

/// What is in one folder, by name: the known documents, the folders, and the other texts.
#[derive(Default)]
struct Names {
    files: Vec<String>,
    dirs: Vec<String>,
    texts: Vec<String>,
}
fn names(dir: &Path, more: &mut bool) -> Names {
    let (mut files, mut dirs, mut texts) = (Vec::new(), Vec::new(), Vec::new());
    let Ok(list) = fs::read_dir(dir) else { return Names::default() };
    for (n, e) in list.flatten().enumerate() {
        if n >= MAX_ENTRIES {
            *more = true;
            break;
        }
        let Ok(m) = e.metadata() else { continue };
        if is_link(&m) {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if m.is_dir() {
            if !existing::is_skipped(&name) {
                dirs.push(name);
            }
        } else if existing::is_known(&name) || folder::is_expected(&name) {
            files.push(name);
        } else if existing::is_text(&name) {
            texts.push(name);
        }
    }
    files.sort();
    dirs.sort();
    texts.sort();
    if dirs.len() > MAX_CHILDREN {
        dirs.truncate(MAX_CHILDREN);
        *more = true;
    }
    Names { files, dirs, texts }
}

/// Nothing was put in this folder yet. A folder that cannot be read is not said to be empty.
fn is_blank(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|list| {
        list.flatten().all(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with('.') || ["desktop.ini", "thumbs.db"].contains(&n.as_str())
        })
    })
}

fn seen_mission(sub: &str, c: Coordination, shared: bool) -> MissionSeen {
    let members = c.members.into_iter().map(|m| MemberSeen { name: m.name, role: m.role, lead: m.lead }).collect();
    MissionSeen { sub: sub.to_string(), id: c.id, title: c.title, state: c.state, level: c.level, members, updated_ms: c.updated_ms, shared }
}

/// An AI named `claude` in a line of the app is shown as the others are.
fn capital(name: &str) -> String {
    let mut c = name.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The missions written in the documents of one folder.
#[allow(clippy::too_many_arguments)]
fn missions(dir: &Path, sub: &str, files: &[String], s: &Settings, pr: &Privacy, now: i64, left: &mut u64, more: &mut bool) -> Vec<MissionSeen> {
    let mut docs: Vec<(String, String)> = Vec::new();
    for name in files.iter().filter(|n| folder::is_read(n) || DOCS.iter().any(|d| d.eq_ignore_ascii_case(n))) {
        match read_limited(&dir.join(name), MAX_DOC.min(*left)) {
            Ok(g) => {
                *left -= g.size.min(*left);
                docs.push((name.clone(), String::from_utf8_lossy(&g.bytes).trim_start_matches('\u{feff}').to_string()));
            }
            Err(DocErr::Missing) => {}
            Err(_) => *more = true,
        }
    }
    let parsed = folder::parse(&docs, files, &s.owner_name, pr, now);
    let shared = parsed.len() > 1;
    let mut out: Vec<MissionSeen> = parsed.into_iter().map(|c| seen_mission(sub, c, shared)).collect();
    // A list of many missions, or one written without the lines of this app: what its sentences say.
    let input: Vec<DocIn> = docs.iter().filter(|(n, _)| DOCS.iter().any(|d| d.eq_ignore_ascii_case(n))).map(|(name, text)| DocIn { name, text }).collect();
    let cfg = DocsCfg { privacy: pr.clone(), ..DocsCfg::new(&s.owner_name, now) };
    for m in docs::parse(&input, &cfg).missions {
        let state = state_of(&m.status.value, "");
        if state != "unknown" && !out.iter().any(|o| o.id == m.id) {
            let members = m.owner.iter().filter(|o| !o.value.eq_ignore_ascii_case(&s.owner_name)).map(|o| MemberSeen { name: capital(&o.value), role: None, lead: true }).collect();
            let updated_ms = m.updated.as_ref().and_then(|u| docs::parse_instant(&u.value)).map(|u| u.0);
            out.push(MissionSeen { sub: sub.to_string(), id: m.id, title: m.title.map(|t| t.value), state, level: None, members, updated_ms, shared: true });
        }
    }
    out
}

/// The forbidden folders: those of the settings always count, with the ones typed in the form and not saved yet.
pub(super) fn forbidden(s: &Settings, typed: &[String]) -> Vec<Vec<String>> {
    denied_comps(&s.denied).into_iter().chain(denied_comps(&typed.iter().filter(|d| is_full_path(d)).cloned().collect::<Vec<_>>())).collect()
}

/// `denied`: forbidden folders typed in the form and not saved yet. `home`: where the agents of every project are.
pub fn look_at(s: &Settings, denied: &[String], path: &str, home: Option<&Path>, now: i64) -> Result<Seen, &'static str> {
    let base = resolve_dir(path).map_err(|e| if e == DirErr::Missing { "missing" } else { "refused" })?;
    let out = forbidden(s, denied);
    // Around a forbidden folder is fine (it is stepped over); inside one is not.
    if in_denied(&comps(&base), &out) {
        return Err("refused");
    }
    let free = |sub: &str| !in_denied(&comps(&base.join(sub)), &out);
    let pr = Privacy::new(&private_words(s));
    let end = Instant::now() + LOOK_TIME;
    let mut more = false;

    let mut inside = HashMap::new();
    let mut rules = existing::RULES
        .iter()
        .filter(|(p, _)| free(p))
        .filter(|(p, _)| {
            let at = base.join(p);
            (stat_file(&at).is_some() || plain_dir(&at)) && stays_inside(&base, &at, &mut inside)
        })
        .map(|&(path, ai)| RuleSeen { path: path.to_string(), ai, dir: base.join(path).is_dir() })
        .collect::<Vec<_>>();

    let Names { files: top_files, dirs: top, mut texts } = names(&base, &mut more);
    // `agent.md` is shown as it is written, and once.
    for r in &mut rules {
        if let Some(i) = texts.iter().position(|t| t.eq_ignore_ascii_case(&r.path)) {
            r.path = texts.remove(i);
        } else if let Some(t) = top_files.iter().find(|t| t.eq_ignore_ascii_case(&r.path)) {
            r.path = t.clone();
        }
    }
    let mut todo: Vec<(String, Vec<String>)> = vec![(String::new(), top_files)];
    let mut projects = Vec::new();
    for d in top.into_iter().filter(|d| free(d)) {
        if Instant::now() > end {
            more = true;
            break;
        }
        let Names { files, dirs, texts: inside } = names(&base.join(&d), &mut more);
        todo.push((d.clone(), files));
        // One level further only where a follow-up is usually kept.
        if d.eq_ignore_ascii_case(FOLDER) || ["docs", "doc", ".ai", ".agents", ".coordination", ".ai-coordination"].iter().any(|k| d.eq_ignore_ascii_case(k)) {
            texts.extend(inside.into_iter().map(|t| under(&d, &t)));
            for x in dirs.iter().map(|x| under(&d, x)).filter(|x| free(x)) {
                let n = names(&base.join(&x), &mut more);
                texts.extend(n.texts.into_iter().map(|t| under(&x, &t)));
                todo.push((x.clone(), n.files));
            }
        } else if dirs.iter().any(|x| x.eq_ignore_ascii_case(FOLDER)) && free(&under(&d, FOLDER)) {
            projects.push(d);
        }
    }

    // A few known names alone (`notes.md`) are not a follow-up, and may be the file the user shares.
    for (sub, files) in todo.iter().filter(|(_, f)| !existing::is_followed(f)) {
        texts.extend(files.iter().filter(|f| !rules.iter().any(|r| sub.is_empty() && r.path == **f)).map(|f| if sub.is_empty() { f.clone() } else { under(sub, f) }));
    }
    texts.sort_by_key(|t| (t.matches(MAIN_SEPARATOR).count(), t.to_lowercase()));
    texts.dedup();
    more |= texts.len() > MAX_TEXTS;
    texts.truncate(MAX_TEXTS);

    let (mut places, mut all, mut left) = (Vec::new(), Vec::new(), MAX_READ);
    for (sub, files) in todo.into_iter().filter(|(_, f)| existing::is_followed(f)) {
        if places.len() >= MAX_PLACES || Instant::now() > end {
            more = true;
            break;
        }
        all.extend(missions(&base.join(&sub), &sub, &files, s, &pr, now, &mut left, &mut more));
        places.push(PlaceSeen { sub, files });
    }
    // The same mission told in a general list and in its own folder: its own folder says more.
    let own: HashSet<String> = all.iter().filter(|m| !m.shared).map(|m| m.id.clone()).collect();
    all.retain(|m| !m.shared || !own.contains(&m.id));
    let closed = all.iter().filter(|m| !existing::is_open(m.state)).count();
    all.retain(|m| existing::is_open(m.state));
    all.sort_by_key(|m| std::cmp::Reverse(m.updated_ms.unwrap_or(0)));
    more |= all.len() > MAX_OPEN;
    all.truncate(MAX_OPEN);
    let crew = super::crew::crew_of(Some(&base), &Default::default(), home, &out, &pr);
    Ok(Seen { folder: base.to_string_lossy().into_owned(), rules, places, texts, missions: all, closed, projects, crew, blank: is_blank(&base), more })
}

/// What the folder named by the user already has to coordinate several AIs.
#[tauri::command]
pub async fn look_for_coordination(coord: tauri::State<'_, Coord>, path: String, denied: Option<Vec<String>>) -> Result<Seen, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = c.0.st().settings.clone();
        look_at(&s, &denied.unwrap_or_default(), &path, super::crew::home().as_deref(), now_ms())
    })
    .await
    .map_err(|_| "busy".to_string())?
    .map_err(String::from)
}
