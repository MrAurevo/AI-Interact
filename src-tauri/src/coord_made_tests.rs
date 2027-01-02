//! Tests of `coord_made.rs`: a child of `coord::tests`, for its helpers. Made-up projects in a temporary folder only.
use super::*;
use crate::coord::made::Ask;
use memcore_core::coord::made::{Helper, Mate};

const ONE_FILE: &str = "# Notre projet\n\n## Claude\n- [x] Le moteur\n- [ ] La page (en cours)\n\n## Codex\n- [x] Les tests\n- [ ] La relecture\n";

fn put(p: PathBuf, text: &str) -> PathBuf {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, text).unwrap();
    p
}
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
fn folder(e: &Env, name: &str) -> PathBuf {
    let d = e.tmp.path().join(name);
    fs::create_dir_all(&d).unwrap();
    d
}
fn ask(at: &Path, files: &[&Path]) -> Ask {
    serde_json::from_value(serde_json::json!({
        "path": text(at), "title": "The engine", "level": "simple", "files": files.iter().map(|f| text(f)).collect::<Vec<_>>(),
        "members": [{ "name": "Claude", "role": "Lead", "lead": true }, { "name": "Codex", "role": "", "lead": false }], "draft": { "what": "Do it" },
    })).unwrap()
}
/// On, with the view on screen.
fn on(e: &Env) -> Coord {
    let c = coord(e, settings(e));
    c.0.st().open_until = i64::MAX;
    c
}
/// One round on behalf of the thread, which ends first: a creation starts a new one, and two readers would race here.
fn look(c: &Coord) -> Snapshot {
    c.0.st().open_until = i64::MAX; // `get(false)` says that the view was closed
    let (gen, now) = (c.0.gen.fetch_add(1, Ordering::SeqCst) + 1, now_ms() + 5_000);
    Worker::new(c.0.clone()).step(gen, now);
    let st = c.0.st();
    c.0.snapshot(&st, now)
}
fn all_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn one_click_adds_the_project_gives_the_number_and_keeps_the_tile() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "testproject");
    let a = c.create(ask(&p, &[])).unwrap();
    assert_eq!(a.id, "testproject-001");
    assert_eq!(a.snapshot.config.projects.iter().map(|p| (p.id.as_str(), p.label.as_str())).collect::<Vec<_>>(), [("testproject", "testproject")]);
    let m = &a.snapshot.made[0];
    assert_eq!((m.key.as_str(), m.project.as_deref(), m.draft["what"].as_str()), (a.key.as_str(), Some("testproject"), Some("Do it")));
    // The same folder written otherwise is the same project.
    let other = if cfg!(windows) { format!("{}\\", text(&p).to_uppercase().replace('\\', "/")) } else { format!("{}/", text(&p)) };
    let b = c.create(ask(Path::new(&other), &[])).unwrap();
    assert_eq!(b.id, "testproject-002");
    assert_eq!(b.snapshot.config.projects.len(), 1);
    assert!(all_files(&p).is_empty(), "nothing is written in the project");
    // All of it is there after a restart, with the view on or off.
    let again = Coord::new(e.live.clone());
    let s = again.get(false);
    assert_eq!(s.made.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["testproject-001", "testproject-002"]);
    assert_eq!(s.config.projects.len(), 1);
}

#[test]
fn it_works_while_the_view_is_off_and_not_set_up() {
    let e = env();
    let c = Coord::new(e.live.clone());
    let p = folder(&e, "Mon appli été");
    let a = c.create(ask(&p, &[])).unwrap();
    assert_eq!(a.id, "mon-appli-ete-001");
    assert_eq!((a.snapshot.status, a.snapshot.config.enabled, a.snapshot.made.len()), ("off", false, 1));
}

#[test]
fn a_number_is_never_given_twice() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "atlas");
    put(p.join("AI-Coordination/atlas-003/MISSION.md"), "x");
    put(p.join("AI-Coordination/HUB-5/MISSION.md"), "x");
    put(e.root.join("TASKS.md"), "atlas-007 is done, atlas-2-050 is another one");
    assert_eq!(c.create(ask(&p, &[])).unwrap().id, "atlas-008");
    let b = c.create(ask(&p, &[])).unwrap();
    assert_eq!(b.id, "atlas-009");
    c.forget(&b.key).unwrap();
    assert_eq!(c.create(ask(&p, &[])).unwrap().id, "atlas-010", "a prompt with that number may have been sent");
}

#[test]
fn the_number_of_an_identifier_of_several_or_long_words_counts() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "atlas");
    for (dir, next) in [("KIT-HUB-12", "atlas-013"), ("WORKSHOP-31 B", "atlas-032"), ("KIT2-40", "atlas-041")] {
        put(p.join("AI-Coordination").join(dir).join("MISSION.md"), "x");
        assert_eq!(c.create(ask(&p, &[])).unwrap().id, next);
    }
}

#[test]
fn two_projects_with_the_same_folder_name_are_told_apart() {
    let e = env();
    let c = on(&e);
    let (p, q) = (folder(&e, "one/app"), folder(&e, "two/app"));
    let a = c.create(ask(&p, &[])).unwrap();
    let b = c.create(ask(&q, &[])).unwrap();
    assert_eq!((a.id.as_str(), b.id.as_str()), ("app-001", "app-2-001"));
    assert_eq!(b.snapshot.config.projects.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["app", "app (2)"]);
    assert_eq!(b.snapshot.made.iter().map(|m| m.project.as_deref().unwrap()).collect::<Vec<_>>(), ["app", "app-2"]);
    // Kept in the root, each goes to its own project.
    let line = |id: &str| format!("<!-- mission id=\"{id}\" status=\"in_progress\" owner=\"claude\" title=\"T\" updated=\"2026-12-26T10:00+01:00\" -->\n| Lot | Responsable | État |\n|---|---|---|\n| 1 | Codex | En cours |\n");
    put(e.root.join("a/MISSION.md"), &line("app-001"));
    put(e.root.join("b/MISSION.md"), &line("app-2-001"));
    let s = look(&c);
    let got: Vec<_> = s.body.folders.iter().map(|f| (f.info.id.as_str(), f.project.as_deref())).collect();
    assert_eq!(got, [("app-001", Some("app")), ("app-2-001", Some("app-2"))]);
}

#[test]
fn the_name_written_wins_over_the_letters() {
    let e = env();
    let (p, q) = (folder(&e, "first"), folder(&e, "second"));
    let mut s = settings(&e);
    s["projects"] = serde_json::json!([{ "label": "First", "path": text(&p), "prefixes": ["HUB"] }, { "label": "Second", "path": text(&q), "prefixes": ["HUB"] }]);
    let c = coord(&e, s);
    c.0.st().open_until = i64::MAX;
    let t = |id: &str, more: &str| format!("<!-- mission id=\"{id}\" status=\"in_progress\" owner=\"claude\" title=\"T\" updated=\"2026-12-26T10:00+01:00\"{more} -->\n| Lot | Responsable | État |\n|---|---|---|\n| 1 | Codex | En cours |\n");
    put(e.root.join("a/MISSION.md"), &t("HUB-1", " project=\"Second\""));
    put(e.root.join("b/MISSION.md"), &t("HUB-2", ""));
    let got = || {
        let mut all: Vec<_> = look(&c).body.folders.iter().map(|f| (f.info.id.clone(), f.project.clone())).collect();
        all.sort();
        all.into_iter().map(|x| x.1.unwrap_or_default()).collect::<Vec<_>>()
    };
    assert_eq!(got(), ["second", "second"], "the letters are the ones of both: the mission beside it tells");
    put(e.root.join("d/MISSION.md"), &t("HUB-3", " project=\"First\""));
    assert_eq!(got(), ["second", "", "first"], "not known is better than wrong");
}

#[test]
fn a_private_project_gives_nothing_away_in_the_identifier() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "Hidden thing");
    let a = c.create(Ask { private: true, ..ask(&p, &[]) }).unwrap();
    assert_eq!(a.id, "private-001");
    assert_eq!(a.snapshot.config.projects[0].id, "private");
}

#[test]
fn what_cannot_be_followed_is_told_and_nothing_is_kept() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let inside = denied_dir(&e).join("app");
    fs::create_dir_all(&inside).unwrap();
    let err = |a: Ask| c.create(a).unwrap_err();
    assert_eq!(err(ask(&e.tmp.path().join("nowhere"), &[])), "missing");
    assert_eq!(err(ask(&inside, &[])), "refused");
    assert_eq!(err(ask(e.tmp.path(), &[])), "around_denied");
    assert_eq!(err(ask(&p, &[&p.join("none.md")])), "file_gone");
    assert_eq!(err(ask(&p, &[&put(denied_dir(&e).join("s.md"), "x")])), "file_refused");
    fs::write(p.join("a.docx"), b"PK\x03\x04\0\0\0").unwrap();
    assert_eq!(err(ask(&p, &[&p.join("a.docx")])), "file_not_text");
    assert_eq!(err(Ask { title: " ".into(), ..ask(&p, &[]) }), "invalid");
    assert_eq!(err(Ask { members: vec![], ..ask(&p, &[]) }), "invalid");
    assert_eq!(err(Ask { again: "../x".into(), ..ask(&p, &[]) }), "invalid");
    let s = c.get(false);
    assert!(s.made.is_empty() && s.config.projects.is_empty());
    assert!(!c.0.made_file().exists());
}

#[test]
fn the_folder_of_the_follow_up_means_its_project_and_the_root_adds_nothing() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app/AI-Coordination");
    let a = c.create(ask(&p, &[])).unwrap();
    assert_eq!((a.id.as_str(), a.snapshot.config.projects[0].label.as_str()), ("app-001", "app"));
    let b = c.create(ask(&e.root, &[])).unwrap();
    assert_eq!((b.id.as_str(), b.snapshot.config.projects.len()), ("coord-001", 1));
}

#[test]
fn a_mission_that_is_already_there_keeps_its_identifier() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let a = c.create(Ask { again: "HUB-12".into(), ..ask(&p, &[]) }).unwrap();
    let b = c.create(Ask { again: "HUB-12".into(), ..ask(&p, &[]) }).unwrap();
    assert_eq!((a.id.as_str(), b.snapshot.made.len()), ("HUB-12", 1), "one tile for one mission");
}

#[test]
fn one_file_of_the_user_for_two_ais_is_followed_as_it_is() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let f = put(p.join("agent.md"), ONE_FILE);
    let before = hashes(&p);
    let a = c.create(ask(&p, &[&f])).unwrap();
    assert_eq!(a.id, "app-001");
    let s = look(&c);
    let card = s.body.folders.iter().find(|x| x.key == a.key).expect("a tile");
    assert_eq!((card.base, card.project.as_deref(), card.files[0].name.as_str(), card.files[0].state), ("files", Some("app"), "agent.md", "ok"));
    let bar = card.info.progress.as_ref().unwrap();
    assert_eq!((bar.done, bar.total, bar.percent), (2, 4, 50));
    assert_eq!(card.info.members.iter().map(|m| (m.name.as_str(), m.lead, m.done, m.total)).collect::<Vec<_>>(), [("Claude", true, 1, 2), ("Codex", false, 1, 2)]);
    assert_eq!(c.document(&a.key, "agent.md").unwrap().text, ONE_FILE);
    assert_eq!(c.place_of(&a.key, None).unwrap(), f);
    assert_eq!(c.document(&a.key, "TASKS.md").unwrap_err(), "refused");
    assert_eq!(c.write_resume(&a.key, "REPRISE.md", "x").unwrap_err(), "refused");
    assert_eq!(c.papers(&a.key).unwrap_err(), "refused");
    // A task finished later moves the bar.
    fs::write(&f, ONE_FILE.replace("- [ ] La relecture", "- [x] La relecture, vue")).unwrap();
    let s = look(&c);
    assert_eq!(s.body.folders[0].info.progress.as_ref().unwrap().percent, 75);
    assert_eq!(all_files(&p), ["agent.md"], "no other file");
    assert_eq!(before.len(), 1);
    // Taken off: the file stays.
    let s = c.forget(&a.key).unwrap();
    assert!(s.made.is_empty() && s.body.folders.is_empty());
    assert!(look(&c).body.folders.is_empty() && f.exists());
}

#[test]
fn several_files_from_anywhere_and_one_that_disappears() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let a = put(p.join("docs/suivi.txt"), "| Tâche | Qui | Statut |\r\n|---|---|---|\r\n| Moteur | Codex | Fait |\r\n");
    let b = put(e.tmp.path().join("elsewhere/suivi.txt"), "- [ ] Autre\n");
    let made = c.create(ask(&p, &[&a, &b, &a])).unwrap();
    let inner = text(&Path::new("docs").join("suivi.txt"));
    let s = look(&c);
    let f = &s.body.folders[0];
    assert_eq!(f.files.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), [inner.as_str(), "suivi.txt"]);
    assert_eq!(f.info.progress.as_ref().unwrap().percent, 50, "the table of one, the box of the other");
    fs::remove_file(&a).unwrap();
    let s = look(&c);
    let f = &s.body.folders[0];
    assert_eq!(f.files[0].state, "missing");
    assert_eq!(f.info.lots.len(), 1);
    assert_eq!(c.document(&made.key, &inner).unwrap_err(), "gone");
    assert_eq!(c.document(&made.key, "suivi.txt").unwrap().text, "- [ ] Autre\n");
}

fn with_dirs(at: &Path, files: &[&Path], dirs: &[&Path]) -> Ask {
    Ask { dirs: dirs.iter().map(|d| text(d)).collect(), ..ask(at, files) }
}

#[test]
fn a_whole_folder_kept_outside_the_project_and_what_is_added_to_it_later() {
    let e = env();
    let c = on(&e);
    let (p, d) = (folder(&e, "app"), folder(&e, "elsewhere").join("agents"));
    put(d.join("README.md"), "# Nos agents\n");
    put(d.join("claude/suivi.txt"), "- [x] Le moteur\n- [ ] La page\n");
    for out in ["node_modules/pkg/a.md", ".git/b.md", "image.png", "secret/c.md"] {
        put(d.join(out), "- [ ] Rien\n");
    }
    c.0.st().settings.denied.push(text(&d.join("secret")));
    let a = c.create(with_dirs(&p, &[], &[&d])).unwrap();
    assert_eq!((a.id.as_str(), a.snapshot.made[0].files.len(), a.snapshot.made[0].dirs.clone()), ("app-001", 0, vec![text(&d)]));
    let shown = |n: &str| text(&n.split('/').fold(PathBuf::from("agents"), |p, x| p.join(x)));
    let names = |s: &Snapshot| s.body.folders[0].files.iter().map(|f| (f.name.clone(), f.state, f.about)).collect::<Vec<_>>();
    let s = look(&c);
    assert_eq!(names(&s), [(shown("claude/suivi.txt"), "ok", Some(false)), (shown("README.md"), "ok", Some(false))]);
    assert_eq!(s.body.folders[0].files[0].path.as_deref(), Some(&*text(&d.join("claude").join("suivi.txt"))));
    assert_eq!(s.body.folders[0].info.progress.as_ref().unwrap().percent, 50);
    // One more, written later: it is followed by itself, and it is the one that speaks of the mission.
    put(d.join("codex.md"), "# APP-001\n- [x] Un\n- [x] Deux\n- [x] Trois\n- [ ] Quatre\n");
    let s = look(&c);
    assert_eq!(names(&s)[1], (shown("codex.md"), "ok", Some(true)));
    assert_eq!(s.body.folders[0].info.progress.as_ref().unwrap().percent, 75);
    assert_eq!(c.document(&a.key, &shown("README.md")).unwrap().text, "# Nos agents\n");
    assert_eq!(c.document(&a.key, &shown("secret/c.md")).unwrap_err(), "refused");
    assert_eq!(c.place_of(&a.key, None).unwrap(), d, "the folder itself is shown");
    assert!(all_files(&p).is_empty() && all_files(&d).len() == 7, "nothing was written");
    // Kept over a restart, here with settings that forbid nothing.
    assert_eq!(look(&on(&e)).body.folders[0].files.len(), 4);
}

#[test]
fn in_a_followed_folder_only_what_names_the_mission_tells_that_it_began() {
    let e = env();
    let c = on(&e);
    let (p, d) = (folder(&e, "app"), folder(&e, "agents"));
    put(d.join("notes.md"), "# Notes\n");
    let a = c.create(with_dirs(&p, &[], &[&d])).unwrap();
    let since = a.snapshot.made[0].created_ms;
    let card = |c: &Coord| (look(c).body.folders[0].info.state, look(c).body.folders[0].info.updated_ms);
    std::thread::sleep(std::time::Duration::from_millis(30));
    put(d.join("notes.md"), "# Notes\nAnother work, and app-0012.\n");
    assert_eq!(card(&c), ("ready", Some(since)));
    put(d.join("codex.md"), "# The page, app-001\n- [ ] One\n");
    let (state, at) = card(&c);
    assert!(state == "doing" && at > Some(since), "{state} {at:?} {since}");
}

#[test]
fn a_followed_folder_that_is_emptied_or_gone_says_so_and_nothing_else_is_opened_instead() {
    let e = env();
    let c = on(&e);
    let (p, d) = (folder(&e, "app"), folder(&e, "agents"));
    let f = put(d.join("a.md"), ONE_FILE);
    put(p.join("TASKS.md"), "private");
    let a = c.create(with_dirs(&p, &[], &[&d])).unwrap();
    assert_eq!(look(&c).body.folders[0].info.lots.len(), 4);
    let state = |c: &Coord| look(c).body.folders[0].files.iter().map(|f| (f.name.clone(), f.state)).collect::<Vec<_>>();
    fs::remove_file(&f).unwrap();
    assert_eq!(state(&c), [("agents".to_string(), "empty")]);
    let refused = |c: &Coord| (c.document(&a.key, "TASKS.md").unwrap_err(), c.write_resume(&a.key, "REPRISE.md", "x").unwrap_err(), c.papers(&a.key).unwrap_err());
    assert_eq!(refused(&c), ("refused", "refused", "refused"));
    fs::remove_dir(&d).unwrap();
    assert_eq!(state(&c), [("agents".to_string(), "missing")]);
    assert_eq!((refused(&c), c.place_of(&a.key, None).unwrap_err()), (("refused", "gone", "gone"), "gone"));
    put(d.join("b.md"), ONE_FILE);
    assert_eq!(state(&c), [(text(&Path::new("agents").join("b.md")), "ok")]);
    c.0.st().settings.denied.push(text(&d));
    assert_eq!(state(&c), [("agents".to_string(), "unreadable")]);
    assert_eq!(c.place_of(&a.key, None).unwrap_err(), "refused");
}

#[test]
fn a_file_and_its_folder_are_read_once_and_a_folder_goes_with_the_one_above() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let (d, f) = (p.join("notes"), put(p.join("notes/agents/a.md"), ONE_FILE));
    let a = c.create(with_dirs(&p, &[&f], &[&d.join("agents"), &d, &d.join("agents")])).unwrap();
    assert_eq!(a.snapshot.made[0].dirs, [text(&d)]);
    let s = look(&c);
    let card = &s.body.folders[0];
    assert_eq!((card.files.len(), card.files[0].about, card.info.lots.len()), (1, None, 4), "the one that was chosen by hand");
}

#[test]
fn a_folder_that_cannot_be_followed_is_refused_with_its_reason() {
    let e = env();
    let c = on(&e);
    let (p, d) = (folder(&e, "app"), folder(&e, "agents"));
    let state = |at: &Path| c.check_folder(&text(at)).state;
    let said = |at: &Path| c.create(with_dirs(&p, &[], &[at])).unwrap_err();
    assert_eq!((state(&d), said(&d).as_str()), ("empty", "dir_empty"));
    assert_eq!((state(&d.join("no")), said(&d.join("no")).as_str()), ("gone", "dir_gone"));
    for i in 0..60 {
        put(d.join(format!("{i:02}.md")), "x");
    }
    let got = c.check_folder(&text(&d));
    assert_eq!((got.state, got.files.len()), ("ok", 60));
    let a = c.create(with_dirs(&p, &[], &[&d])).unwrap();
    put(d.join("one-more.md"), "- [ ] app-001\n");
    assert_eq!((state(&d), said(&d).as_str()), ("too_many", "dir_too_many"));
    // It grew after it was chosen: the newest are followed, and it is told.
    let s = look(&c);
    let card = s.body.folders.iter().find(|f| f.key == a.key).unwrap();
    assert_eq!((card.files.len(), card.files.last().unwrap().state), (61, "more"));
    assert!(card.files.iter().any(|f| f.name.ends_with("one-more.md") && f.about == Some(true)));
    c.0.st().settings.denied.push(text(&d));
    assert_eq!((state(&d), said(&d).as_str()), ("refused", "dir_refused"));
    assert_eq!(c.get(false).made.len(), 1, "a refusal creates nothing");
}

#[test]
fn a_link_in_a_followed_folder_leads_nowhere() {
    let e = env();
    let c = on(&e);
    let (p, d, other) = (folder(&e, "app"), folder(&e, "agents"), folder(&e, "other"));
    put(d.join("a.md"), ONE_FILE);
    put(other.join("b.md"), ONE_FILE);
    crate::live::tests::link_folder(&d.join("way"), &other);
    c.create(with_dirs(&p, &[], &[&d])).unwrap();
    assert_eq!(look(&c).body.folders[0].files.len(), 1);
}

#[test]
fn the_same_documents_are_not_shown_twice() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let f = put(p.join("AI-Coordination/TASKS.md"), "| Lot | Responsable | État |\n|---|---|---|\n| 1 | Codex | En cours |\n");
    let a = c.create(ask(&p, &[&f])).unwrap();
    let s = look(&c);
    assert_eq!(s.body.folders.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), [a.key.as_str()]);
    assert_eq!(s.body.folders[0].info.lots.len(), 1);
}

#[test]
fn a_file_moved_to_a_forbidden_place_is_no_longer_read() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let f = put(p.join("notes/a.md"), ONE_FILE);
    let a = c.create(ask(&p, &[&f])).unwrap();
    c.0.st().settings.denied.push(text(&p.join("notes")));
    let s = look(&c);
    assert_eq!(s.body.folders[0].files[0].state, "unreadable");
    assert!(s.body.folders[0].info.lots.is_empty());
    assert_eq!(c.document(&a.key, &text(&Path::new("notes").join("a.md"))).unwrap_err(), "refused");
}

#[test]
fn an_unreadable_list_is_started_again_and_a_full_one_makes_room() {
    let e = env();
    fs::create_dir_all(e.tmp.path().join("data")).unwrap();
    fs::write(e.tmp.path().join("data/coordination-made.json"), "{ not json").unwrap();
    let c = on(&e);
    assert!(c.get(false).made.is_empty());
    let p = folder(&e, "app");
    let max = memcore_core::coord::made::MAX_MADE;
    for _ in 0..max {
        c.create(ask(&p, &[])).unwrap();
    }
    // None of them was started: none is dropped in silence.
    assert_eq!(c.create(ask(&p, &[])).unwrap_err(), "too_many");
    assert_eq!(c.get(false).made.len(), max);
    let mission = "# app-007\n<!-- mission id=\"app-007\" status=\"in_progress\" owner=\"Claude\" title=\"x\" updated=\"2026-12-26T10:00+01:00\" -->\n";
    put(p.join("AI-Coordination/app-007/MISSION.md"), mission);
    let s = look(&c);
    assert!(s.made.iter().any(|m| m.id == "app-007" && m.found), "{} {:?} {:?}", s.status, s.problem, s.body.folders);
    c.create(ask(&p, &[])).unwrap();
    let s = c.get(false);
    assert_eq!(s.made.len(), max);
    assert!(!s.made.iter().any(|m| m.id == "app-007"), "the one that has documents made room");
}

#[test]
fn a_coordination_that_was_started_does_not_come_back_when_its_documents_are_deleted() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let a = c.create(ask(&p, &[])).unwrap();
    assert!(!look(&c).made[0].found);
    let dir = p.join("AI-Coordination").join(&a.id);
    put(dir.join("MISSION.md"), &format!("# {0}\n<!-- mission id=\"{0}\" status=\"completed\" owner=\"Claude\" title=\"x\" updated=\"2026-12-26T10:00+01:00\" -->\n", a.id));
    let s = look(&c);
    assert!(s.made[0].found && s.body.folders.len() == 1, "{:?}", s.body.folders);
    fs::remove_dir_all(&dir).unwrap();
    let s = look(&c);
    assert!(s.made[0].found && s.body.folders.is_empty());
    // And after a restart.
    assert!(Coord::new(e.live.clone()).get(false).made[0].found);
}

#[test]
fn a_file_whose_work_is_finished_starts_from_nothing_and_its_own_part_counts() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "app");
    let old = "# Suivi\n- [x] Le plan\n- [x] Le logo\n";
    let f = put(p.join("notes.md"), old);
    let a = c.create(ask(&p, &[&f])).unwrap();
    let card = |s: &Snapshot| s.body.folders.iter().find(|x| x.key == a.key).map(|x| (x.info.state, x.info.progress.as_ref().map(|p| (p.done, p.total)))).expect("a tile");
    assert_eq!(card(&look(&c)), ("ready", None), "what was done before is not its progress");
    fs::write(&f, format!("{old}\n## app-001\n- [x] Le moteur\n- [ ] La page\n")).unwrap();
    assert_eq!(card(&look(&c)).1, Some((1, 2)));
    // Kept over a restart.
    fs::write(&f, format!("{old}- [ ] La suite\n")).unwrap();
    assert_eq!(card(&look(&on(&e))).1, Some((0, 1)));
}

#[test]
fn another_project_with_the_same_name_does_not_take_the_tiles_of_the_first() {
    let e = env();
    let c = on(&e);
    let (p, q) = (folder(&e, "one/atlas"), folder(&e, "two/atlas"));
    c.create(ask(&p, &[])).unwrap();
    let s = c.set(serde_json::json!({ "projects": [{ "label": "atlas", "path": text(&q) }] })).unwrap();
    assert_eq!((s.config.projects[0].id.as_str(), s.made[0].project.as_deref()), ("atlas", None));
}

#[test]
fn a_form_that_is_changed_replaces_its_tile() {
    let e = env();
    let c = on(&e);
    let (p, q) = (folder(&e, "app"), folder(&e, "other"));
    let a = c.create(ask(&p, &[])).unwrap();
    let b = c.create(Ask { replaces: a.key, ..ask(&q, &[]) }).unwrap();
    assert_eq!(b.snapshot.made.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["other-001"]);
    let b = c.create(Ask { replaces: b.key, again: "other-001".into(), title: "New".into(), ..ask(&q, &[]) }).unwrap();
    assert_eq!(b.snapshot.made.iter().map(|m| (m.id.as_str(), m.title.as_str())).collect::<Vec<_>>(), [("other-001", "New")]);
}

#[test]
fn a_private_project_stays_private_after_it_left_the_settings() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "Hiddenplace");
    c.create(Ask { title: "Hiddenplace: redo the page".into(), ..ask(&p, &[]) }).unwrap();
    let put = |private: bool| c.set(serde_json::json!({ "projects": [{ "label": "Hiddenplace", "path": text(&p), "private": private }] })).unwrap();
    assert_eq!((put(false).made[0].private, put(false).made[0].title.as_str()), (false, "Hiddenplace: redo the page"));
    let s = put(true);
    assert_eq!((s.made[0].private, s.made[0].title.as_str()), (true, "[private]: redo the page"));
    let s = c.set(serde_json::json!({ "projects": [] })).unwrap();
    assert_eq!((s.made[0].project.as_deref(), s.made[0].private, s.made[0].title.as_str()), (None, true, "[private]: redo the page"));
}

#[test]
fn the_team_of_a_tile_names_no_private_project() {
    let e = env();
    let (c, p) = (on(&e), folder(&e, "atlas"));
    let mut a = ask(&p, &[]);
    (a.members[0].name, a.members[0].role) = ("Claude Hiddenplace".into(), "Pictures of Hiddenplace".into());
    a.draft = serde_json::json!({ "what": "Do it", "agents": "Pictures of Hiddenplace" });
    c.create(a).unwrap();
    let mut projects = serde_json::to_value(&c.0.st().settings.projects).unwrap();
    projects.as_array_mut().unwrap().push(serde_json::json!({ "label": "Hiddenplace", "path": text(&folder(&e, "Hiddenplace")), "private": true }));
    c.set(serde_json::json!({ "projects": projects })).unwrap();
    let s = look(&c);
    let m = &s.made[0].members[0];
    assert_eq!((m.name.as_str(), m.role.as_str(), m.lead), ("Claude [private]", "Pictures of [private]", true));
    // The form opens again as it was typed, and what is kept is not changed.
    assert_eq!(s.made[0].draft["agents"], "Pictures of Hiddenplace");
    assert_eq!(c.0.made().list[0].members[0].role, "Pictures of Hiddenplace");
}

/// The conversation that goes on has a title of its own, which is the name of the tile when nothing was asked.
#[test]
fn a_private_tile_never_gives_the_title_of_its_conversation() {
    let e = env();
    let c = on(&e);
    let p = folder(&e, "quiet");
    let made = |title: &str, talk: Value| {
        let mut a = ask(&p, &[]);
        a.title = title.into();
        a.draft = serde_json::json!({ "what": "", "talk": talk });
        c.create(a).unwrap().key
    };
    let talk = |t: &str| serde_json::json!({ "ai": "Claude", "id": "x", "title": t });
    let keys = [
        made("“Blue fox plans”", talk("Blue fox plans")), made("Go on with Blue  Fox plans", talk("blue fox plans")), made("“Blue fox…”", talk("")),
        made("The engine", talk("Blue fox plans, a.b@unit.example")), made("A new one", Value::Null),
    ];
    let shown = || keys.iter().map(|k| { let m = look(&c).made.into_iter().find(|m| m.key == *k).unwrap(); (m.title, m.draft["talk"]["title"].as_str().map(String::from)) }).collect::<Vec<_>>();
    let open = shown();
    assert_eq!(open[0], ("“Blue fox plans”".into(), Some("Blue fox plans".into())));
    assert_eq!(open[3], ("The engine".into(), Some("Blue fox plans, [email]".into())));
    // Made private afterwards: the project decides, whatever the tile was.
    let mut projects = serde_json::to_value(&c.0.st().settings.projects).unwrap();
    projects[0]["private"] = Value::Bool(true);
    c.set(serde_json::json!({ "projects": projects })).unwrap();
    let hidden = shown();
    assert!(hidden.iter().all(|(_, t)| t.is_none()));
    assert_eq!(hidden.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["[private]-001", "[private]-002", "[private]-003", "The engine", "A new one"]);
    assert!(!serde_json::to_string(&look(&c)).unwrap().to_lowercase().contains("blue fox"));
    // What is kept is not changed: public again, the titles are back.
    projects[0]["private"] = Value::Bool(false);
    c.set(serde_json::json!({ "projects": projects })).unwrap();
    assert_eq!(shown(), open);
}

/// The agents of an AI are kept with it, cut when they are too long or too many, and its tile shows what each one does.
#[test]
fn the_agents_of_an_ai_are_kept_and_followed() {
    let e = env();
    let p = folder(&e, "atlas");
    let c = on(&e);
    let mut a = ask(&p, &[]);
    let helper = |name: &str, about: &str| Helper { name: name.into(), about: about.into() };
    a.members[0].agents = vec![helper("dev", "Writes\nthe code"), helper("tester", &"x".repeat(900)), helper("  ", "nobody")];
    a.members[1].agents = (0..90).map(|i| helper(&format!("a{i}"), "")).collect();
    let id = c.create(a).unwrap().id;
    let made = look(&c).made;
    let kept = &made[0].members;
    assert_eq!(kept[0].agents.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["dev", "tester"]);
    assert!(!kept[0].agents[0].about.contains('\n') && kept[0].agents[1].about.chars().count() <= 160);
    assert_eq!(kept[1].agents.len(), memcore_core::coord::made::MAX_AGENTS);
    put(p.join("AI-Coordination").join(&id).join("MISSION.md"), &format!("# {id}\n<!-- mission id=\"{id}\" status=\"in_progress\" owner=\"Claude\" title=\"The engine\" updated=\"2026-12-26T10:00+01:00\" -->\n\n| Task | Owner | Result | State |\n|---|---|---|---|\n| 1 | Claude (dev) | Engine | completed |\n| 2 | tester | Tests | in_progress |\n"));
    let s = look(&c);
    let f = s.body.folders.iter().find(|f| f.info.id.eq_ignore_ascii_case(&id)).expect("a tile");
    let lead = f.info.members.iter().find(|m| m.key == "CLAUDE").unwrap();
    assert_eq!(lead.agents.iter().map(|h| (h.name.as_str(), h.state, h.done, h.total)).collect::<Vec<_>>(), [("dev", "closed", 1, 1), ("tester", "doing", 0, 1)]);
    assert!(f.info.members.iter().all(|m| m.key == "CLAUDE" || m.key == "CODEX"), "no agent became one more AI");
}

/// What an earlier version kept has no agents: it is read as it is.
#[test]
fn a_coordination_kept_before_has_no_agents() {
    let m: Mate = serde_json::from_str(r#"{"name":"Claude","role":"","lead":true}"#).unwrap();
    assert!(m.agents.is_empty());
}
