//! Tests of `coord_look.rs`: a child of `coord::tests`, for its helpers. Made-up projects in a temporary folder only.
use super::*;
use crate::coord::look::{look_at, Seen};

const T0: i64 = 1_798_300_000_000;
const LOTS: &str = "| Lot | Responsable | Résultat | Fichiers | État |\n|---|---|---|---|---|\n| 1 | Codex | Moteur | a | Validée |\n| 2 | Claude | Tests | b | En cours |\n";

fn put(p: PathBuf, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}
fn mark(id: &str, status: &str, title: &str, day: u32) -> String {
    format!("# {id} | {title}\n<!-- mission id=\"{id}\" status=\"{status}\" owner=\"claude\" title=\"{title}\" updated=\"2026-12-{day:02}T10:00+01:00\" -->\n")
}
fn config(e: &Env) -> Settings {
    Settings { owner_name: "Aurore".into(), denied: vec![denied_dir(e).to_string_lossy().into_owned()], ..Settings::default() }
}
fn seen(e: &Env, dir: &Path) -> Seen {
    look_at(&config(e), &[], &dir.to_string_lossy(), None, T0).unwrap()
}
fn ids(s: &Seen) -> Vec<&str> {
    s.missions.iter().map(|m| m.id.as_str()).collect()
}

#[test]
fn an_ordinary_project_has_nothing_to_go_on_with() {
    let e = env();
    let d = e.tmp.path().join("Projet été");
    for f in ["README.md", "TODO.md", "src/main.rs", "node_modules/x/TASKS.md", ".git/HANDOFF.md"] {
        put(d.join(f), "x");
    }
    let s = seen(&e, &d);
    assert!(s.rules.is_empty() && s.places.is_empty() && s.missions.is_empty() && s.projects.is_empty());
    assert!(!s.more && s.closed == 0 && !s.blank);
}

#[test]
fn an_empty_folder_is_a_new_project() {
    let e = env();
    let d = e.tmp.path().join("Nouveau");
    fs::create_dir_all(d.join(".git")).unwrap();
    put(d.join("Desktop.ini"), "x");
    assert!(seen(&e, &d).blank);
    put(d.join("notes.txt"), "x");
    assert!(!seen(&e, &d).blank);
}

#[test]
fn an_open_mission_is_found_with_its_team_and_nothing_is_touched() {
    let e = env();
    let d = e.tmp.path().join("Projet été");
    let c = d.join("AI-Coordination");
    put(c.join("TASKS.md"), &format!("{}\n{LOTS}", mark("HUB-1", "in_progress", "Refonte", 20)));
    put(c.join("MISSION-CODEX.md"), "x");
    put(c.join("other notes.md"), "never opened");
    put(c.join("HUB-0/TASKS.md"), &mark("HUB-0", "completed", "Ancien", 10));
    let before = hashes(&c);
    let s = seen(&e, &d);
    assert_eq!(ids(&s), ["HUB-1"]);
    assert_eq!(s.closed, 1);
    let m = &s.missions[0];
    assert_eq!((m.sub.as_str(), m.state, m.title.as_deref()), ("AI-Coordination", "doing", Some("Refonte")));
    assert_eq!(m.members.iter().map(|x| (x.name.as_str(), x.lead)).collect::<Vec<_>>(), [("Claude", true), ("Codex", false)]);
    assert_eq!(s.places[0].files, ["MISSION-CODEX.md", "TASKS.md"]);
    assert_eq!(before, hashes(&c));
    // Named, so that the user can choose it; what it says stays in it.
    assert!(s.texts.iter().any(|t| t.ends_with("other notes.md")), "{:?}", s.texts);
    assert!(!serde_json::to_string(&s).unwrap().contains("never opened"));
}

#[test]
fn files_made_without_this_app_are_found_where_people_keep_them() {
    let e = env();
    let d = e.tmp.path().join("Other tools");
    for f in ["CLAUDE.md", "AGENTS.md", ".cursor/rules/style.mdc", ".github/copilot-instructions.md", "docs/handoff.md", ".ai/PLAN.md", ".ai/STATUS.md", ".ai/DECISIONS.md"] {
        put(d.join(f), "Some text of its own.");
    }
    let s = seen(&e, &d);
    assert_eq!(s.rules.iter().map(|r| (r.path.as_str(), r.ai)).collect::<Vec<_>>(), [("CLAUDE.md", "Claude"), ("AGENTS.md", ""), (".github/copilot-instructions.md", "Copilot"), (".cursor/rules", "Cursor")]);
    assert_eq!(s.places.iter().map(|p| p.sub.as_str()).collect::<Vec<_>>(), [".ai", "docs"]);
    assert!(s.missions.is_empty(), "nothing is made up from a text that names no mission");
}

#[test]
fn a_long_list_of_missions_gives_the_open_ones_and_a_folder_of_its_own_wins() {
    let e = env();
    let d = e.tmp.path().join("AI-Coordination");
    let mut all: String = (1..=25).map(|n| mark(&format!("OLD-{n}"), "completed", "Done", 1)).collect();
    all += &mark("NEW-1", "in_progress", "From the list", 20);
    all += &mark("NEW-2", "blocked", "Second", 22);
    put(d.join("TASKS.md"), &all);
    put(d.join("NEW-1/MISSION.md"), &format!("{}\n{LOTS}", mark("NEW-1", "in_progress", "From its folder", 20)));
    let s = seen(&e, &d);
    assert_eq!(ids(&s), ["NEW-2", "NEW-1"]);
    assert_eq!((s.missions[1].sub.as_str(), s.missions[1].title.as_deref()), ("NEW-1", Some("From its folder")));
    assert_eq!(s.closed, 25);
    assert_eq!(s.missions[0].members.iter().map(|m| (m.name.as_str(), m.lead)).collect::<Vec<_>>(), [("Claude", true)]);
}

#[test]
fn a_folder_of_projects_names_those_that_have_a_coordination() {
    let e = env();
    let d = e.tmp.path().join("Work");
    put(d.join("One/AI-Coordination/TASKS.md"), &mark("ONE-1", "in_progress", "x", 2));
    put(d.join("Two/readme.md"), "x");
    put(d.join("AI-Coordination/TASKS.md"), &mark("ALL-1", "in_progress", "x", 2));
    let s = seen(&e, &d);
    assert_eq!(s.projects, ["One"]);
    assert_eq!(ids(&s), ["ALL-1"]);
}

#[test]
fn forbidden_folders_and_links_stay_out() {
    let e = env();
    let secret = denied_dir(&e);
    put(secret.join("TASKS.md"), &mark("SEC-1", "in_progress", "x", 2));
    put(secret.join("AI-Coordination/TASKS.md"), &mark("SEC-2", "in_progress", "x", 2));
    let at = |p: &Path, denied: &[String]| look_at(&config(&e), denied, &p.to_string_lossy(), None, T0);
    assert_eq!(at(&secret, &[]).unwrap_err(), "refused");
    assert_eq!(at(&secret.join("AI-Coordination"), &[]).unwrap_err(), "refused");
    // Around it: it is stepped over, without a word.
    let s = at(e.tmp.path(), &[]).unwrap();
    assert!(s.missions.is_empty() && !serde_json::to_string(&(&s.places, &s.projects)).unwrap().contains("Secretplace"));
    // A folder typed in the form counts before it is saved.
    let typed = e.tmp.path().join("Typed");
    put(typed.join("TASKS.md"), &mark("TYP-1", "in_progress", "x", 2));
    assert_eq!(ids(&at(&typed, &[]).unwrap()), ["TYP-1"]);
    assert_eq!(at(&typed, &[typed.to_string_lossy().into_owned()]).unwrap_err(), "refused");
    let open = e.tmp.path().join("Open");
    fs::create_dir_all(&open).unwrap();
    for (link, to) in [("AI-Coordination", &typed), ("docs", &secret)] {
        crate::live::tests::link_folder(&open.join(link), to);
    }
    let s = at(&open, &[]).unwrap();
    assert!(s.places.is_empty() && s.missions.is_empty(), "a link is not followed");
}

#[test]
fn what_is_not_a_folder_of_this_computer_is_refused() {
    let e = env();
    let at = |p: &str| look_at(&config(&e), &[], p, None, T0).unwrap_err();
    assert_eq!(at(&e.tmp.path().join("nowhere").to_string_lossy()), "missing");
    for p in ["", "relative", r"\\server\share"] {
        assert_eq!(at(p), "refused", "{p}");
    }
}

#[test]
fn the_texts_of_the_user_are_offered_by_name_whatever_it_is() {
    let e = env();
    let p = e.tmp.path().join("app");
    for f in ["agent.md", "Suivi des deux IA.md", "plan.txt", "README.md", "LICENSE", "notes.md", "main.rs", "docs/Partage.md", "docs/deep/er/No.md", "src/other.md", "node_modules/x.md", ".ai/rules/r.md"] {
        put(p.join(f), "secret words");
    }
    let s = seen(&e, &p);
    assert_eq!(s.rules.iter().map(|r| (r.path.as_str(), r.dir)).collect::<Vec<_>>(), [("agent.md", false), (".ai/rules", true)], "shown as it is written");
    let texts: Vec<String> = s.texts.iter().map(|t| t.replace(std::path::MAIN_SEPARATOR, "/")).collect();
    assert_eq!(texts, ["notes.md", "plan.txt", "Suivi des deux IA.md", "docs/Partage.md", ".ai/rules/r.md"]);
    assert!(s.places.is_empty() && s.missions.is_empty());
}
