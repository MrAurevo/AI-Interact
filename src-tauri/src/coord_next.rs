//! Coordination view, what comes after a mission that is finished: its owner files it, or keeps its card for the next one with the same
//! team. The rules are in `memcore_core::coord::next`; here are the cards, the files of the user and what is kept, beside the tiles, in
//! `<data>/coordination-made.json`. Nothing is written in a project, and the next mission is never started from here.
use super::folders::{listing, plain_dir, FileDto, FolderDto, Folders, PlaceDto, FOLDER};
use super::made::{file_texts, has_disk, is_held, place_of, project_for};
use super::live_teams::{self, Sheet};
use super::*;
use memcore_core::coord::folder::{fill, key_of, may_be_same};
use memcore_core::coord::made::{base_of, id_for, split_id, Helper, Made, Mate, Over, Store, MAX_MADE};
use memcore_core::coord::next::{continued, end_of, highest_like, jobs_of, line_of, next_id, same_letters, Card, Continued, End, Link, Opened, Row};
use memcore_core::coord::own;
use memcore_core::coord::team::Sought;
use memcore_core::talks::{is_session_id, Ai};

/// A mission found in the files of one that waits: in the files of this tile, with its identifier when they give one.
pub(super) struct Begun {
    pub key: String,
    pub id: Option<String>,
    pub title: String,
    /// The newest date of these files.
    pub at_ms: i64,
}

/// What the page is told of a finished mission.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settled {
    pub key: String,
    /// ask | wait | close
    pub choice: String,
    pub id: String,
    pub next: String,
    pub project: Option<String>,
    pub private: bool,
    pub title: String,
    pub level: String,
    pub members: Vec<Mate>,
    pub since_ms: i64,
}

fn same_id(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}
/// The project of a row in the settings of now: by its folder, as another project may have taken its id.
fn project_of_row<'a>(r: &Row, projects: &'a [ProjectCfg]) -> Option<&'a ProjectCfg> {
    let at = place_of(&r.project_path);
    projects.iter().find(|p| !at.is_empty() && place_of(&p.path) == at)
}
fn tile_of<'a>(key: &str, store: &'a Store) -> Option<&'a Made> {
    let k = key.strip_prefix("f:").or(key.strip_prefix("c:"))?;
    store.list.iter().find(|m| m.key == k)
}

/// Every card of the page, by the rules of `cardsOf` in `ui/coordination/board-model.js`: the folders, the missions of the root that
/// have none, then the tiles whose documents are not written yet.
fn cards_of(folders: &[FolderDto], missions: &[Mission], store: &Store, s: &Settings) -> Vec<Card> {
    let apart = |a: Option<&str>, b: Option<&str>| a.is_some() && b.is_some() && a != b;
    let cfg = |id: Option<&str>| s.projects.iter().find(|p| Some(p.id.as_str()) == id);
    let card = |key: String, id: &str, p: Option<&ProjectCfg>, private: bool, end: End| Card {
        key, id: id.to_string(), project: p.map(|p| p.id.clone()), project_path: p.map(|p| p.path.clone()).unwrap_or_default(), named: String::new(), private: p.map_or(private, |p| p.private),
        title: String::new(), level: String::new(), members: Vec::new(), done: 0, total: 0, end, begun: false,
    };
    // The tile of a card, when it was made here.
    let tile = |id: &str, p: Option<&str>| store.list.iter().find(|m| !m.is_own() && same_id(&m.id, id) && !apart(project_for(m, &s.projects).map(|p| p.id.as_str()), p));
    let (mut out, mut shown): (Vec<Card>, HashSet<&str>) = (Vec::new(), HashSet::new());
    for f in folders.iter().filter(|f| !f.info.id.is_empty()) {
        let (own, p) = (f.base == "files", cfg(f.project.as_deref()));
        let made = if own { store.list.iter().find(|m| m.key == f.key) } else { tile(&f.info.id, p.map(|p| p.id.as_str())) };
        if own && made.is_none() {
            continue; // taken off while it was read
        }
        shown.extend(made.map(|m| m.key.as_str()));
        let key = format!("f:{}", f.key);
        let kept = store.follow.row(&key).is_some();
        let end = match end_of(&f.info, own) {
            // Its files no longer say anything of it, or are away: what was known of a finished mission stays.
            End::Open if own && (is_blind(&f.files, kept, f.info.progress.as_ref().is_some_and(|p| p.done < p.total)) || kept && f.info.state == "ready") => End::Unsure,
            e => e,
        };
        // What the documents do not say, the form of the tile does.
        let mut info = f.info.clone();
        if let Some(m) = made.filter(|_| !own) {
            fill(&mut info, &m.members, &m.level, &s.owner_name, &Privacy::default());
        }
        let said = info.members.iter().map(|m| Mate { name: m.name.clone(), role: m.role.clone().unwrap_or_default(), lead: m.lead, agents: m.agents.iter().map(|a| Helper { name: a.name.clone(), about: a.about.clone() }).collect() }).collect::<Vec<_>>();
        let c = card(key, &f.info.id, p, made.is_some_and(|m| m.private), end);
        out.push(Card {
            named: f.info.project_name.clone().filter(|_| p.is_none()).unwrap_or_default(),
            begun: !matches!(f.info.state, "assigned" | "waiting" | "ready"),
            title: f.info.title.clone().unwrap_or_default(),
            level: info.level.map(String::from).or_else(|| made.map(|m| m.level.clone())).unwrap_or_default(),
            members: if said.is_empty() { made.map(|m| m.members.clone()).unwrap_or_default() } else { said },
            done: f.info.progress.as_ref().map_or(0, |p| p.done),
            total: f.info.progress.as_ref().map_or(0, |p| p.total),
            ..c
        });
    }
    for m in missions {
        let p = m.project.as_ref().and_then(|n| memcore_core::coord::project_named(&s.projects, &n.value));
        let id = p.map(|p| p.id.as_str());
        if folders.iter().any(|f| same_id(&f.info.id, &m.id) && !apart(f.project.as_deref(), id)) {
            continue;
        }
        let end = match m.status.value.as_str() {
            "completed" => End::Finished,
            "cancelled" => End::Cancelled,
            "unknown" => End::Unsure,
            _ => End::Open,
        };
        let made = tile(&m.id, id);
        shown.extend(made.map(|m| m.key.as_str()));
        let key = format!("m:{}", m.id);
        let (before, kept) = (store.follow.links.iter().find(|l| l.key == key), store.follow.row(&key));
        let is_owner = |n: &str| n.eq_ignore_ascii_case("owner") || (!s.owner_name.trim().is_empty() && n.trim().to_lowercase() == s.owner_name.trim().to_lowercase());
        let lead = m.owner.as_ref().map(|o| o.value.clone()).filter(|n| !n.trim().is_empty() && !is_owner(n));
        let team = made.map(|m| &m.members).or(before.map(|l| &l.members)).or(kept.map(|r| &r.members)).cloned().unwrap_or_default();
        out.push(Card {
            named: m.project.as_ref().filter(|_| p.is_none()).map(|n| n.value.clone()).unwrap_or_default(),
            begun: !matches!(m.status.value.as_str(), "planned" | "ready"),
            title: m.title.as_ref().map(|t| t.value.clone()).unwrap_or_default(),
            level: made.map(|m| &m.level).or(before.map(|l| &l.level)).or(kept.map(|r| &r.level)).cloned().unwrap_or_default(),
            members: with_lead(team, lead.as_deref()),
            done: kept.map_or(0, |r| r.done),
            total: kept.map_or(0, |r| r.total),
            ..card(key, &m.id, p, made.is_some_and(|m| m.private), end)
        });
    }
    // Nothing was written for these: their message may not even be given yet.
    for m in store.list.iter().filter(|m| !m.found && !shown.contains(m.key.as_str())) {
        out.push(Card { title: m.title.clone(), level: m.level.clone(), members: m.members.clone(), ..card(format!("c:{}", m.key), &m.id, project_for(m, &s.projects), m.private, End::Open) });
    }
    out
}

/// The cards that are not closed, for the conversation behind each one (`coord_live.rs`): those of the missions at work, and those that wait
/// for the next one.
pub(super) fn sheets(folders: &[FolderDto], missions: &[Mission], store: &Store, s: &Settings) -> Vec<Sheet> {
    let mut homes: HashMap<String, Vec<String>> = HashMap::new();
    let mut out = Vec::new();
    for c in cards_of(folders, missions, store, s) {
        let choice = store.follow.row(&c.key).map_or("", |r| r.choice.as_str());
        let open = matches!(c.end, End::Open | End::Unsure) && choice != "close";
        if !open && !(c.end == End::Finished && matches!(choice, "ask" | "wait")) {
            continue;
        }
        let p = s.projects.iter().find(|p| Some(&p.id) == c.project.as_ref());
        let apart = |m: &Made| c.project.is_some() && project_for(m, &s.projects).is_some_and(|p| Some(&p.id) != c.project.as_ref());
        let made = tile_of(&c.key, store).or_else(|| store.list.iter().find(|m| !m.is_own() && same_id(&m.id, &c.id) && !apart(m)));
        let folder = if c.project_path.is_empty() { made.map(|m| m.folder.clone()).unwrap_or_default() } else { c.project_path.clone() };
        let home = homes.entry(folder).or_insert_with_key(|f| resolve_dir(f).map(|d| comps(&d)).unwrap_or_default()).clone();
        let talk = made.map(|m| &m.draft["talk"]).and_then(|t| Some((Ai::named(t["ai"].as_str()?)?, t["id"].as_str().filter(|i| is_session_id(i))?.to_string())));
        let line = line_of(&c).map(|l| live_teams::key_of("line", &l)).unwrap_or_default();
        let sought = Sought { home: Some(home.join("\0")).filter(|h| !h.is_empty()), names: p.map(|p| p.label.clone()).into_iter().chain(home.last().cloned()).collect(), jobs: jobs_of(&c.members) };
        out.push(Sheet { line, key: c.key, private: c.private, home, sought, talk, open });
    }
    out
}

/// Files of the user's own that say nothing sure right now: one of them is away, held by another program or too long, and its tasks are not
/// seen. `kept`: something was said of this mission already, and a file that holds no text by now leaves it as it is. `busy`: a task that is
/// not finished was read in another one, and this mission is at work whatever the rest says. Only what was said of it waits for a file that
/// is held for a moment: these tasks may be the ones of the next mission.
fn is_blind(files: &[FileDto], kept: bool, busy: bool) -> bool {
    files.iter().any(|f| match f.state {
        "waiting" | "unreadable" => kept || !busy,
        "missing" | "too_big" => !busy,
        "invalid" => kept && !busy,
        _ => false,
    })
}

/// Two tiles that follow a same file, or a same folder.
pub(super) fn share_files(a: &Made, b: &Made) -> bool {
    a.files.iter().any(|f| b.files.contains(f)) || a.dirs.iter().any(|d| b.dirs.contains(d))
}

/// The project a tile or a link belongs to in the settings of now, to tell apart the missions of two projects with the same identifier.
/// `None`: nobody knows. One whose project left the settings belongs to none of those that are there.
pub(super) fn home_of(m: &Made, s: &Settings) -> Option<String> {
    let gone = || if m.project_path.is_empty() { m.project.clone() } else { Some(String::new()) };
    project_for(m, &s.projects).map(|p| p.id.clone()).or_else(gone)
}

/// The missions that are there when the owner chooses to wait: none of them is the next one. What cannot be looked at now will be at the
/// first look that can (`Row::unread`). Gives the texts of its own files.
fn know(r: &mut Row, cards: &[Card], places: &[PlaceDto], store: &Store, s: &Settings) -> Vec<(String, String)> {
    let (tile, denied) = (tile_of(&r.key, store).filter(|m| m.is_own()), denied_comps(&s.denied));
    let texts = tile.map(|m| file_texts(m, &denied)).unwrap_or_default();
    // The folder of the project is not there: that says nothing when this mission is kept elsewhere, unless a whole disk is away.
    let seen = if tile.is_some() { !texts.is_empty() } else { r.key.starts_with("m:") || cards.iter().any(|c| c.key == r.key) };
    let away = |p: &PlaceDto| p.project == r.project && p.state == "missing" && !(seen && has_disk(Path::new(&r.project_path)));
    let about = |p: &PlaceDto| r.project.is_none() || p.project.is_none() || p.project == r.project;
    let read = places.iter().any(|p| p.project == r.project) && !places.iter().any(|p| about(p) && p.unread || away(p));
    r.unread = !read || tile.is_some_and(|m| is_held(m, &denied));
    let apart = |c: &Card| r.project.is_some() && c.project.is_some() && c.project != r.project;
    let taken: Vec<String> = cards.iter().filter(|c| !apart(c)).map(|c| c.id.clone()).collect();
    if let Some(m) = tile.filter(|_| !texts.is_empty()) {
        let what = own::Own { id: &m.id, members: &m.members, since: m.created_ms, files_ms: Some(now_ms()), old: &m.old, inherited: m.inherited, past: &m.past, over: m.over.as_ref(), ..own::Own::default() };
        let b = own::before(&texts, &what, &taken);
        (r.old, r.left) = (b.old, b.left);
        r.know(b.ids);
    }
    r.know(taken);
    texts
}

/// This team, led by the AI that the line of the mission names.
fn with_lead(mut team: Vec<Mate>, lead: Option<&str>) -> Vec<Mate> {
    let Some(name) = lead else { return team };
    let i = team.iter().position(|m| may_be_same(&key_of(&m.name), &key_of(name))).unwrap_or_else(|| {
        team.push(Mate { name: name.to_string(), ..Mate::default() });
        team.len() - 1
    });
    team.iter_mut().enumerate().for_each(|(n, m)| m.lead = n == i);
    team.sort_by_key(|m| !m.lead);
    team
}

/// The tiles, and for the missions that follow another one without a tile of their own, the team they have from it.
pub(super) fn with_links(store: &Store) -> Vec<Made> {
    let mut out = store.list.clone();
    for l in &store.follow.links {
        if !store.list.iter().any(|m| same_id(&m.id, &l.id) && (m.project.is_none() || l.project.is_none() || m.project == l.project)) {
            out.push(Made { id: l.id.clone(), project: l.project.clone(), members: l.members.clone(), inherited: true, found: true, ..Made::default() });
        }
    }
    out
}

/// An AI of a team for the page: what was written of it in a form or in the documents may name a private project.
pub(super) fn shown(m: &Mate, pr: &Privacy) -> Mate {
    Mate { name: pr.clean(&m.name), role: pr.clean(&m.role), lead: m.lead, agents: m.agents.iter().map(|a| Helper { name: pr.clean(&a.name), about: pr.clean(&a.about) }).collect() }
}

/// What the documents of a mission do not say, from the one whose place it took. What the form of its own tile says comes first.
pub(super) fn fill_all(folders: &mut [FolderDto], missions: &mut [Mission], store: &Store, s: &Settings, pr: &Privacy) {
    let of = |l: &Link| -> (Vec<Mate>, String) {
        let made = store.list.iter().find(|m| !m.is_own() && !m.inherited && same_id(&m.id, &l.id) && project_for(m, &s.projects).map(|p| p.id.as_str()) == l.project.as_deref());
        made.map_or((l.members.clone(), l.level.clone()), |m| (m.members.clone(), m.level.clone()))
    };
    missions.iter_mut().for_each(|m| (m.level, m.members) = (None, Vec::new()));
    for l in &store.follow.links {
        if let Some(f) = folders.iter_mut().find(|f| f.base != "files" && l.key.strip_prefix("f:") == Some(f.key.as_str())) {
            let (team, level) = of(l);
            fill(&mut f.info, &team, &level, &s.owner_name, pr);
        }
        if let Some(m) = missions.iter_mut().find(|m| l.key.strip_prefix("m:") == Some(m.id.as_str())) {
            let (team, level) = of(l);
            m.level = Some(level).filter(|l| !l.is_empty());
            let team = with_lead(team, m.owner.as_ref().map(|o| o.value.as_str()).filter(|n| memcore_core::coord::agents::ai_of(n).is_some()));
            m.members = team.iter().map(|m| shown(m, pr)).collect();
        }
    }
}

impl Shared {
    /// For the page: the missions that are finished, and what was said of each.
    pub(super) fn settled_list(&self, s: &Settings) -> Vec<Settled> {
        let pr = self.privacy(s);
        let show = |r: &Row| {
            let p = project_of_row(r, &s.projects);
            let private = p.map_or(r.private, |p| p.private);
            Settled {
                key: r.key.clone(), choice: r.choice.clone(), id: r.id.clone(), next: r.next.clone(), project: p.map(|p| p.id.clone()), private,
                title: if private { String::new() } else { pr.clean(&r.title) }, level: r.level.clone(), members: r.members.iter().map(|m| shown(m, &pr)).collect(), since_ms: r.since_ms,
            }
        };
        self.made().follow.rows.iter().map(show).collect()
    }

    /// For the page: the missions that are not over while another one goes on with their work.
    pub(super) fn continued_list(&self, body: &Body, s: &Settings) -> Vec<Continued> {
        continued(&cards_of(&body.folders, &body.missions, &self.made(), s))
    }

    /// Each mission that took the place of another one says which.
    pub(super) fn say_after(&self, body: &mut Body) {
        let store = self.made();
        for l in &store.follow.links {
            if let Some(f) = body.folders.iter_mut().find(|f| l.key.strip_prefix("f:") == Some(f.key.as_str())) {
                f.after = Some(l.after.clone());
            } else if let Some(m) = body.missions.iter_mut().find(|m| l.key.strip_prefix("m:") == Some(m.id.as_str())) {
                m.after = Some(l.after.clone());
            }
        }
    }

    fn save_made(&self, store: &Store) {
        if let Err(e) = save_json(&self.made_file(), store) {
            log(&format!("coordination: list not saved: {e}"));
        }
    }

    /// After the documents were read: what is finished since the last look, and what follows. `true`: the page has something to show.
    pub(super) fn follow(&self, read: &Folders, missions: &[Mission], s: &Settings, stop: &dyn Fn() -> bool) -> bool {
        // Being changed right now: the next round looks again.
        let Ok(_one) = self.set_lock.try_lock() else { return false };
        if stop() {
            return false; // these documents were read under settings that are no longer those in use
        }
        let mut store = self.made();
        let before = store.follow.clone();
        for r in &mut store.follow.rows {
            r.project = project_of_row(r, &s.projects).map(|p| p.id.clone());
        }
        let cards = cards_of(&read.list, missions, &store, s);
        // Nobody knew its project, and now its documents or the other ones say it: the next mission is looked for there.
        for r in store.follow.rows.iter_mut().filter(|r| r.project.is_none() && r.project_path.is_empty()) {
            if let Some(c) = cards.iter().find(|c| c.key == r.key && c.project.is_some()) {
                (r.project, r.project_path, r.private) = (c.project.clone(), c.project_path.clone(), r.private || c.private);
                r.named.clear();
                if r.private {
                    r.title.clear();
                }
            }
        }
        let late: Vec<Row> = store.follow.rows.iter().filter(|r| r.choice == "wait" && r.unread).cloned().collect();
        for mut r in late {
            know(&mut r, &cards, &read.places, &store, s);
            if let Some(x) = store.follow.rows.iter_mut().find(|x| x.key == r.key) {
                *x = r;
            }
        }
        store.follow.look(&cards, now_ms());
        let ended = end_tiles(&mut store);
        let moved = store.follow != before;
        if moved || ended {
            self.save_made(&store);
        }
        let told = |f: &memcore_core::coord::next::Follow| (f.rows.clone(), f.links.clone());
        ended || moved && told(&store.follow) != told(&before)
    }

    /// A mission goes on in the files of the one that waits there: it gets a tile of its own, with the same team, and the other one is over.
    /// `None`: the list is being changed right now, so that nothing was looked at.
    pub(super) fn take_over(&self, begun: Vec<Begun>, s: &Settings, stop: &dyn Fn() -> bool) -> Option<bool> {
        let _one = self.set_lock.try_lock().ok()?;
        if stop() {
            return None;
        }
        let mut store = self.made();
        let mut moved = false;
        for b in begun {
            let key = format!("f:{}", b.key);
            let (Some(m), Some(r)) = (tile_of(&key, &store).cloned(), store.follow.row(&key).filter(|r| r.choice == "wait").cloned()) else { continue };
            let Some(id) = b.id.or_else(|| Some(r.next.clone())).filter(|i| super::made::is_name(i)).or_else(|| free_id(&m, &store)) else { continue };
            if store.list.iter().any(|x| same_id(&x.id, &id) && x.folder == m.folder) {
                continue; // it has a tile already: that one follows (`Follow::look`)
            }
            if store.list.len() >= MAX_MADE {
                let Some(i) = store.list.iter().position(|x| x.key != m.key && (x.found || x.over.is_some())) else {
                    log("coordination: too many tiles, the next mission has none");
                    continue;
                };
                store.list.remove(i);
            }
            if let Some((base, n)) = split_id(&id) {
                let top = store.numbers.entry(base.to_string()).or_default();
                *top = n.max(*top);
            }
            let project = project_for(&m, &s.projects);
            let next = format!("{:016x}", hash_of(now_ms() as u64, format!("next\0{}\0{id}", m.key).as_bytes()));
            store.list.push(Made {
                key: next.clone(), id: id.clone(), project: project.map(|p| p.id.clone()), project_path: project.map_or(m.project_path.clone(), |p| p.path.clone()), private: project.map_or(m.private, |p| p.private),
                folder: m.folder.clone(), title: if project.map_or(m.private, |p| p.private) { String::new() } else { b.title.chars().take(200).collect() }, level: if r.level.is_empty() { m.level.clone() } else { r.level.clone() },
                members: if r.members.is_empty() { m.members.clone() } else { r.members.clone() }, files: m.files.clone(), dirs: m.dirs.clone(), old: r.old.clone(),
                // Its files were written since the choice: it has begun.
                created_ms: r.since_ms.min(b.at_ms - 1).max(0), inherited: true, past: m.past.iter().cloned().chain([m.id.clone()]).collect(), ..Made::default()
            });
            store.follow.hand_over(&key, &format!("f:{next}"), &id, project.map(|p| p.id.clone()));
            store.follow.open.insert(format!("f:{next}"), Opened { id, project: project.map(|p| p.id.clone()) });
            moved = true;
        }
        if moved {
            end_tiles(&mut store);
            self.save_made(&store);
        }
        Some(moved)
    }
}

/// An identifier for a mission whose files give none, after one that has no number.
fn free_id(m: &Made, store: &Store) -> Option<String> {
    let base = base_of(m.project.as_deref().unwrap_or("project"));
    let kept = store.list.iter().filter_map(|x| split_id(&x.id)).filter(|(b, _)| *b == base).map(|x| x.1).max().unwrap_or(0);
    let n = kept.max(store.numbers.get(&base).copied().unwrap_or(0)) + 1;
    (n <= 9999).then(|| id_for(&base, n))
}

/// A tile followed in files of the user's own whose place was taken in these same files: they are about the next mission by now.
fn end_tiles(store: &mut Store) -> bool {
    let mut moved = false;
    let Store { list, follow, .. } = store;
    let tiles: Vec<Made> = list.iter().filter(|m| m.is_own()).cloned().collect();
    for m in list.iter_mut().filter(|m| m.is_own() && m.over.is_none()) {
        let Some(r) = follow.rows.iter().find(|r| r.choice == "close" && r.key.get(2..) == Some(m.key.as_str())) else { continue };
        let here = |l: &Link| tiles.iter().any(|t| t.key != m.key && l.key.get(2..) == Some(t.key.as_str()) && share_files(t, m));
        if follow.links.iter().any(|l| same_id(&l.after, &r.id) && l.project == r.project && here(l)) {
            m.over = Some(Over { tasks: r.old.clone(), done: r.done, total: r.total });
            moved = true;
        }
    }
    moved
}

impl Coord {
    /// The highest number used for missions with the letters of `id`: in the names of the folders and in the lists of the root and of the
    /// project, in the files of the user, and among those this app gave.
    fn highest_number(&self, id: &str, project: Option<&ProjectCfg>, s: &Settings, store: &Store, texts: &[(String, String)]) -> u32 {
        let denied = denied_comps(&s.denied);
        let places = [project.map(|p| Path::new(&p.path).join(FOLDER)), resolve_dir(&s.root).ok()];
        let mut top = texts.iter().map(|(_, t)| highest_like(t, id)).max().unwrap_or(0);
        for at in places.into_iter().flatten().filter(|d| plain_dir(d) && !hits_denied(d, &denied)) {
            let dirs = listing(&at).map(|l| l.1).unwrap_or_default();
            let names = dirs.iter().filter_map(|d| d.file_name()).map(|n| highest_like(&n.to_string_lossy(), id)).max().unwrap_or(0);
            let list = read_limited(&at.join("TASKS.md"), MAX_DOC).map_or(0, |g| highest_like(&own::decode(&g.bytes), id));
            top = top.max(names).max(list);
        }
        let given = store.numbers.iter().filter(|(b, _)| same_letters(&id_for(b, 1), id)).map(|x| *x.1).max().unwrap_or(0);
        top.max(given)
    }

    /// The owner's choice for a mission that is finished: `wait` for the next one, `close` it, or `ask` again. Only kept by this app.
    pub fn settle(&self, key: &str, choice: &str) -> Result<Snapshot, String> {
        if !matches!(choice, "ask" | "wait" | "close") {
            return Err("gone".into());
        }
        let sh = self.0.clone();
        let _one = sh.set_lock.lock().unwrap_or_else(|p| p.into_inner());
        let (s, folders, missions, places) = {
            let st = sh.st();
            (st.settings.clone(), st.body.folders.clone(), st.body.missions.clone(), st.body.places.clone())
        };
        let mut store = sh.made().clone();
        let cards = cards_of(&folders, &missions, &store, &s);
        let (card, row) = (cards.iter().find(|c| c.key == key), store.follow.row(key).cloned());
        let mut r = match (card, row) {
            (None, None) => return Err("gone".into()),
            (Some(c), Some(r)) if matches!(c.end, End::Finished | End::Unsure) => {
                let mut r = r;
                if c.end == End::Finished {
                    r.take(c);
                }
                r
            }
            (Some(c), None) if c.end == End::Finished => Row::of(c, choice, now_ms()),
            (Some(_), _) => return Err("not_finished".into()),
            // Its documents were tidied or deleted: what was kept of it is enough.
            (None, Some(r)) => r,
        };
        let project = project_of_row(&r, &s.projects);
        r.project = project.map(|p| p.id.clone());
        if choice == "close" {
            r.apart.clear();
        } else if store.follow.row(key).is_none_or(|x| x.choice == "close") {
            r.take_back(&cards, &store.follow.links);
        }
        (r.choice, r.since_ms) = (choice.into(), now_ms());
        (r.known, r.left, r.unread) = (Vec::new(), Vec::new(), false);
        let texts = if choice == "wait" { know(&mut r, &cards, &places, &store, &s) } else { Vec::new() };
        if choice != "close" {
            let top = self.highest_number(&r.id, project, &s, &store, &texts);
            r.next = next_id(&r.id, cards.iter().map(|c| c.id.as_str()), top);
            store.follow.undo(&r.id, r.project.as_deref());
        }
        store.follow.open.remove(key);
        store.follow.rows.retain(|x| x.key != key);
        store.follow.rows.push(r);
        save_json(&sh.made_file(), &store).map_err(|e| {
            log(&format!("coordination: list not saved: {e}"));
            "not_saved".to_string()
        })?;
        *sh.made() = store;
        Ok(self.changed(true))
    }
}

/// What a finished mission becomes. Errors: `gone`, `not_finished`, `not_saved`.
#[tauri::command]
pub async fn settle_coordination(coord: tauri::State<'_, Coord>, key: String, choice: String) -> Result<Snapshot, String> {
    let c = coord.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.settle(&key, &choice)).await.map_err(|_| "busy".to_string())?
}
