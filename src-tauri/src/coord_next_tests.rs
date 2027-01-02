//! Tests of `coord_next.rs`: a child of `coord::tests`, for its helpers. Made-up projects in a temporary folder only.
use super::*;
use crate::coord::next::Settled;
use memcore_core::coord::made::{Made, Mate, Store};

const T0: i64 = 1_798_300_000_000;
const TEAM: &str = "\n| Lot | Responsable | État |\n|---|---|---|\n| Pictures | Claude (dev) | {1} |\n| Cut | Claude (tests) | {1} |\n| Sound | Codex | {2} |\n";

fn put(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}
fn line(id: &str, status: &str) -> String {
    format!("<!-- mission id=\"{id}\" status=\"{status}\" owner=\"claude\" title=\"About {id}\" updated=\"2026-12-26T10:00+01:00\" -->\n")
}
fn table(a: &str, b: &str) -> String {
    TEAM.replace("{1}", a).replace("{2}", b)
}
/// The project of these tests, in the settings as `films`.
struct Place {
    e: Env,
    dir: PathBuf,
    c: Coord,
    w: Worker,
    now: i64,
}
impl Place {
    fn new(private: bool) -> Place {
        let e = env();
        let dir = e.tmp.path().join("films");
        fs::create_dir_all(&dir).unwrap();
        let mut s = settings(&e);
        s["projects"] = serde_json::json!([{ "id": "films", "label": "Films", "path": dir.to_string_lossy(), "prefixes": [], "private": private }]);
        let c = coord(&e, s);
        save_settings(&c.0.file(), &c.0.st().settings.clone()).unwrap();
        c.0.st().open_until = i64::MAX;
        let w = Worker::new(c.0.clone());
        Place { e, dir, c, w, now: T0 }
    }
    fn mission(&self, id: &str, text: &str) {
        put(&self.dir.join("AI-Coordination").join(id).join("TASKS.md"), &format!("# {id}\n{text}"));
    }
    /// The next round of the same worker, which reads the documents.
    fn look(&mut self) -> Snapshot {
        self.now += 60_000;
        self.w.last_docs = 0;
        self.w.step(0, self.now);
        let st = self.c.0.st();
        self.c.0.snapshot(&st, self.now)
    }
    /// The app is closed and opened again: only what is on the disk is left. Its own thread does not start: these tests drive the
    /// rounds, and a second reader would publish what it read earlier over them.
    fn restart(&mut self) {
        let file = self.c.0.file();
        let kept = load_settings(&file).unwrap();
        save_settings(&file, &Settings { enabled: false, ..kept.clone() }).unwrap();
        self.c = Coord::new(self.e.live.clone());
        save_settings(&file, &kept).unwrap();
        self.c.0.st().settings = kept;
        assert!(!self.c.0.st().running);
        self.c.0.st().open_until = i64::MAX;
        self.w = Worker::new(self.c.0.clone());
    }
    fn settle(&self, key: &str, choice: &str) -> Result<Snapshot, String> {
        let r = self.c.settle(key, choice);
        self.c.0.st().open_until = i64::MAX;
        r
    }
    fn kept(&self) -> String {
        fs::read_to_string(self.c.0.made_file()).unwrap_or_default()
    }
}
fn rows(s: &Snapshot) -> Vec<(&str, &str, &str)> {
    s.settled.iter().map(|r| (r.id.as_str(), r.choice.as_str(), r.next.as_str())).collect()
}
fn row<'a>(s: &'a Snapshot, id: &str) -> &'a Settled {
    s.settled.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row for {id}: {:?}", rows(s)))
}
fn folder_of<'a>(s: &'a Snapshot, id: &str) -> &'a crate::coord::folders::FolderDto {
    s.body.folders.iter().find(|f| f.info.id == id).unwrap_or_else(|| panic!("no card for {id}"))
}
fn team_of(s: &Snapshot, id: &str) -> Vec<String> {
    let of = |m: &memcore_core::coord::folder::Member| format!("{}{} [{}] {}", m.name, if m.lead { "*" } else { "" }, m.agents.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" "), m.role.as_deref().unwrap_or("-"));
    folder_of(s, id).info.members.iter().map(of).collect()
}
fn everything(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let (mut out, mut left) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(d) = left.pop() {
        for f in fs::read_dir(d).unwrap().flatten() {
            if f.path().is_dir() { left.push(f.path()) } else { out.push((f.path(), fs::read(f.path()).unwrap())) }
        }
    }
    out.sort();
    out
}
/// VIDEOS-01 seen open, then finished.
fn finished(private: bool) -> (Place, String) {
    let mut p = Place::new(private);
    p.mission("VIDEOS-01", &(line("VIDEOS-01", "in_progress") + "Niveau : avancé\n" + &table("Terminée", "En cours")));
    assert!(p.look().settled.is_empty());
    p.mission("VIDEOS-01", &(line("VIDEOS-01", "completed") + "Niveau : avancé\n" + &table("Terminée", "Terminée")));
    let s = p.look();
    assert_eq!(rows(&s), [("VIDEOS-01", "ask", "VIDEOS-02")]);
    let key = s.settled[0].key.clone();
    (p, key)
}

#[test]
fn the_next_mission_takes_the_place_of_the_finished_one_with_the_same_team() {
    let (mut p, key) = finished(false);
    let s = p.look();
    let before = team_of(&s, "VIDEOS-01");
    assert_eq!(before, ["Claude* [dev tests] -", "Codex [] -"]);
    let r = row(&s, "VIDEOS-01");
    assert_eq!((r.project.as_deref(), r.private, r.title.as_str(), r.level.as_str(), r.members.len()), (Some("films"), false, "About VIDEOS-01", "advanced", 2));
    assert_eq!(key, format!("f:{}", folder_of(&s, "VIDEOS-01").key), "the key of the card on the page");
    let files = everything(&p.dir);
    let s = p.settle(&key, "wait").unwrap();
    assert_eq!(rows(&s), [("VIDEOS-01", "wait", "VIDEOS-02")]);
    assert_eq!(rows(&p.look()), [("VIDEOS-01", "wait", "VIDEOS-02")]);
    assert_eq!(everything(&p.dir), files, "nothing is written in the project");
    // The leader writes the next one: no team, no level in it yet.
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!(rows(&s), [("VIDEOS-01", "close", "VIDEOS-02")]);
    let new = folder_of(&s, "VIDEOS-02");
    assert_eq!((new.after.as_deref(), new.info.level, team_of(&s, "VIDEOS-02")), (Some("VIDEOS-01"), Some("advanced"), before.clone()));
    assert!(folder_of(&s, "VIDEOS-01").after.is_none());
    // The same after a restart, and what the new documents say wins.
    p.restart();
    assert_eq!(team_of(&p.look(), "VIDEOS-02"), before);
    p.mission("VIDEOS-02", &(line("VIDEOS-02", "in_progress") + "Niveau : simple\n" + &table("En cours", "À faire").replace("Codex", "Gemini").replace("(dev)", "(painter)").replace("(tests)", "(writer)")));
    let s = p.look();
    assert_eq!((team_of(&s, "VIDEOS-02"), folder_of(&s, "VIDEOS-02").info.level), (vec!["Claude* [painter writer] -".to_string(), "Gemini [] -".into()], Some("simple")));
    // It is finished in its turn.
    p.mission("VIDEOS-02", &(line("VIDEOS-02", "completed") + &table("Terminée", "Terminée")));
    let s = p.look();
    assert_eq!(rows(&s), [("VIDEOS-01", "close", "VIDEOS-02"), ("VIDEOS-02", "ask", "VIDEOS-03")]);
}

#[test]
fn a_tile_made_with_the_button_hands_its_roles_and_agents_on() {
    let mut p = Place::new(false);
    let ask = serde_json::from_value(serde_json::json!({
        "path": p.dir.to_string_lossy(), "title": "The sea", "level": "standard", "files": [], "draft": {},
        "members": [{ "name": "Claude", "role": "Pictures", "lead": true, "agents": [{ "name": "painter", "about": "draws" }] }, { "name": "Codex", "role": "Sound", "lead": false }],
    })).unwrap();
    let id = p.c.create(ask).unwrap().id;
    p.restart();
    assert_eq!(id, "films-001");
    p.look();
    p.mission(&id, &(line(&id, "in_progress") + &table("En cours", "En cours").replace(" (dev)", "").replace(" (tests)", " (painter)")));
    p.look();
    p.mission(&id, &(line(&id, "completed") + &table("Terminée", "Terminée").replace(" (dev)", "").replace(" (tests)", " (painter)")));
    let s = p.look();
    assert_eq!(rows(&s), [("films-001", "ask", "films-002")]);
    p.settle(&s.settled[0].key, "wait").unwrap();
    p.mission("films-002", &line("films-002", "ready"));
    let s = p.look();
    assert_eq!(team_of(&s, "films-002"), ["Claude* [painter] Pictures", "Codex [] Sound"]);
    assert_eq!(folder_of(&s, "films-002").info.level, Some("standard"));
}

#[test]
fn missions_kept_in_the_root_follow_each_other_too() {
    let mut p = Place::new(false);
    let root = p.e.root.join("TASKS.md");
    let of = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
    put(&root, &format!("# Missions\n{}", of("VIDEOS-01", "in_progress")));
    p.look();
    put(&root, &format!("# Missions\n{}", of("VIDEOS-01", "completed")));
    let s = p.look();
    assert_eq!((rows(&s), s.settled[0].key.as_str(), s.settled[0].project.as_deref()), (vec![("VIDEOS-01", "ask", "VIDEOS-02")], "m:VIDEOS-01", Some("films")));
    p.settle("m:VIDEOS-01", "wait").unwrap();
    put(&root, &format!("# Missions\n{}{}", of("VIDEOS-01", "completed"), of("VIDEOS-02", "in_progress")));
    let s = p.look();
    let m = s.body.missions.iter().find(|m| m.id == "VIDEOS-02").unwrap();
    assert_eq!((m.after.as_deref(), m.members.iter().map(|m| (m.name.to_lowercase(), m.lead)).collect::<Vec<_>>()), (Some("VIDEOS-01"), vec![("claude".to_string(), true)]));
    assert_eq!(row(&s, "VIDEOS-01").choice, "close");
    // It gets a folder of its own: its card has another key, and still follows.
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!(folder_of(&s, "VIDEOS-02").after.as_deref(), Some("VIDEOS-01"));
}

/// The missions that are one card with the one that goes on with their work, by identifier.
fn going(s: &Snapshot) -> Vec<(String, String)> {
    let id = |k: &str| s.body.folders.iter().find(|f| k == format!("f:{}", f.key)).map(|f| f.info.id.clone()).or_else(|| k.strip_prefix("m:").map(String::from)).unwrap_or_else(|| panic!("no card for {k}"));
    s.continues.iter().map(|c| (id(&c.key), id(&c.by))).collect()
}
fn pair(a: &str, b: &str) -> Vec<(String, String)> {
    vec![(a.to_string(), b.to_string())]
}
/// A mission at work whose documents name the whole team, or finished.
fn full(id: &str, status: &str) -> String {
    let (a, b) = if status == "completed" { ("Terminée", "Terminée") } else { ("Terminée", "En cours") };
    line(id, status) + &table(a, b)
}

#[test]
fn a_mission_that_goes_on_with_the_same_team_is_one_card_then_takes_the_place_without_a_question() {
    let mut p = Place::new(false);
    p.mission("VIDEOS-01", &full("VIDEOS-01", "in_progress"));
    assert!(p.look().continues.is_empty());
    // The same team, in another order.
    let other = "\n| Lot | Responsable | État |\n|---|---|---|\n| Sound | Codex | En cours |\n| Cut | Claude (tests) | À faire |\n| Pictures | Claude (dev) | En cours |\n";
    p.mission("VIDEOS-02", &(line("VIDEOS-02", "in_progress") + other));
    let s = p.look();
    assert_eq!((going(&s), rows(&s)), (pair("VIDEOS-01", "VIDEOS-02"), vec![]));
    assert!(s.body.folders.iter().all(|f| f.after.is_none()), "nothing took a place yet");
    p.restart();
    assert_eq!(going(&p.look()), pair("VIDEOS-01", "VIDEOS-02"));
    p.mission("VIDEOS-01", &full("VIDEOS-01", "completed"));
    let files = everything(&p.dir);
    let s = p.look();
    assert_eq!((rows(&s), folder_of(&s, "VIDEOS-02").after.as_deref(), going(&s)), (vec![("VIDEOS-01", "close", "")], Some("VIDEOS-01"), vec![]));
    assert_eq!(everything(&p.dir), files, "nothing is written in the project");
    // Its owner takes it back: the question is there, and stays.
    let key = s.settled[0].key.clone();
    for choice in ["ask", "wait"] {
        p.settle(&key, choice).unwrap();
        for _ in 0..2 {
            let s = p.look();
            assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), folder_of(&s, "VIDEOS-02").after.is_none()), (choice, true));
        }
        p.restart();
    }
    // The one after that is the next one.
    p.mission("VIDEOS-03", &full("VIDEOS-03", "in_progress"));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), folder_of(&s, "VIDEOS-03").after.as_deref(), going(&s)), ("close", Some("VIDEOS-01"), pair("VIDEOS-02", "VIDEOS-03")));
}

#[test]
fn a_mission_of_several_words_that_has_its_folder_is_shown_once() {
    let mut p = Place::new(false);
    for status in ["in_progress", "completed"] {
        p.mission("HUB-ATL-06", &full("HUB-ATL-06", status));
        put(&p.e.root.join("TASKS.md"), &line("HUB-ATL-06", status).replace(" -->", " project=\"films\" -->"));
        let s = p.look();
        assert_eq!((s.body.skipped, s.body.missions.len(), s.body.folders.len()), (0, 1, 1), "{status}");
        assert_eq!(rows(&s).len(), usize::from(status == "completed"), "one card, one question");
    }
}

#[test]
fn a_planned_mission_keeps_its_card_until_the_one_before_is_over() {
    let mut p = Place::new(false);
    p.mission("VIDEOS-01", &full("VIDEOS-01", "in_progress"));
    p.mission("VIDEOS-02", &full("VIDEOS-02", "planned"));
    p.mission("VIDEOS-03", &full("VIDEOS-03", "ready"));
    assert_eq!(going(&p.look()), vec![]);
    p.mission("VIDEOS-02", &full("VIDEOS-02", "in_progress"));
    assert_eq!(going(&p.look()), pair("VIDEOS-01", "VIDEOS-02"));
    p.mission("VIDEOS-02", &full("VIDEOS-02", "planned"));
    p.mission("VIDEOS-01", &full("VIDEOS-01", "completed"));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), folder_of(&s, "VIDEOS-02").after.as_deref(), going(&s)), ("close", Some("VIDEOS-01"), vec![]), "it takes the place all the same");
    // The same in the list of the root.
    let mut p = Place::new(false);
    let root = p.e.root.join("TASKS.md");
    let of = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
    for (status, want) in [("planned", vec![]), ("ready", vec![]), ("in_progress", pair("VIDEOS-01", "VIDEOS-02"))] {
        put(&root, &format!("# Missions\n{}{}", of("VIDEOS-01", "in_progress"), of("VIDEOS-02", status)));
        assert_eq!(going(&p.look()), want, "{status}");
    }
}

#[test]
fn a_tile_whose_message_is_not_given_yet_keeps_its_card() {
    let mut p = Place::new(false);
    let ask = serde_json::json!({
        "path": p.dir.to_string_lossy(), "title": "The sea", "level": "standard", "files": [], "draft": {},
        "members": [{ "name": "Claude", "role": "Pictures", "lead": true }, { "name": "Codex", "role": "Sound", "lead": false }],
    });
    for id in ["films-001", "films-002"] {
        assert_eq!(p.c.create(serde_json::from_value(ask.clone()).unwrap()).unwrap().id, id);
        p.restart();
        assert!(p.look().continues.is_empty(), "{id}");
        p.mission(id, &line(id, "in_progress"));
        let want = if id == "films-001" { vec![] } else { pair("films-001", id) };
        assert_eq!(going(&p.look()), want, "{id}");
    }
}

#[test]
fn two_projects_that_are_not_in_the_settings_are_told_apart_by_their_names() {
    for (a, b, one) in [("North", "South", false), ("", "", false), ("North", "north", true)] {
        let mut p = Place::new(false);
        let root = p.e.root.join("TASKS.md");
        let of = |id: &str, status: &str, project: &str| if project.is_empty() { line(id, status) } else { line(id, status).replace(" -->", &format!(" project=\"{project}\" -->")) };
        put(&root, &format!("# Missions\n{}{}", of("HUB-1", "in_progress", a), of("HUB-2", "in_progress", b)));
        assert_eq!(going(&p.look()), if one { pair("HUB-1", "HUB-2") } else { vec![] }, "{a} {b}");
        put(&root, &format!("# Missions\n{}{}", of("HUB-1", "completed", a), of("HUB-2", "in_progress", b)));
        let s = p.look();
        assert_eq!(row(&s, "HUB-1").choice, if one { "close" } else { "ask" }, "{a} {b}");
        assert_eq!(s.body.missions.iter().find(|m| m.id == "HUB-2").unwrap().after.as_deref(), one.then_some("HUB-1"), "{a} {b}");
        // The same in folders of the root, which have cards of their own.
        let mut p = Place::new(false);
        for (id, project) in [("HUB-1", a), ("HUB-2", b)] {
            put(&p.e.root.join(id).join("TASKS.md"), &of(id, "in_progress", project));
        }
        assert_eq!(going(&p.look()), if one { pair("HUB-1", "HUB-2") } else { vec![] }, "{a} {b}");
    }
}

#[test]
fn another_team_keeps_its_card_and_the_question_is_asked() {
    let mut p = Place::new(false);
    p.mission("VIDEOS-01", &full("VIDEOS-01", "in_progress"));
    p.mission("VIDEOS-02", &full("VIDEOS-02", "in_progress").replace("Codex", "Gemini"));
    p.mission("SEA-3", &full("SEA-3", "in_progress"));
    assert!(p.look().continues.is_empty());
    p.mission("VIDEOS-01", &full("VIDEOS-01", "completed"));
    let s = p.look();
    assert_eq!(rows(&s), [("VIDEOS-01", "ask", "VIDEOS-03")]);
    p.settle(&s.settled[0].key, "wait").unwrap();
    let s = p.look();
    assert_eq!((rows(&s), s.body.folders.iter().filter(|f| f.after.is_some()).count()), (vec![("VIDEOS-01", "wait", "VIDEOS-03")], 0));
    // It was there before the choice; then its documents name the same team.
    p.mission("VIDEOS-02", &full("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), folder_of(&s, "VIDEOS-02").after.as_deref()), ("close", Some("VIDEOS-01")));
}

#[test]
fn the_parts_of_a_mission_do_not_follow_each_other() {
    let mut p = Place::new(false);
    let root = p.e.root.join("TASKS.md");
    let of = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
    put(&root, &format!("# Missions\n{}{}", of("HUB-4 A", "in_progress"), of("HUB-4 B", "in_progress")));
    assert!(p.look().continues.is_empty());
    put(&root, &format!("# Missions\n{}{}{}", of("HUB-4 A", "in_progress"), of("HUB-4 B", "completed"), of("HUB-5 A", "in_progress")));
    let s = p.look();
    assert_eq!(going(&s), pair("HUB-4 A", "HUB-5 A"));
    assert_eq!((rows(&s), s.body.missions.iter().find(|m| m.id == "HUB-5 A").unwrap().after.as_deref()), (vec![("HUB-4 B", "close", "")], Some("HUB-4 B")));
}

#[test]
fn missions_of_a_single_file_in_the_root_go_on_too() {
    let mut p = Place::new(false);
    let root = p.e.root.join("TASKS.md");
    let of = |id: &str, status: &str, who: &str| line(id, status).replace(" -->", " project=\"films\" -->").replace("\"claude\"", &format!("\"{who}\""));
    put(&root, &format!("# Missions\n{}{}{}", of("VIDEOS-01", "in_progress", "claude"), of("VIDEOS-02", "in_progress", "codex"), of("VIDEOS-03", "in_progress", "claude")));
    let s = p.look();
    assert_eq!((going(&s), s.continues[0].key.as_str(), s.continues[0].by.as_str()), (pair("VIDEOS-01", "VIDEOS-03"), "m:VIDEOS-01", "m:VIDEOS-03"));
    put(&root, &format!("# Missions\n{}{}{}", of("VIDEOS-01", "completed", "claude"), of("VIDEOS-02", "completed", "codex"), of("VIDEOS-03", "in_progress", "claude")));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), row(&s, "VIDEOS-02").choice.as_str()), ("close", "ask"));
    assert_eq!(s.body.missions.iter().find(|m| m.id == "VIDEOS-03").unwrap().after.as_deref(), Some("VIDEOS-01"));
}

#[test]
fn a_project_that_is_known_later_still_gets_its_next_mission() {
    let mut p = Place::new(false);
    let root = p.e.root.join("TASKS.md");
    let said = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
    put(&root, &format!("# Missions\n{}", line("VIDEOS-01", "in_progress")));
    assert!(p.look().settled.is_empty());
    put(&root, &format!("# Missions\n{}", line("VIDEOS-01", "completed")));
    let s = p.look();
    assert_eq!((rows(&s), row(&s, "VIDEOS-01").project.as_deref()), (vec![("VIDEOS-01", "ask", "VIDEOS-02")], None));
    p.settle("m:VIDEOS-01", "wait").unwrap();
    put(&root, &format!("# Missions\n{}{}", said("VIDEOS-01", "completed"), said("VIDEOS-02", "in_progress").replace("\"claude\"", "\"codex\"")));
    let s = p.look();
    assert_eq!((rows(&s), row(&s, "VIDEOS-01").project.as_deref()), (vec![("VIDEOS-01", "close", "VIDEOS-02")], Some("films")));
}

#[test]
fn a_private_project_goes_on_without_a_word_of_it() {
    let mut p = Place::new(true);
    p.mission("VIDEOS-01", &full("VIDEOS-01", "in_progress"));
    p.mission("VIDEOS-02", &full("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!(going(&s), pair("VIDEOS-01", "VIDEOS-02"));
    let told = serde_json::to_value(&s).unwrap()["continues"].clone();
    assert_eq!(told, serde_json::json!([{ "key": s.continues[0].key, "by": s.continues[0].by }]));
    assert!(!told.to_string().contains("About") && !told.to_string().to_lowercase().contains("films"));
    p.mission("VIDEOS-01", &full("VIDEOS-01", "completed"));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), row(&s, "VIDEOS-01").title.as_str(), folder_of(&s, "VIDEOS-02").after.as_deref()), ("close", "", Some("VIDEOS-01")));
    assert!(!p.kept().contains("About"));
}

const LIST: &str = "# Films\n\n| Task | Who | State |\n|---|---|---|\n| Script | Claude (dev) | doing |\n| Review | Codex | done |\n";

/// One file of the user's own for everything, followed by a tile: all of it is done, and its owner waits.
fn one_file(private: bool) -> (Place, PathBuf, String) {
    let mut p = Place::new(private);
    let file = p.dir.join("suivi.md");
    put(&file, LIST);
    let ask = serde_json::from_value(serde_json::json!({
        "path": p.dir.to_string_lossy(), "title": "The sea", "level": "simple", "files": [file.to_string_lossy()], "draft": {},
        "members": [{ "name": "Claude", "role": "Pictures", "lead": true }, { "name": "Codex", "role": "Sound", "lead": false }],
    })).unwrap();
    assert_eq!(p.c.create(ask).unwrap().id, format!("{}-001", if private { "private" } else { "films" }));
    p.restart();
    p.now = now_ms();
    put(&file, &LIST.replace("| doing |", "| blocked |"));
    assert!(p.look().settled.is_empty());
    put(&file, &LIST.replace("| doing |", "| done |"));
    let s = p.look();
    assert_eq!(s.settled.iter().map(|r| r.choice.as_str()).collect::<Vec<_>>(), ["ask"]);
    let key = s.settled[0].key.clone();
    assert_eq!(p.settle(&key, "wait").unwrap().settled[0].choice, "wait");
    assert_eq!(p.look().body.folders.len(), 1);
    (p, file, key)
}

#[test]
fn new_tasks_in_the_only_file_are_the_next_mission() {
    let (mut p, file, _) = one_file(false);
    let done = LIST.replace("| doing |", "| done |");
    put(&file, &format!("{done}| Waves | Codex | to do |\n"));
    let s = p.look();
    assert_eq!(rows(&s), [("films-001", "close", "films-002")]);
    let (old, new) = (folder_of(&s, "films-001"), folder_of(&s, "films-002"));
    let bar = |f: &crate::coord::folders::FolderDto| f.info.progress.as_ref().map(|p| (p.done, p.total, p.percent));
    assert_eq!((old.info.state, bar(old)), ("closed", Some((2, 2, 100))));
    assert_eq!((new.after.as_deref(), bar(new)), (Some("films-001"), Some((0, 1, 0))), "what was finished before is not counted");
    assert_eq!(team_of(&s, "films-002"), ["Claude* [] Pictures", "Codex [] Sound"]);
    let made = s.made.iter().find(|m| m.id == "films-002").unwrap();
    assert_eq!((made.after.as_deref(), made.inherited, made.files.len()), (Some("films-001"), true, 1));
    // Nothing moves any more, even after a restart; then it is finished in its turn.
    p.restart();
    let again = p.look();
    assert_eq!((rows(&again), again.body.folders.len()), (rows(&s), 2));
    put(&file, &format!("{done}| Waves | Codex | done |\n"));
    let s = p.look();
    assert_eq!(rows(&s), [("films-001", "close", "films-002"), ("films-002", "ask", "films-003")]);
    assert_eq!(folder_of(&s, "films-001").info.state, "closed");
}

#[test]
fn a_new_identifier_in_the_only_file_is_the_next_mission() {
    let (mut p, file, _) = one_file(false);
    put(&file, &format!("{}\n## films-007: The moon\n\n- [ ] Stars\n", LIST.replace("| doing |", "| done |")));
    let s = p.look();
    let new = folder_of(&s, "films-007");
    assert_eq!((new.after.as_deref(), new.info.title.as_deref()), (Some("films-001"), Some("The moon")));
    assert_eq!(folder_of(&s, "films-001").info.state, "closed");
    // Its number is taken.
    put(&file, &format!("{}\n## films-007: The moon\n\n- [x] Stars\n", LIST.replace("| doing |", "| done |")));
    assert_eq!(row(&p.look(), "films-007").next, "films-008");
}

#[test]
fn the_next_mission_found_while_the_list_is_being_changed_is_not_lost() {
    let (mut p, file, _) = one_file(false);
    put(&file, &format!("{}| Waves | Codex | to do |\n", LIST.replace("| doing |", "| done |")));
    let sh = p.c.0.clone();
    let held = sh.set_lock.lock().unwrap();
    assert_eq!(rows(&p.look()), [("films-001", "wait", "films-002")]);
    drop(held);
    let s = p.look();
    assert_eq!((rows(&s), folder_of(&s, "films-002").after.as_deref()), (vec![("films-001", "close", "films-002")], Some("films-001")));
}

#[test]
fn closed_then_opened_again_and_the_errors() {
    let (mut p, key) = finished(false);
    assert_eq!(rows(&p.settle(&key, "close").unwrap()), [("VIDEOS-01", "close", "VIDEOS-02")]);
    p.restart();
    assert_eq!(rows(&p.look()), [("VIDEOS-01", "close", "VIDEOS-02")], "kept");
    for (choice, _) in [("ask", 0), ("wait", 0), ("ask", 0), ("wait", 0)] {
        assert_eq!(row(&p.settle(&key, choice).unwrap(), "VIDEOS-01").choice, choice);
    }
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    let s = p.look();
    let new = format!("f:{}", folder_of(&s, "VIDEOS-02").key);
    for (k, choice, why) in [(new.as_str(), "wait", "not_finished"), ("f:nothing", "wait", "gone"), ("", "close", "gone"), (key.as_str(), "other", "gone")] {
        assert_eq!(p.settle(k, choice).unwrap_err(), why, "{k} {choice}");
    }
    // Waiting again: VIDEOS-02 no longer follows, and is not the next one either.
    p.settle(&key, "wait").unwrap();
    let s = p.look();
    assert_eq!((rows(&s), folder_of(&s, "VIDEOS-02").after.is_none()), (vec![("VIDEOS-01", "wait", "VIDEOS-03")], true));
    // The list cannot be written: nothing changes in memory either.
    fs::create_dir_all(p.c.0.made_file().with_extension("json.tmp")).unwrap();
    assert_eq!(p.settle(&key, "close").unwrap_err(), "not_saved");
    assert_eq!(p.c.0.made().follow.row(&key).unwrap().choice, "wait");
}

#[test]
fn what_was_over_at_the_first_start_never_asks_and_a_cancelled_one_neither() {
    let mut p = Place::new(false);
    p.mission("VIDEOS-01", &(line("VIDEOS-01", "completed") + &table("Terminée", "Terminée")));
    p.mission("VIDEOS-02", &(line("VIDEOS-02", "in_progress") + &table("Terminée", "En cours")));
    p.mission("VIDEOS-03", &(line("VIDEOS-03", "in_progress") + &table("Terminée", "En cours")));
    // The list of a version before: nothing about what follows.
    put(&p.c.0.made_file(), "{\"list\":[],\"numbers\":{\"films\":4}}");
    p.restart();
    assert!(p.look().settled.is_empty());
    p.mission("VIDEOS-02", &(line("VIDEOS-02", "cancelled") + &table("Terminée", "En cours")));
    assert!(p.look().settled.is_empty());
    // Finished while the app was closed.
    p.mission("VIDEOS-03", &(line("VIDEOS-03", "completed") + &table("Terminée", "Terminée")));
    p.restart();
    assert_eq!(rows(&p.look()), [("VIDEOS-03", "ask", "VIDEOS-04")]);
    assert!(p.kept().contains("\"films\": 4") || p.kept().contains("\"films\":4"), "what was there stays");
    let s = p.look();
    let (key, old) = (s.settled[0].key.clone(), format!("f:{}", folder_of(&s, "VIDEOS-01").key));
    assert_eq!(rows(&p.settle(&old, "close").unwrap()).len(), 2, "an old one can be filed by hand");
    assert!(p.settle(&key, "close").is_ok());
}

#[test]
fn several_new_missions_with_other_letters_each_have_their_card() {
    let (mut p, key) = finished(false);
    p.settle(&key, "wait").unwrap();
    p.mission("SEA-1", &line("SEA-1", "in_progress"));
    p.mission("MOON-1", &line("MOON-1", "in_progress"));
    let s = p.look();
    assert_eq!((rows(&s), s.body.folders.iter().filter(|f| f.after.is_some()).count()), (vec![("VIDEOS-01", "wait", "VIDEOS-02")], 0));
    // One alone, later, is the next one.
    p.mission("STARS-1", &line("STARS-1", "in_progress"));
    let s = p.look();
    assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), folder_of(&s, "STARS-1").after.as_deref()), ("close", Some("VIDEOS-01")));
}

#[test]
fn the_documents_of_the_finished_mission_can_be_deleted_while_it_waits() {
    let (mut p, key) = finished(false);
    p.settle(&key, "wait").unwrap();
    fs::remove_dir_all(p.dir.join("AI-Coordination").join("VIDEOS-01")).unwrap();
    let s = p.look();
    assert_eq!((rows(&s), row(&s, "VIDEOS-01").members.len(), s.body.folders.len()), (vec![("VIDEOS-01", "wait", "VIDEOS-02")], 2, 0));
    for choice in ["close", "ask", "wait"] {
        assert_eq!(rows(&p.settle(&key, choice).unwrap()), [("VIDEOS-01", choice, "VIDEOS-02")]);
    }
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!(team_of(&s, "VIDEOS-02"), ["Claude* [dev tests] -", "Codex [] -"]);
}

#[test]
fn a_mission_whose_documents_are_deleted_while_the_root_still_has_it_keeps_one_card() {
    let (mut p, key) = finished(false);
    p.settle(&key, "wait").unwrap();
    let root = |p: &Place, more: &str| put(&p.e.root.join("TASKS.md"), &format!("# Missions\n{}{more}", line("VIDEOS-01", "completed").replace(" -->", " project=\"films\" -->")));
    root(&p, "");
    let s = p.look();
    assert_eq!((rows(&s), s.settled[0].key == key), (vec![("VIDEOS-01", "wait", "VIDEOS-02")], true));
    fs::remove_dir_all(p.dir.join("AI-Coordination").join("VIDEOS-01")).unwrap();
    for _ in 0..2 {
        let s = p.look();
        assert_eq!((rows(&s), s.settled[0].key.as_str(), s.settled[0].members.len()), (vec![("VIDEOS-01", "wait", "VIDEOS-02")], "m:VIDEOS-01", 2), "the choice goes with the card");
        p.restart();
    }
    assert_eq!(p.settle(&key, "close").err().as_deref(), Some("gone"), "the card that is no longer there");
    p.look();
    assert_eq!(rows(&p.settle("m:VIDEOS-01", "wait").unwrap()), [("VIDEOS-01", "wait", "VIDEOS-02")]);
    // The next one still takes its team, and a mission that goes on again has no question left.
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    let s = p.look();
    assert_eq!((rows(&s), team_of(&s, "VIDEOS-02")), (vec![("VIDEOS-01", "close", "VIDEOS-02")], vec!["Claude* [dev tests] -".to_string(), "Codex [] -".into()]));
    p.mission("VIDEOS-01", &(line("VIDEOS-01", "in_progress") + &table("En cours", "Terminée")));
    assert!(p.look().settled.is_empty());
}

#[test]
fn a_private_project_never_has_its_title_kept_or_told() {
    let (mut p, key) = finished(true);
    let s = p.settle(&key, "wait").unwrap();
    assert_eq!((s.settled[0].private, s.settled[0].title.as_str()), (true, ""));
    assert!(!p.kept().is_empty() && !p.kept().contains("About"), "{}", p.kept());
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    p.look();
    assert!(!p.kept().contains("About"));
    // The same with a file of its own, whose heading gives the title of the next one.
    let (mut p, file, _) = one_file(true);
    put(&file, &format!("{}\n## private-002: The moon\n\n- [ ] Stars\n", LIST.replace("| doing |", "| done |")));
    let s = p.look();
    assert_eq!(folder_of(&s, "private-002").after.as_deref(), Some("private-001"));
    assert!(!p.kept().contains("moon"), "{}", p.kept());
    assert_eq!(p.kept().matches("The sea").count(), 1, "only the form, as it was filled in");
}

#[test]
fn a_project_made_private_later_loses_the_titles_that_were_kept() {
    let (p, key) = finished(false);
    p.settle(&key, "wait").unwrap();
    assert!(p.kept().contains("About VIDEOS-01"));
    let mut s = p.c.0.st().settings.clone();
    s.projects[0].private = true;
    p.c.set(serde_json::json!({ "projects": serde_json::to_value(&s.projects).unwrap() })).unwrap();
    assert!(!p.kept().contains("About VIDEOS-01"), "{}", p.kept());
}

#[test]
fn a_tile_taken_off_the_list_takes_its_question_with_it() {
    let (mut p, _, key) = one_file(false);
    let s = p.c.forget(key.strip_prefix("f:").unwrap()).unwrap();
    assert!(s.settled.is_empty() && p.c.0.made().follow.open.is_empty());
    p.c.0.st().open_until = i64::MAX;
    assert!(p.look().settled.is_empty());
}

#[test]
fn a_reload_reads_the_choices_again() {
    let (p, key) = finished(false);
    p.settle(&key, "wait").unwrap();
    let mut store: Store = serde_json::from_str(&p.kept()).unwrap();
    store.follow.rows[0].choice = "close".into();
    store.list.push(Made { key: "one".into(), id: "films-009".into(), folder: p.dir.to_string_lossy().into_owned(), ..Made::default() });
    fs::write(p.c.0.made_file(), serde_json::to_string(&store).unwrap()).unwrap();
    p.c.reload();
    assert_eq!(p.c.0.made().follow.row(&key).unwrap().choice, "close");
    fs::write(p.c.0.made_file(), "{ broken").unwrap();
    p.c.reload();
    assert_eq!(p.c.0.made().follow.row(&key).unwrap().choice, "close", "a file that cannot be read replaces nothing");
}

/// A tile of a version before, with one file where everything is done.
fn old_tile() -> (Place, PathBuf) {
    let mut p = Place::new(false);
    let file = p.dir.join("suivi.md");
    put(&file, &LIST.replace("| doing |", "| done |"));
    let team = vec![Mate { name: "Claude".into(), lead: true, ..Mate::default() }, Mate { name: "Codex".into(), ..Mate::default() }];
    let at = |p: &Path| p.to_string_lossy().into_owned();
    let tile = Made { key: "one".into(), id: "films-001".into(), project: Some("films".into()), project_path: at(&p.dir), folder: at(&p.dir), title: "The sea".into(), members: team, files: vec![at(&file)], created_ms: 1, ..Made::default() };
    put(&p.c.0.made_file(), &serde_json::json!({ "list": [tile], "numbers": {} }).to_string());
    p.restart();
    p.now = now_ms();
    (p, file)
}
/// Another program keeps this file for itself.
#[cfg(windows)]
fn held(file: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).share_mode(0).open(file).unwrap()
}

#[test]
fn an_old_mission_whose_file_is_away_for_a_moment_asks_nothing() {
    let (mut p, file) = old_tile();
    let text = fs::read_to_string(&file).unwrap();
    // Away at the first look, then later.
    for _ in 0..2 {
        fs::remove_file(&file).unwrap();
        assert!(p.look().settled.is_empty());
        put(&file, &text);
        assert!(p.look().settled.is_empty());
    }
    // What its owner said of it stays too.
    p.settle("f:one", "close").unwrap();
    for _ in 0..2 {
        fs::remove_file(&file).unwrap();
        assert_eq!(rows(&p.look()), [("films-001", "close", "")]);
        put(&file, &text);
        assert_eq!(rows(&p.look()), [("films-001", "close", "")]);
        p.restart();
    }
}

#[test]
#[cfg(windows)]
fn an_old_mission_whose_file_is_held_by_another_program_asks_nothing() {
    for choice in ["", "close"] {
        let (mut p, file) = old_tile();
        if !choice.is_empty() {
            p.look();
            p.settle("f:one", choice).unwrap();
            p.restart();
        }
        let lock = held(&file);
        p.look();
        drop(lock);
        let s = p.look();
        assert_eq!(s.settled.iter().map(|r| r.choice.as_str()).collect::<String>(), choice);
    }
}

#[test]
fn a_mission_that_was_there_before_the_choice_is_not_the_next_one_even_when_nothing_was_read_yet() {
    let waiting = |s: &Snapshot, n: usize| {
        assert_eq!((row(s, "VIDEOS-01").choice.as_str(), s.body.folders.len()), ("wait", n));
        assert!(s.body.folders.iter().all(|f| f.after.is_none()));
    };
    // Right after the app was opened: one that was seen, and one that never was.
    for other in ["VIDEOS-02", "SEA-1"] {
        for seen in [true, false] {
            let (mut p, key) = finished(false);
            p.mission(other, &line(other, "in_progress"));
            if seen {
                p.look();
            }
            p.restart();
            p.settle(&key, "wait").unwrap();
            for _ in 0..2 {
                waiting(&p.look(), 2);
            }
            p.mission("VIDEOS-07", &line("VIDEOS-07", "in_progress"));
            assert_eq!(folder_of(&p.look(), "VIDEOS-07").after.as_deref(), Some("VIDEOS-01"), "the next one still is");
        }
    }
    // While the disk of the project is away.
    let (mut p, key) = finished(false);
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    p.look();
    let away = p.dir.with_file_name("away");
    fs::rename(&p.dir, &away).unwrap();
    p.look();
    p.settle(&key, "wait").unwrap();
    waiting(&p.look(), 0);
    fs::rename(&away, &p.dir).unwrap();
    for _ in 0..2 {
        waiting(&p.look(), 2);
    }
}

#[test]
#[cfg(windows)]
fn tasks_left_aside_in_a_file_held_at_the_moment_of_the_choice_are_not_the_next_mission() {
    let (mut p, file, key) = one_file(false);
    p.settle(&key, "close").unwrap();
    p.look();
    let done = LIST.replace("| doing |", "| done |");
    let lock = held(&file);
    p.settle(&key, "wait").unwrap();
    drop(lock);
    assert_eq!(rows(&p.look()), [("films-001", "wait", "films-002")]);
    put(&file, &format!("{done}| Waves | Codex | to do |\n"));
    assert_eq!(rows(&p.look()), [("films-001", "close", "films-002")]);
}

#[test]
fn a_task_opened_again_in_the_first_file_is_shown_when_the_next_mission_is_elsewhere() {
    let (mut p, file, _) = one_file(false);
    p.mission("films-002", &line("films-002", "in_progress"));
    let s = p.look();
    assert_eq!((rows(&s), folder_of(&s, "films-002").after.as_deref()), (vec![("films-001", "close", "films-002")], Some("films-001")));
    put(&file, &format!("{}| Waves | Codex | to do |\n", LIST.replace("| done |", "| doing |")));
    let s = p.look();
    let old = folder_of(&s, "films-001");
    assert_eq!((rows(&s).len(), old.info.state == "closed", old.info.progress.as_ref().map(|p| p.total)), (0, false, Some(3)));
}

#[test]
fn new_tasks_are_recognised_again_once_the_tile_of_the_next_mission_was_taken_off() {
    let (mut p, file, key) = one_file(false);
    let done = format!("{}| Waves | Codex | to do |\n", LIST.replace("| doing |", "| done |"));
    put(&file, &done);
    let s = p.look();
    let next = s.made.iter().find(|m| m.id == "films-002").unwrap().key.clone();
    p.c.forget(&next).unwrap();
    p.settle(&key, "wait").unwrap();
    // What was left there is not the next one; what comes is.
    let s = p.look();
    assert_eq!((rows(&s).len(), row(&s, "films-001").choice.as_str(), folder_of(&s, "films-001").info.state), (1, "wait", "closed"));
    put(&file, &format!("{done}| Boats | Codex | to do |\n"));
    let s = p.look();
    assert_eq!((row(&s, "films-001").choice.as_str(), s.made.len(), s.made.iter().filter(|m| m.after.as_deref() == Some("films-001")).count()), ("close", 2, 1));
}

#[test]
fn a_title_read_in_the_documents_is_not_kept_once_the_project_is_private() {
    let (mut p, file, _) = one_file(false);
    put(&file, &format!("{}\n## films-007: The moon\n\n- [ ] Stars\n", LIST.replace("| doing |", "| done |")));
    p.look();
    assert!(p.kept().contains("The moon"));
    let mut s = p.c.0.st().settings.clone();
    s.projects[0].private = true;
    let s = p.c.set(serde_json::json!({ "projects": serde_json::to_value(&s.projects).unwrap() })).unwrap();
    assert!(!p.kept().contains("The moon"), "{}", p.kept());
    assert!(s.made.iter().all(|m| !m.title.contains("moon")));
}

#[test]
fn a_mission_that_had_no_project_when_the_choice_was_made_is_not_the_next_one() {
    let (mut p, key) = finished(false);
    let root = p.e.root.join("TASKS.md");
    put(&root, &format!("# Missions\n{}", line("VIDEOS-02", "in_progress")));
    p.look();
    p.settle(&key, "wait").unwrap();
    p.look();
    put(&root, &format!("# Missions\n{}", line("VIDEOS-02", "in_progress").replace(" -->", " project=\"films\" -->")));
    let s = p.look();
    assert_eq!((rows(&s), s.body.missions.iter().filter(|m| m.after.is_some()).count()), (vec![("VIDEOS-01", "wait", "VIDEOS-03")], 0));
}

/// A second project in the settings, with its missions.
fn second(p: &mut Place, id: &str, private: bool) -> PathBuf {
    let dir = p.e.tmp.path().join(id);
    fs::create_dir_all(&dir).unwrap();
    let mut s = p.c.0.st().settings.clone();
    s.projects.push(serde_json::from_value(serde_json::json!({ "id": id, "label": id, "path": dir.to_string_lossy(), "prefixes": [], "private": private })).unwrap());
    save_settings(&p.c.0.file(), &s).unwrap();
    p.c.0.st().settings = s;
    dir
}

#[test]
fn the_same_identifier_in_another_project_takes_neither_the_choice_nor_the_agents() {
    let (mut p, key) = finished(true);
    p.settle(&key, "wait").unwrap();
    p.mission("VIDEOS-02", &line("VIDEOS-02", "in_progress"));
    p.look();
    let other = second(&mut p, "boats", false);
    let tasks = |id: &str| other.join("AI-Coordination").join(id).join("TASKS.md");
    put(&tasks("VIDEOS-02"), &line("VIDEOS-02", "in_progress"));
    put(&tasks("VIDEOS-01"), &(line("VIDEOS-01", "completed") + &table("Terminée", "Terminée")));
    let s = p.look();
    let agents = |s: &Snapshot, project: &str| -> usize { s.body.folders.iter().filter(|f| f.info.id == "VIDEOS-02" && f.project.as_deref() == Some(project)).flat_map(|f| &f.info.members).map(|m| m.agents.len()).sum() };
    assert_eq!((agents(&s, "private"), agents(&s, "boats")), (2, 0), "the agents of a private project stay there");
    // The first project leaves the settings: what was said of its mission is not for the other one.
    let mut now = p.c.0.st().settings.clone();
    now.projects.remove(0);
    save_settings(&p.c.0.file(), &now).unwrap();
    p.c.0.st().settings = now;
    for _ in 0..2 {
        let s = p.look();
        assert_eq!((s.body.folders.len(), s.settled.len(), s.settled[0].key == key, s.settled[0].project.is_none()), (2, 1, true, true));
    }
}

#[test]
fn the_team_of_a_mission_of_the_root_names_no_private_project() {
    let mut p = Place::new(false);
    second(&mut p, "garden", true);
    let ask = serde_json::from_value(serde_json::json!({
        "path": p.dir.to_string_lossy(), "title": "The sea", "level": "standard", "files": [], "draft": {},
        "members": [{ "name": "Claude", "role": "Pictures of garden", "lead": true, "agents": [{ "name": "painter", "about": "draws garden" }] }, { "name": "Codex", "role": "Sound", "lead": false }],
    })).unwrap();
    let id = p.c.create(ask).unwrap().id;
    p.restart();
    let root = p.e.root.join("TASKS.md");
    let of = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
    put(&root, &format!("# Missions\n{}", of(&id, "in_progress")));
    p.look();
    put(&root, &format!("# Missions\n{}", of(&id, "completed")));
    let key = p.look().settled[0].key.clone();
    p.settle(&key, "wait").unwrap();
    put(&root, &format!("# Missions\n{}{}", of(&id, "completed"), of("films-002", "in_progress")));
    for _ in 0..2 {
        let s = p.look();
        let m = s.body.missions.iter().find(|m| m.id == "films-002").unwrap();
        let team: Vec<_> = m.members.iter().map(|m| (m.name.as_str(), m.lead, m.role.contains("Pictures") || m.role == "Sound", m.agents.len())).collect();
        assert_eq!((m.after.as_deref(), team), (Some("films-001"), vec![("Claude", true, true, 1), ("Codex", false, true, 0)]));
        let said = serde_json::to_string(&m.members).unwrap();
        assert!(!said.contains("garden"), "{said}");
    }
    // What is kept is what was written: cleaned for the page only.
    assert!(p.kept().contains("Pictures of garden"));
}

#[test]
#[cfg(windows)]
fn a_mission_whose_document_is_held_at_the_first_look_is_not_the_next_one() {
    // In a folder of its own, then in the list of the root.
    for in_root in [false, true] {
        let (mut p, key) = finished(false);
        let text = line("VIDEOS-02", "in_progress").replace(" -->", " project=\"films\" -->");
        let file = if in_root { p.e.root.join("TASKS.md") } else { p.dir.join("AI-Coordination").join("VIDEOS-02").join("TASKS.md") };
        put(&file, &format!("# Missions\n{text}"));
        p.restart();
        let lock = held(&file);
        p.look();
        p.settle(&key, "wait").unwrap();
        let mut lock = Some(lock);
        for round in 0..4 {
            if round == 2 {
                lock.take();
            }
            let s = p.look();
            assert_eq!(row(&s, "VIDEOS-01").choice, "wait", "{in_root} {round}");
            assert!(s.body.folders.iter().all(|f| f.after.is_none()) && s.body.missions.iter().all(|m| m.after.is_none()));
        }
        p.mission("VIDEOS-07", &line("VIDEOS-07", "in_progress"));
        assert_eq!(folder_of(&p.look(), "VIDEOS-07").after.as_deref(), Some("VIDEOS-01"), "the next one still is");
    }
}

#[test]
fn a_folder_deleted_for_good_does_not_make_the_wait_endless() {
    // The one of a file that the tile follows with another.
    let (mut p, _) = old_tile();
    let notes = p.e.tmp.path().join("notes");
    put(&notes.join("notes.md"), "Nothing to do here.\n");
    p.c.0.made().list[0].files.push(notes.join("notes.md").to_string_lossy().into_owned());
    p.look();
    p.settle("f:one", "close").unwrap();
    fs::remove_dir_all(&notes).unwrap();
    p.look();
    p.settle("f:one", "wait").unwrap();
    p.look();
    p.mission("films-002", &line("films-002", "in_progress"));
    assert_eq!(folder_of(&p.look(), "films-002").after.as_deref(), Some("films-001"));
    // The one of the project, whose missions are kept in the root: in its list, or in a folder there.
    for own in [false, true] {
        let mut p = Place::new(false);
        let of = |id: &str, status: &str| line(id, status).replace(" -->", " project=\"films\" -->");
        let root = p.e.root.clone();
        let write = |all: &[(&str, &str)]| {
            if own {
                all.iter().for_each(|(id, status)| put(&root.join(id).join("TASKS.md"), &format!("# {id}\n{}", of(id, status))));
            } else {
                put(&root.join("TASKS.md"), &format!("# Missions\n{}", all.iter().map(|(id, status)| of(id, status)).collect::<String>()));
            }
        };
        write(&[("VIDEOS-01", "in_progress")]);
        p.look();
        fs::remove_dir_all(&p.dir).unwrap();
        write(&[("VIDEOS-01", "completed")]);
        let key = p.look().settled[0].key.clone();
        p.settle(&key, "wait").unwrap();
        p.look();
        write(&[("VIDEOS-01", "completed"), ("VIDEOS-02", "in_progress")]);
        let s = p.look();
        let after: Vec<_> = s.body.folders.iter().filter_map(|f| f.after.as_deref()).chain(s.body.missions.iter().filter_map(|m| m.after.as_deref())).collect();
        assert_eq!((row(&s, "VIDEOS-01").choice.as_str(), after), ("close", vec!["VIDEOS-01"]), "{own}");
    }
}

#[test]
#[cfg(windows)]
fn a_file_on_a_disk_that_is_away_is_waited_for() {
    let (mut p, _) = old_tile();
    p.look();
    p.settle("f:one", "close").unwrap();
    let free = ('D'..='Z').rev().find(|l| !Path::new(&format!("{l}:\\")).exists()).unwrap();
    p.c.0.made().list[0].files.push(format!("{free}:\\notes\\notes.md"));
    p.settle("f:one", "wait").unwrap();
    p.look();
    assert!(p.c.0.made().follow.row("f:one").unwrap().unread);
}

#[test]
fn an_old_mission_in_two_files_asks_nothing_when_the_one_with_its_tasks_was_away() {
    let (mut p, file) = old_tile();
    let (text, notes) = (fs::read_to_string(&file).unwrap(), p.dir.join("notes.md"));
    put(&notes, "Nothing to do here.\n");
    p.c.0.made().list[0].files.push(notes.to_string_lossy().into_owned());
    for _ in 0..2 {
        fs::remove_file(&file).unwrap();
        assert!(p.look().settled.is_empty());
        put(&file, &text);
        assert!(p.look().settled.is_empty());
    }
    // One seen at work, with a picture beside its tasks, asks once it is finished.
    fs::write(&notes, [0u8, 1, 2, 0, 255]).unwrap();
    put(&file, LIST);
    assert!(p.look().settled.is_empty());
    put(&file, &text);
    assert_eq!(rows(&p.look()), [("films-001", "ask", "films-002")]);
}

#[test]
fn a_mission_with_a_file_that_is_never_read_still_asks_once() {
    // Too long to be read, or deleted before this mission was ever seen at work.
    for too_big in [true, false] {
        let (mut p, file) = old_tile();
        let (done, notes) = (fs::read_to_string(&file).unwrap(), p.dir.join("notes.md"));
        if too_big {
            put(&notes, &"Nothing to do here.\n".repeat(60_000));
        }
        p.c.0.made().list[0].files.push(notes.to_string_lossy().into_owned());
        put(&file, LIST);
        let s = p.look();
        let state = folder_of(&s, "films-001").files.iter().find(|f| f.name.ends_with("notes.md")).unwrap().state;
        assert_eq!((state, s.settled.len()), (if too_big { "too_big" } else { "missing" }, 0));
        put(&file, &done);
        for _ in 0..3 {
            assert_eq!(rows(&p.look()), [("films-001", "ask", "films-002")], "{too_big}");
        }
        p.settle("f:one", "close").unwrap();
        p.restart();
        assert_eq!(p.look().settled.iter().map(|r| r.choice.as_str()).collect::<Vec<_>>(), ["close"], "{too_big}");
        // A task opened again takes the answer back, and the end asks again.
        put(&file, LIST);
        assert!(p.look().settled.is_empty(), "{too_big}");
        put(&file, &done);
        assert_eq!(rows(&p.look()), [("films-001", "ask", "films-002")], "{too_big}");
    }
}

#[test]
#[cfg(windows)]
fn new_tasks_seen_while_another_file_is_held_do_not_take_the_wait_back() {
    let (mut p, file) = old_tile();
    let (done, notes) = (fs::read_to_string(&file).unwrap(), p.dir.join("notes.md"));
    put(&notes, "Nothing to do here.\n");
    p.c.0.made().list[0].files.push(notes.to_string_lossy().into_owned());
    p.look();
    p.settle("f:one", "wait").unwrap();
    p.look();
    p.restart();
    let lock = held(&notes);
    put(&file, &format!("{done}| Waves | Codex | to do |\n"));
    assert_eq!(row(&p.look(), "films-001").choice, "wait");
    drop(lock);
    assert_eq!(folder_of(&p.look(), "films-002").after.as_deref(), Some("films-001"));
}
