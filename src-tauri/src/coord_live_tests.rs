//! Tests of `coord_live.rs`: a child of `coord::tests`, for its helpers. Made-up conversations in a temporary folder only.
use super::talks_tests::{cfg, door, pc, put, uid, FakeDoor, Pc};
use super::*;
use crate::coord::live_teams::{load, make_room, track, CardTalk, LiveMember, LiveTeam, Row, LONG};
use crate::coord::talks::{Opened, APP_READS};
use memcore_core::coord::made::Made;
use memcore_core::coord::steps::Whose;
use memcore_core::faces::project_slug;
use memcore_core::talks::Ai;
use serde_json::json;

/// What every step and every message says here.
const SAID: &str = "never leaves this file";

/// A list of steps, as Claude writes it: `x` done, `>` under way, `.` to do.
fn list(marks: &str) -> String {
    let status = |c| match c {
        'x' => "completed",
        '>' => "in_progress",
        _ => "pending",
    };
    call(json!({ "items": marks.chars().map(|c| json!({ "content": SAID, "status": status(c) })).collect::<Vec<_>>() }))
}
fn next() -> String {
    call(json!({ "advance": true }))
}
fn call(input: Value) -> String {
    json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "name": "mcp__turn__update_plan", "input": input }] } }).to_string()
}

/// The page, open, and the worker behind it.
struct View {
    p: Pc,
    c: Coord,
    w: Worker,
    gen: u64,
    now: i64,
    projects: Value,
}
fn view(p: Pc, projects: Value) -> View {
    let mut v = View { c: p.coord(projects.clone()), w: Worker::new(p.coord(json!([])).0), p, gen: 0, now: 1_000_000, projects };
    v.open();
    v
}
impl View {
    fn open(&mut self) {
        *self.c.0.places.lock().unwrap() = Some(self.p.src.clone());
        self.c.0.st().open_until = i64::MAX;
        self.w = Worker::new(self.c.0.clone());
        self.gen = self.c.0.gen.load(Ordering::SeqCst);
    }
    /// The app is closed and opened again: only what is on the disk is left.
    fn restart(&mut self) {
        self.c.0.gen.fetch_add(1, Ordering::SeqCst); // its thread, if it has one, ends with it
        if self.settings_file().exists() {
            self.projects = serde_json::to_value(load_settings(&self.settings_file()).unwrap().projects).unwrap();
        }
        self.c = self.p.coord(self.projects.clone());
        self.open();
    }
    /// The next round, after `ms`. With new settings a thread starts afresh: it ends here, and another worker does its round for it.
    fn after(&mut self, ms: i64) -> Vec<String> {
        self.now += ms;
        if self.c.0.gen.load(Ordering::SeqCst) != self.gen {
            self.gen = self.c.0.gen.fetch_add(1, Ordering::SeqCst) + 1;
            self.w = Worker::new(self.c.0.clone());
        }
        self.w.step(self.gen, self.now);
        self.said()
    }
    fn look(&mut self) -> Vec<String> {
        self.after(60_000)
    }
    fn teams(&self) -> Vec<LiveTeam> {
        self.c.0.st().body.teams.clone()
    }
    /// `*Family Lead 1/3: Dev, Tests 2/2`, a star for one that is followed.
    fn said(&self) -> Vec<String> {
        let one = |m: &LiveMember| format!("{}{}", m.name.as_deref().unwrap_or("-"), m.done.zip(m.total).map(|(d, t)| format!(" {d}/{t}")).unwrap_or_default());
        self.teams().iter().map(|t| format!("{}{:?} {}: {}", if t.followed { "*" } else { "" }, t.how, one(&t.lead), t.agents.iter().map(one).collect::<Vec<_>>().join(", "))).collect()
    }
    fn others(&self) -> Vec<String> {
        self.teams()[0].others.iter().map(|m| m.name.clone().unwrap_or_default()).collect()
    }
    /// What the page sends back for this member of the first team.
    fn key(&self, name: &str) -> String {
        let t = self.teams().remove(0);
        let one = [&t.lead].into_iter().chain(&t.agents).chain(&t.others).find(|m| m.name.as_deref() == Some(name));
        one.unwrap_or_else(|| panic!("no {name}")).key.clone()
    }
    fn team(&self) -> String {
        self.teams()[0].key.clone()
    }
    fn hook(&self, event: &str, n: u32, dir: &Path) {
        self.p.e.live.on_hook_faces(&json!({ "hook_event_name": event, "session_id": uid(n), "cwd": dir.to_string_lossy() }), now_ms());
    }
    fn states(&self) -> String {
        let t = &self.teams()[0];
        format!("{}: {} | {}", t.state, t.lead.state, t.agents.iter().map(|a| a.state).collect::<Vec<_>>().join(" "))
    }
    fn file(&self) -> PathBuf {
        self.c.0.data.join("coordination-teams.json")
    }
    fn settings_file(&self) -> PathBuf {
        self.c.0.data.join("coordination.json")
    }
    /// The projects of the settings in use: identifier, label, folder.
    fn projects(&self) -> Vec<(String, String, PathBuf)> {
        self.c.0.st().settings.projects.iter().map(|p| (p.id.clone(), p.label.clone(), PathBuf::from(&p.path))).collect()
    }
}
/// A thread that started with new settings ends with the test.
impl Drop for View {
    fn drop(&mut self) {
        self.c.0.gen.fetch_add(1, Ordering::SeqCst);
    }
}

impl Pc {
    fn path(&self, n: u32, dir: &Path) -> PathBuf {
        self.src.claude.join(project_slug(&dir.to_string_lossy())).join(format!("{}.jsonl", uid(n)))
    }
    /// The transcript of a conversation with Claude, with these lines in it.
    fn log(&self, n: u32, dir: &Path, lines: &[String], minutes: u64) {
        let head = json!({ "cwd": dir.to_string_lossy(), "entrypoint": "claude-desktop" }).to_string();
        self.claude_raw(n, &dir.to_string_lossy(), &head, &lines.join("\n"), minutes);
    }
    fn add(&self, n: u32, dir: &Path, text: &str) {
        use std::io::Write;
        OpenOptions::new().append(true).open(self.path(n, dir)).unwrap().write_all(text.as_bytes()).unwrap();
    }
    /// What the Claude app keeps of it.
    fn card(&self, n: u32, dir: &Path, title: &str, by: u32, minutes: i64, archived: bool) {
        let mut v = json!({ "sessionId": format!("local_{n}"), "cliSessionId": uid(n), "title": title, "cwd": dir.to_string_lossy(), "lastActivityAt": now_ms() - minutes * 60_000, "isArchived": archived });
        if by > 0 {
            v["spawnedFrom"] = json!({ "sessionId": format!("local_{by}") });
        }
        self.app(&format!("local_{n}.json"), &v.to_string());
    }
    fn agent(&self, n: u32, dir: &Path, name: &str, about: &str, finished: bool, lines: &[String], minutes: u64) {
        let at = self.path(n, dir).with_extension("").join("subagents");
        put(&at.join(format!("agent-{name}.meta.json")), &json!({ "agentType": "general-purpose", "isBuiltIn": true, "description": about, "finished": finished }).to_string(), minutes);
        put(&at.join(format!("agent-{name}.jsonl")), &format!("{}\n", lines.join("\n")), minutes);
    }
    /// A lead and two that it started, in `Work/Atlas`.
    fn family(&self) -> PathBuf {
        let d = self.dir("Work/Atlas");
        self.card(1, &d, "Orchestrator", 0, 5, false);
        self.card(2, &d, "02 · Window", 1, 4, false);
        self.card(3, &d, "01 · Engine", 1, 3, false);
        self.log(1, &d, &[list(">..."), next()], 5);
        self.log(2, &d, &[], 4);
        self.log(3, &d, &[list("xx")], 3);
        d
    }
}
/// Every file below, with what is in it and its date.
fn everything(dir: &Path) -> Vec<(PathBuf, Vec<u8>, i64)> {
    let (mut out, mut left) = (Vec::new(), vec![dir.to_path_buf()]);
    while let Some(d) = left.pop() {
        for f in fs::read_dir(d).unwrap().flatten() {
            match f.path() {
                p if p.is_dir() => left.push(p),
                p => out.push((p.clone(), fs::read(&p).unwrap(), mtime_ms(&f.metadata().unwrap()))),
            }
        }
    }
    out.sort();
    out
}

// ---------------------------------------------------------------- what is found

#[test]
fn a_lead_and_the_ones_it_started() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Atlas App", &d, false)]));
    assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
    let t = &v.teams()[0];
    assert_eq!((t.project.as_deref(), t.project_name.as_deref(), t.title.as_deref()), (Some("atlas-app"), Some("Atlas App"), Some("Orchestrator")));
    assert_eq!((t.folder.as_deref(), t.private, t.followed), (Some(&*d.to_string_lossy()), false, false));
    assert!((now_ms() - t.updated_ms - 3 * 60_000).abs() < 30_000, "the last one that did something");
    let json = serde_json::to_value(&v.teams()).unwrap();
    let mut keys: Vec<&str> = json[0].as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["agents", "folder", "followed", "how", "key", "lead", "others", "private", "project", "projectName", "state", "title", "updatedMs"]);
    let mut keys: Vec<&str> = json[0]["lead"].as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["ai", "done", "key", "lastMs", "name", "state", "sub", "total"]);
    assert!(v.teams()[0].agents.iter().chain([&v.teams()[0].lead]).all(|m| !m.sub), "conversations, all of them");
    assert_eq!((&json[0]["how"], &json[0]["lead"]["ai"], &json[0]["agents"][1]["done"]), (&json!("family"), &json!("Claude"), &Value::Null));
    assert!(!json.to_string().contains(SAID) && !json.to_string().contains("local_") && !json.to_string().contains(&uid(1)));
}

#[test]
fn the_bar_moves_while_the_transcript_grows() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    v.p.add(1, &d, &format!("{}\n", next()));
    assert_eq!(v.look()[0], "Family Orchestrator 2/4: 01 · Engine 2/2, 02 · Window");
    // A line that is not all there yet counts once it is.
    let line = next();
    v.p.add(1, &d, &line[..40]);
    assert!(v.look()[0].contains("Orchestrator 2/4"));
    v.p.add(1, &d, &format!("{}\n", &line[40..]));
    assert!(v.look()[0].contains("Orchestrator 3/4"));
    // Nobody tells that it works: a command may take some minutes, and after ten of them its last step is taken for finished.
    for (minutes, want) in [(5, "Orchestrator 3/4"), (12, "Orchestrator 4/4")] {
        v.p.card(1, &d, "Orchestrator", 0, minutes, false);
        v.p.log(1, &d, &[list("xxx>")], minutes as u64);
        assert!(v.look()[0].contains(want), "{minutes}");
    }
    // Written again from the start, and shorter.
    v.p.log(1, &d, &[list("x>")], 0);
    assert!(v.look()[0].contains("Orchestrator 1/2"));
}

#[test]
fn a_list_far_up_in_a_long_transcript_is_found() {
    let p = pc();
    let d = p.family();
    let long = json!({ "type": "user", "message": "x".repeat(300_000) }).to_string();
    let lines: Vec<String> = [list("x>..")].into_iter().chain(std::iter::repeat_n(long, 9)).collect();
    p.log(1, &d, &lines, 0);
    let mut v = view(p, json!([]));
    assert!(v.look()[0].contains("Orchestrator 1/4"));
}

#[test]
fn only_one_long_part_is_in_memory_at_a_time() {
    let p = pc();
    let file = |name: &str, size: usize| {
        let f = p.e.tmp.path().join(name);
        put(&f, &format!("{}\n", json!({ "type": "user", "message": "x".repeat(size) })), 0);
        f
    };
    let (long, short) = (file("long.jsonl", 5 << 20), file("short.jsonl", 3 << 20));
    let read = |f: &Path| track(f, None, Whose::Talk(Ai::Claude)).is_some();
    let other = LONG.lock().unwrap_or_else(|p| p.into_inner());
    std::thread::scope(|s| {
        let reader = s.spawn(|| read(&long));
        assert!(read(&short), "the others do not wait");
        std::thread::sleep(Duration::from_millis(1_500));
        let waits = !reader.is_finished();
        drop(other);
        assert!(reader.join().unwrap() && waits);
    });
}

#[test]
fn what_each_one_does_comes_from_the_faces() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    assert_eq!(v.states(), "rest: rest | rest rest");
    v.hook("UserPromptSubmit", 2, &d);
    v.look();
    assert_eq!(v.states(), "doing: rest | rest doing");
    v.hook("PermissionRequest", 3, &d);
    v.look();
    assert_eq!(v.states(), "decision: rest | decision doing");
    for n in 1..4 {
        v.hook("Stop", n, &d);
    }
    v.look();
    assert_eq!(v.states(), "done: done | done done");
    // While the lead works, its last step is not over.
    v.p.log(1, &d, &[list("xxx>")], 5);
    assert!(v.look()[0].contains("Orchestrator 4/4"));
    v.hook("UserPromptSubmit", 1, &d);
    assert!(v.look()[0].contains("Orchestrator 3/4"));
}

#[test]
fn two_opened_by_hand_in_one_project_are_a_team_whatever_the_ai() {
    let p = pc();
    let (d, other) = (p.dir("Work/Atlas"), p.dir("Work/Other"));
    p.claude(1, &d.join(".claude").join("worktrees").join("blue"), "cli", "The import", 10);
    p.codex(2, &d, "Codex Desktop", "\"vscode\"", 20);
    p.codex(3, &d, "Codex Desktop", "{\"subagent\":\"review\"}", 1); // a helper of Codex itself
    p.claude(4, &d, "sdk-cli", "By a program", 1);
    p.claude(5, &d, "cli", "Yesterday", 7 * 60);
    p.claude(6, &other, "cli", "Alone", 1);
    put(&p.src.codex.as_ref().unwrap().join("session_index.jsonl"), &format!("{}\n", json!({ "id": uid(2), "thread_name": "Reads it again" })), 1);
    let mut v = view(p, json!([]));
    assert_eq!(v.look(), ["Project The import: Reads it again"]);
    let t = &v.teams()[0];
    assert_eq!((t.project.as_deref(), t.project_name.as_deref(), t.folder.as_deref()), (None, Some("Atlas"), Some(&*d.to_string_lossy())));
    assert_eq!(v.others(), ["Yesterday"]);
    // The other one is used after it: who leads does not change each time.
    v.p.codex(2, &d, "Codex Desktop", "\"vscode\"", 1);
    assert_eq!(v.look(), ["Project The import: Reads it again"]);
}

#[test]
fn one_alone_with_the_agents_at_work_in_it() {
    let p = pc();
    let d = p.dir("Work/Atlas");
    p.claude(1, &d, "cli", "The import", 1);
    p.agent(1, &d, "a1", "Check the links", false, &[list("x>.").replacen('{', "{\"isSidechain\":true,", 1)], 1);
    p.agent(1, &d, "b2", "Read the docs", true, &[], 30);
    p.agent(1, &d, "c3", "Long ago", true, &[], 7 * 60);
    let mut v = view(p, json!([]));
    v.hook("UserPromptSubmit", 1, &d);
    let said = v.look();
    assert!(said == ["Agents The import: Check the links 1/3, Read the docs"] || said == ["Agents The import: Read the docs, Check the links 1/3"], "{said:?}");
    let t = &v.teams()[0];
    let state = |name: &str| t.agents.iter().find(|a| a.name.as_deref() == Some(name)).unwrap().state;
    assert_eq!((t.lead.state, state("Check the links"), state("Read the docs")), ("doing", "doing", "done"));
    // An agent never leads.
    let (team, agent) = (v.team(), v.key("Read the docs"));
    v.c.follow_team(&team).unwrap();
    assert_eq!(v.c.lead_team(&team, &agent).unwrap_err(), "refused");
    v.c.drop_teammate(&team, &agent).unwrap();
    assert_eq!(v.look(), ["*Agents The import: Check the links 1/3"]);
}

#[test]
fn those_an_archived_lead_leaves_are_still_a_team() {
    let p = pc();
    let d = p.family();
    p.card(1, &d, "Orchestrator", 0, 0, true);
    let mut v = view(p, json!([]));
    assert_eq!(v.look(), ["Project 01 · Engine 2/2: 02 · Window"]);
    assert!(v.others().is_empty(), "an archived one is nowhere");
}

#[test]
fn the_same_one_in_two_accounts_counts_once() {
    let p = pc();
    let d = p.family();
    let old = json!({ "sessionId": "local_2", "cliSessionId": uid(2), "title": "Older", "cwd": d.to_string_lossy(), "lastActivityAt": now_ms() - 3_600_000, "isArchived": true });
    put(&p.src.app[0].join("other").join("org").join("local_2.json"), &old.to_string(), 0);
    let mut v = view(p, json!([]));
    assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
    assert!(v.others().is_empty());
}

// ---------------------------------------------------------------- what stays out

#[test]
fn a_private_project_gives_no_name_and_no_folder() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Quiet thing", &d, true)]));
    // Without a name, nothing says which one comes first.
    let either = |said: Vec<String>, lead: &str| said == [format!("{lead} 1/4: - 2/2, -")] || said == [format!("{lead} 1/4: -, - 2/2")];
    assert!(either(v.look(), "Family -"));
    let t = v.teams().remove(0);
    assert!(t.private && t.folder.is_none() && t.title.is_none() && t.project_name.is_none());
    let json = serde_json::to_string(&v.teams()).unwrap();
    for word in ["Atlas", "Quiet", "Orchestrator", "Engine", "Work"] {
        assert!(!json.contains(word), "{word}");
    }
    // The name somebody gives to one of them here is theirs to read.
    v.c.follow_team(&t.key).unwrap();
    v.c.name_teammate(&t.key, &t.lead.key, "The one in front").unwrap();
    assert!(either(v.look(), "*Family The one in front"));
    assert!(v.teams()[0].title.is_none());
}

#[test]
fn a_forbidden_folder_is_nowhere_to_be_seen() {
    let p = pc();
    let (secret, d) = (denied_dir(&p.e), p.dir("Work/Atlas"));
    let inner = p.dir("Secretplace/inner");
    for (n, dir) in [(1, &secret), (2, &inner), (3, &inner)] {
        p.card(n, dir, "Kept out", u32::from(n > 1), 1, false);
        p.log(n, dir, &[], 1);
    }
    p.claude(4, &secret, "cli", "Kept out", 1);
    p.claude(5, &secret, "cli", "Kept out", 1);
    // Carried on here, and started there.
    p.card(6, &d, "Shown", 0, 1, false);
    p.log(6, &d, &[], 1);
    p.card(7, &d, "Came from there", 6, 1, false);
    let heads = format!("{}\n{}", json!({ "cwd": secret.to_string_lossy(), "entrypoint": "cli" }), json!({ "cwd": d.to_string_lossy(), "entrypoint": "cli" }));
    p.claude_raw(7, &d.to_string_lossy(), &heads, "", 1);
    let mut v = view(p, json!([]));
    assert_eq!(v.look(), Vec::<String>::new());
}

#[test]
fn a_private_project_that_was_moved_gives_nothing_away() {
    let p = pc();
    let (now, open) = (p.dir("New/Hushed garden"), p.dir("Work/Open"));
    let old = |name: &str| p.e.tmp.path().join("Old").join(name);
    // The folder they were in is not there any more.
    p.claude(1, &old("Hushed garden"), "cli", "Kept to itself", 2);
    p.claude(2, &old("Hushed garden").join(".claude").join("worktrees").join("blue"), "cli", "Kept to itself too", 1);
    p.claude(3, &old("Somewhere"), "cli", "Moved away", 2);
    p.claude(4, &open, "cli", "In the open", 2);
    // Carried on in the open, and started there.
    let heads = format!("{}\n{}", json!({ "cwd": old("Hushed garden").to_string_lossy(), "entrypoint": "cli" }), json!({ "cwd": open.to_string_lossy(), "entrypoint": "cli" }));
    p.claude_raw(5, &open.to_string_lossy(), &heads, "", 1);
    let mut v = view(p, json!([cfg("Quiet", &now, true), cfg("Open", &open, false)]));
    mission(&open, "OPN-1", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("OPN-1"), "In the open | Moved away");
    assert!(v.teams().is_empty());
}

#[test]
fn a_private_worktree_is_not_offered_to_the_team_of_its_project() {
    let p = pc();
    let d = p.family();
    let tree = p.dir("Work/Atlas/.claude/worktrees/blue");
    p.claude(8, &d, "cli", "By hand", 2);
    p.claude(9, &tree, "cli", "Kept to itself", 1);
    let mut v = view(p, json!([cfg("Atlas", &d, false), cfg("Hushed", &tree, true)]));
    assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
    assert_eq!(v.others(), ["By hand"]);
}

#[test]
fn the_folder_of_the_user_and_the_temporary_one_are_no_project() {
    let p = pc();
    let home = p.e.tmp.path().to_path_buf();
    for (n, d) in [(1, home.clone()), (2, home), (3, p.dir("temp/x")), (4, p.dir("temp/x"))] {
        p.claude(n, &d, "cli", "x", 1);
    }
    let mut v = view(p, json!([]));
    assert_eq!(v.look(), Vec::<String>::new());
}

#[test]
fn an_open_mission_of_the_project_takes_the_place() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    v.look();
    let team = v.team();
    v.c.follow_team(&team).unwrap();
    let doc = d.join("AI-Coordination").join("ATL-1").join("TASKS.md");
    let text = |state: &str| format!("# ATL-1\n<!-- mission id=\"ATL-1\" status=\"{state}\" owner=\"claude\" title=\"Import\" updated=\"2026-12-26T10:00+01:00\" -->\n\n| Lot | Responsable | État |\n|---|---|---|\n| One | Claude | {} |\n", if state == "done" { "fait" } else { "en cours" });
    put(&doc, &text("in_progress"), 0);
    v.w.last_docs = 0;
    assert_eq!(v.look(), Vec::<String>::new());
    assert_eq!(v.c.0.st().body.folders.len(), 1);
    fs::remove_dir_all(d.join("AI-Coordination")).unwrap();
    v.restart();
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"], "the choice was kept meanwhile");
}

// ---------------------------------------------------------------- when it reads

#[test]
fn nothing_is_read_behind_a_closed_page() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.c.0.st().open_until = 0;
    assert_eq!(v.look(), Vec::<String>::new());
    assert_eq!(v.w.teams.reads, 0);
    v.c.0.st().open_until = i64::MAX;
    let said = v.look();
    assert!(v.w.teams.reads > 0 && said.len() == 1);
    v.c.0.st().open_until = 0;
    v.p.add(1, &d, &format!("{}\n", next()));
    let before = v.w.teams.reads;
    assert_eq!((v.look(), v.w.teams.reads), (said, before), "the last list stays for the next time");
}

#[test]
fn only_what_changed_is_read_again_and_not_too_often() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    let before = v.w.teams.reads;
    assert!(v.look()[0].contains("1/4"));
    assert_eq!(v.w.teams.reads, before, "nothing moved");
    v.p.add(1, &d, &format!("{}\n", next()));
    assert!(v.after(1_999)[0].contains("1/4"));
    assert_eq!(v.w.teams.reads, before, "too soon");
    assert!(v.after(1)[0].contains("2/4"));
    assert_eq!(v.w.teams.reads, before + 2, "its ends, then its new lines");
}

#[test]
fn what_the_claude_app_keeps_is_read_once_for_all_those_that_need_it() {
    let p = pc();
    let (d, other) = (p.dir("Work/Atlas"), p.dir("Work/Other"));
    // They are kept for one folder, and name another one only.
    let head = json!({ "cwd": other.to_string_lossy(), "entrypoint": "cli" }).to_string();
    (1..7).for_each(|n| p.claude_raw(n, &d.to_string_lossy(), &head, "", 1));
    p.card(7, &d, "Shown", 0, 1, false);
    let app = p.src.app[0].clone();
    let mut v = view(p, json!([]));
    v.look();
    assert_eq!(APP_READS.lock().unwrap().iter().filter(|r| **r == app).count(), 1);
}

#[test]
fn a_date_that_moves_is_no_news() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    v.look();
    let before = v.c.0.st().revision;
    v.p.card(2, &d, "02 · Window", 1, 0, false);
    v.p.add(2, &d, "{}\n");
    v.look();
    assert_eq!(v.c.0.st().revision, before);
    v.p.add(1, &d, &format!("{}\n", next()));
    v.look();
    assert_eq!(v.c.0.st().revision, before + 1);
}

// ---------------------------------------------------------------- what the user chooses

#[test]
fn a_followed_team_is_kept_with_its_names_and_nothing_else() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Atlas App", &d, false)]));
    v.look();
    let before = [&v.p.src.claude, &v.p.src.app[0], &d].map(|d| everything(d));
    let team = v.team();
    assert!(!v.file().exists(), "nothing is written before a click");
    let s = v.c.follow_team(&team).unwrap();
    assert!(s.body.teams[0].followed, "at once");
    let window = v.key("02 · Window");
    let s = v.c.name_teammate(&team, &window, "  The\nscreen ").unwrap();
    assert_eq!(s.body.teams[0].agents[1].name.as_deref(), Some("The screen"));
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, The screen"]);
    v.restart();
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, The screen"]);
    let kept = fs::read_to_string(v.file()).unwrap();
    for word in ["Atlas", "Work", "Orchestrator", "Engine", "local_", SAID, &uid(1)[..8], &uid(2)] {
        assert!(!kept.contains(word), "{word}");
    }
    assert_eq!([&v.p.src.claude, &v.p.src.app[0], &d].map(|d| everything(d)), before, "nothing was written there");
    // An empty name gives the first one back.
    let s = v.c.name_teammate(&team, &window, " ").unwrap();
    assert_eq!(s.body.teams[0].agents[1].name.as_deref(), Some("02 · Window"));
    let s = v.c.leave_team(&team).unwrap();
    assert!(!s.body.teams[0].followed);
    assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
    assert_eq!(v.c.leave_team(&team).unwrap_err(), "gone");
    assert!(load(&v.file()).teams.is_empty());
}

#[test]
fn a_followed_team_outlives_its_lead_and_a_day_of_rest() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    let team = v.team();
    v.c.follow_team(&team).unwrap();
    v.p.card(1, &d, "Orchestrator", 0, 0, true);
    assert_eq!(v.look(), ["*Family 01 · Engine 2/2: 02 · Window"]);
    for (n, name) in [(2, "02 · Window"), (3, "01 · Engine")] {
        v.p.card(n, &d, name, 1, 3 * 24 * 60, false);
        v.p.log(n, &d, &[list("xx")], 3 * 24 * 60);
    }
    v.restart();
    assert_eq!(v.look(), ["*Family 01 · Engine 2/2: 02 · Window 2/2"]);
    v.c.leave_team(&team).unwrap();
    assert_eq!(v.look(), Vec::<String>::new(), "not followed, it is over");
}

#[test]
fn one_that_is_not_wanted_is_not_offered_again() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([]));
    v.look();
    let team = v.team();
    assert!(v.c.ignore_team(&team).unwrap().body.teams.is_empty());
    assert_eq!(v.look(), Vec::<String>::new());
    v.p.card(4, &d, "One more", 1, 0, false);
    v.p.log(4, &d, &[], 0);
    v.restart();
    assert_eq!(v.look(), Vec::<String>::new(), "with one more in it, it is the same");
    assert_eq!(v.c.follow_team(&team).unwrap_err(), "gone");
}

#[test]
fn one_that_is_not_wanted_says_nothing_of_the_next_ones() {
    let p = pc();
    let d = p.dir("Work/Atlas");
    for (n, name) in [(1, "Morning"), (2, "Beside it")] {
        p.card(n, &d, name, 0, 9 - i64::from(n), false);
        p.log(n, &d, &[], 9 - u64::from(n));
    }
    let mut v = view(p, json!([]));
    let ignore = |v: &mut View, size: usize| {
        v.look();
        assert_eq!(v.teams().iter().map(|t| 1 + t.agents.len()).collect::<Vec<_>>(), [size]);
        v.c.ignore_team(&v.team()).unwrap();
        v.look();
        assert!(v.teams().is_empty());
    };
    ignore(&mut v, 2);
    // Somebody new beside them: it is another team.
    v.p.card(3, &d, "At noon", 0, 1, false);
    v.p.log(3, &d, &[], 1);
    ignore(&mut v, 3);
    // Two of them are left: nobody is new.
    v.p.card(3, &d, "At noon", 0, 1, true);
    v.look();
    assert!(v.teams().is_empty());
    // One of them starts others.
    for n in [4, 5] {
        v.p.card(n, &d, "In the afternoon", 1, 0, false);
        v.p.log(n, &d, &[], 0);
    }
    assert_eq!(v.look(), ["Family Morning: In the afternoon, In the afternoon"]);
}

#[test]
fn who_is_in_it_and_who_leads_is_up_to_the_user() {
    let p = pc();
    let d = p.family();
    p.claude(4, &d, "cli", "By hand", 2);
    let mut v = view(p, json!([]));
    v.look();
    assert_eq!(v.others(), ["By hand"]);
    let (team, hand, lead, engine) = (v.team(), v.key("By hand"), v.key("Orchestrator"), v.key("01 · Engine"));
    for refused in [v.c.add_teammate(&team, &hand), v.c.drop_teammate(&team, &engine), v.c.lead_team(&team, &engine), v.c.name_teammate(&team, &engine, "x")] {
        assert_eq!(refused.unwrap_err(), "gone", "only for a team that is followed");
    }
    v.c.follow_team(&team).unwrap();
    let s = v.c.add_teammate(&team, &hand).unwrap();
    assert!(s.body.teams[0].others.is_empty() && s.body.teams[0].agents.len() == 3);
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window, By hand"]);
    assert_eq!(v.c.drop_teammate(&team, &lead).unwrap_err(), "refused");
    let s = v.c.lead_team(&team, &engine).unwrap();
    assert_eq!((s.body.teams[0].lead.name.as_deref(), s.body.teams[0].title.as_deref()), (Some("01 · Engine"), Some("01 · Engine")));
    v.c.drop_teammate(&team, &lead).unwrap();
    v.restart();
    assert_eq!(v.look(), ["*Family 01 · Engine 2/2: 02 · Window, By hand"]);
    assert_eq!(v.others(), ["Orchestrator"]);
    v.c.add_teammate(&team, &lead).unwrap();
    assert_eq!(v.look(), ["*Family 01 · Engine 2/2: 02 · Window, By hand, Orchestrator 1/4"]);
    for (t, m) in [(&*team, "0000000000000000"), ("nothing", &*engine), ("", "")] {
        assert_eq!(v.c.add_teammate(t, m).unwrap_err(), "gone");
        assert_eq!(v.c.drop_teammate(t, m).unwrap_err(), "gone");
        assert_eq!(v.c.lead_team(t, m).unwrap_err(), "gone", "{t} {m}");
        assert_eq!(v.c.name_teammate(t, m, "x").unwrap_err(), "gone");
    }
}

#[test]
fn a_choice_made_during_a_round_is_not_lost() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    v.look();
    let team = v.team();
    // The round has read the choices; the click comes before it gives its list.
    let settings = v.c.0.st().settings.clone();
    let body = v.c.0.st().body.clone();
    v.w.look_for_teams(v.now + 60_000, &settings, &[]);
    v.c.follow_team(&team).unwrap();
    v.w.publish(0, body, None, false);
    assert!(v.teams()[0].followed);
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
}

#[test]
fn a_damaged_file_is_no_choice_at_all() {
    let p = pc();
    p.family();
    let mut v = view(p, json!([]));
    let key = "aaaaaaaabbbbbbbb";
    for text in ["{ not json", "[]", "{\"teams\":7}", "", "{\"teams\":[{\"key\":\"../x\",\"followed\":true}]}"] {
        put(&v.file(), text, 0);
        v.restart();
        assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"], "{text}");
        let team = v.team();
        v.c.follow_team(&team).unwrap();
        assert_eq!(load(&v.file()).teams.len(), 1, "{text}");
    }
    let row = |more: Value| {
        let mut r = json!({ "key": key, "how": "family", "followed": true, "lead": key });
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        r
    };
    let many = json!({ "teams": vec![row(json!({ "members": vec![key; 500], "added": ["C:\\x"], "names": { key: "n".repeat(900), "x": "y" } })); 90] });
    put(&v.file(), &many.to_string(), 0);
    let kept = load(&v.file());
    assert_eq!((kept.teams.len(), kept.teams[0].members.len(), kept.teams[0].added.len(), kept.teams[0].names.len()), (40, 60, 0, 1));
    assert_eq!(kept.teams[0].names[key].chars().count(), 40);
}

// ---------------------------------------------------------------- its folder, in the projects of the settings

/// A file of this app that cannot be written: a folder has the name of the one it is written in first.
fn hold(file: &Path) -> PathBuf {
    let at = file.with_extension("json.tmp");
    fs::create_dir_all(&at).unwrap();
    at
}

#[test]
fn following_a_team_adds_its_folder_to_the_projects() {
    let p = pc();
    let (d, other, beta) = (p.family(), p.dir("Else/Atlas"), p.dir("Work/Beta"));
    mission(&beta, "BET-1", "in_progress", &["Claude"]);
    // Another one of the same folder, which nobody follows, and a project that has its label already.
    p.card(7, &d, "By hand", 0, 2, false);
    p.card(8, &d, "Started by it", 7, 1, false);
    p.log(7, &d, &[], 2);
    p.log(8, &d, &[], 1);
    let mut v = view(p, json!([cfg("Atlas", &other, false), cfg("Beta", &beta, false)]));
    assert_eq!(v.look().len(), 2);
    let team = v.teams().into_iter().find(|t| t.lead.name.as_deref() == Some("Orchestrator")).unwrap();
    assert_eq!((team.project.as_deref(), team.folder.as_deref()), (None, Some(&*d.to_string_lossy())));
    let s = v.c.follow_team(&team.key).unwrap();
    let added = &s.config.projects[2];
    assert_eq!((added.id.as_str(), added.label.as_str(), Path::new(&added.path), added.private), ("atlas-2", "Atlas (2)", d.as_path(), false));
    assert!(s.config.projects.len() == 3 && added.prefixes.is_empty(), "no letters are made up");
    // The page does not go blank until the first round with them.
    assert_eq!((s.status, s.problem, s.body.folders.len()), ("ready", None, 1));
    assert!(s.body.teams.len() == 2 && s.body.teams.iter().all(|t| t.project.as_deref() == Some("atlas-2") && t.followed == (t.key == team.key)));
    assert_eq!(load_settings(&v.settings_file()).unwrap(), v.c.0.st().settings, "kept on the disk");
    let now = v.look();
    assert!(now.len() == 2 && now.iter().any(|t| t == "*Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"), "{now:?}");
    v.restart();
    assert_eq!(v.look(), now);
    // The second one of this folder finds it there.
    let second = v.teams().into_iter().find(|t| t.key != team.key).unwrap();
    assert_eq!(second.project_name.as_deref(), Some("Atlas (2)"));
    assert!(v.c.follow_team(&second.key).unwrap().body.teams.iter().all(|t| t.followed));
    assert_eq!(v.projects().len(), 3);
    // What is not followed any more leaves its project there.
    for t in [&team.key, &second.key] {
        v.c.leave_team(t).unwrap();
    }
    v.look();
    assert!(v.teams().iter().all(|t| !t.followed) && v.projects().len() == 3);
    assert_eq!(load_settings(&v.settings_file()).unwrap().projects.len(), 3);
}

#[test]
fn a_team_opened_in_the_folder_of_the_follow_up_gives_the_project_above() {
    let p = pc();
    let (d, inside) = (p.dir("Work/Atlas"), p.dir("Work/Atlas/AI-Coordination"));
    for (n, by) in [(1, 0), (2, 1)] {
        p.card(n, &inside, "Here", by, 1, false);
        p.log(n, &inside, &[], 1);
    }
    let mut v = view(p, json!([]));
    v.look();
    v.c.follow_team(&v.team()).unwrap();
    assert_eq!(v.projects(), [("atlas".to_string(), "Atlas".to_string(), d)]);
}

/// Who leads each team, and its project.
fn whose(v: &View) -> Vec<(String, String)> {
    let mut all: Vec<_> = v.teams().iter().map(|t| (t.lead.name.clone().unwrap_or_default(), t.project.clone().unwrap_or_default())).collect();
    all.sort();
    all
}

#[test]
fn a_project_inside_another_one_keeps_what_is_its_own() {
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let mut reads = Vec::new();
    for order in [&["Work", "Atlas"][..], &["Atlas", "Work"], &["Work"]] {
        let p = pc();
        let (work, atlas) = (p.dir("Work"), p.family());
        for (n, by, name) in [(7, 0, "Head of it all"), (8, 7, "Helper")] {
            p.card(n, &work, name, by, 2, false);
            p.log(n, &work, &[], 2);
        }
        let set = order.iter().map(|n| cfg(n, if *n == "Work" { &work } else { &atlas }, false)).collect();
        let mut v = view(p, set);
        v.look();
        reads.push(v.w.teams.reads);
        let both = order.len() == 2;
        assert_eq!(whose(&v), [pair("Head of it all", "work"), pair("Orchestrator", if both { "atlas" } else { "" })], "{order:?}");
        assert!(v.teams().iter().all(|t| t.others.is_empty()), "{order:?}: none of them is offered to the other one");
        if !both {
            continue;
        }
        // The card of one of them leaves the team of the other one where it is.
        mission(&work, "WRK-1", "in_progress", &["Claude"]);
        v.read();
        assert_eq!(whose(&v), [pair("Orchestrator", "atlas")], "{order:?}");
        mission(&atlas, "ATL-1", "in_progress", &["Claude"]);
        v.read();
        assert!(v.teams().is_empty(), "{order:?}");
        let mut cards: Vec<_> = v.c.0.st().body.folders.iter().map(|f| pair(&f.info.id, f.project.as_deref().unwrap_or(""))).collect();
        cards.sort();
        assert_eq!(cards, [pair("ATL-1", "atlas"), pair("WRK-1", "work")], "{order:?}: each one once");
        let lead = |id: &str| v.entry(id).unwrap().talk.and_then(|m| m.name);
        assert_eq!((lead("ATL-1").as_deref(), lead("WRK-1").as_deref()), (Some("Orchestrator"), Some("Head of it all")), "{order:?}");
        let before = v.w.teams.reads;
        v.look();
        assert_eq!(v.w.teams.reads, before, "{order:?}");
    }
    assert!(reads[0] > 0 && reads.iter().all(|n| *n == reads[0]), "no conversation is read twice for it: {reads:?}");
}

#[test]
fn a_team_that_is_not_wanted_adds_nothing() {
    let p = pc();
    p.family();
    let mut v = view(p, json!([]));
    v.look();
    v.c.ignore_team(&v.team()).unwrap();
    assert!(v.projects().is_empty() && !v.settings_file().exists());
    assert_eq!(v.c.0.gen.load(Ordering::SeqCst), v.gen, "and nothing starts afresh");
}

/// What the click finds, and the team that is followed all the same: no project more, and the settings are not written.
fn followed_alone(what: &str, projects: &dyn Fn(&Pc, &Path) -> Value, then: &dyn Fn(&View, &Path)) {
    let p = pc();
    let d = p.family();
    let set = projects(&p, &d);
    let mut v = view(p, set);
    assert_eq!(v.look().len(), 1, "{what}");
    then(&v, &d);
    let before = v.c.0.st().settings.clone();
    let s = v.c.follow_team(&v.team()).unwrap();
    assert!(s.body.teams[0].followed, "{what}");
    assert!(load(&v.file()).teams[0].followed, "{what}");
    assert_eq!(s.config, before, "{what}");
    assert!(!v.settings_file().exists(), "{what}");
    assert_eq!(v.c.0.gen.load(Ordering::SeqCst), v.gen, "{what}: nothing starts afresh");
}

#[test]
fn a_team_is_followed_all_the_same_when_its_folder_cannot_be_added() {
    let none = |_: &Pc, _: &Path| json!([]);
    let nothing = |_: &View, _: &Path| {};
    let up = |d: &Path| d.parent().unwrap().to_path_buf();
    followed_alone("a project already", &|_, d| json!([cfg("Atlas", d, false)]), &nothing);
    let other = |d: &Path| if cfg!(windows) { format!("{}\\", d.to_string_lossy().to_uppercase()).replace('\\', "/") } else { format!("{}/", d.to_string_lossy()) };
    followed_alone("a project, written otherwise", &|_, d| json!([cfg("Atlas", Path::new(&other(d)), false)]), &nothing);
    followed_alone("private", &|_, d| json!([cfg("Atlas", d, true)]), &nothing);
    followed_alone("inside a private one", &|_, d| json!([cfg("Work", &up(d), true)]), &nothing);
    followed_alone("no room left", &|p, _| (1..=20).map(|n| cfg(&format!("P{n}"), &p.dir(&format!("Full/P{n}")), false)).collect(), &nothing);
    // Since the last look.
    followed_alone("gone", &none, &|_, d| fs::remove_dir_all(d).unwrap());
    followed_alone("a link by now", &none, &|v, d| {
        fs::remove_dir_all(d).unwrap();
        crate::live::tests::link_folder(d, &v.p.dir("Elsewhere"));
    });
    let forbid = |v: &View, d: &Path| v.c.0.st().settings.denied.push(d.to_string_lossy().into_owned());
    followed_alone("forbidden", &none, &|v, d| forbid(v, d));
    followed_alone("inside a forbidden one", &none, &|v, d| forbid(v, &up(d)));
    followed_alone("around a forbidden one", &none, &|v, d| forbid(v, &d.join("inside")));
    followed_alone("the central folder", &none, &|v, d| v.c.0.st().settings.root = d.to_string_lossy().into_owned());
    followed_alone("no folder", &none, &|v, _| v.c.0.st().body.teams[0].folder = None);
}

#[test]
fn settings_that_cannot_be_written_leave_nothing_half_done() {
    let p = pc();
    let (d, beta) = (p.family(), p.dir("Work/Beta"));
    let mut v = view(p, json!([cfg("Beta", &beta, false)]));
    let set = v.c.0.st().settings.clone();
    v.c.save(&set).unwrap();
    v.look();
    let (team, first) = (v.team(), fs::read_to_string(v.settings_file()).unwrap());
    let as_before = |v: &mut View, what: &str| {
        assert!(!v.teams()[0].followed && v.projects().len() == 1, "{what}");
        assert_eq!(fs::read_to_string(v.settings_file()).unwrap(), first, "{what}");
        assert!(load(&v.file()).teams.is_empty() && v.c.0.teams().teams.is_empty(), "{what}");
        assert_eq!(v.look(), ["Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"], "{what}");
    };
    for (what, file) in [("the settings", v.settings_file()), ("the choice", v.file())] {
        let held = hold(&file);
        assert_eq!(v.c.follow_team(&team).unwrap_err(), "not_saved", "{what}");
        fs::remove_dir(held).unwrap();
        as_before(&mut v, what);
    }
    // Changed by hand, and not to be read any more: it is not written over.
    put(&v.settings_file(), "{ not json", 0);
    v.c.0.st().invalid = true;
    assert_eq!(v.c.follow_team(&team).unwrap_err(), "not_saved");
    assert_eq!(fs::read_to_string(v.settings_file()).unwrap(), "{ not json");
    assert!(!v.teams()[0].followed && !v.file().exists());
    // Nothing to add: the settings are not needed.
    v.c.0.st().settings.projects[0].path = d.to_string_lossy().into_owned();
    assert!(v.c.follow_team(&team).unwrap().body.teams[0].followed);
}

/// The file the prompt « one bar for the whole mission » asks for (`ui/coordination/team-prompts.js`), with one more row.
fn a_bar_for_the_whole_mission(projects: &dyn Fn(&Pc) -> Value) {
    let p = pc();
    let d = p.family();
    let set = projects(&p);
    let mut v = view(p, set);
    v.look();
    v.c.follow_team(&v.team()).unwrap();
    assert_eq!(v.projects().last(), Some(&("atlas".to_string(), "Atlas".to_string(), d.clone())));
    assert_eq!(v.look(), ["*Family Orchestrator 1/4: 01 · Engine 2/2, 02 · Window"]);
    let file = Path::new(v.teams()[0].folder.as_deref().unwrap()).join("AI-Coordination").join("Atlas-01").join("TASKS.md");
    assert!(file.starts_with(&d));
    let text = |state: &str| format!("<!-- mission id=\"Atlas-01\" project=\"Atlas\" status=\"in_progress\" owner=\"Claude\" title=\"One bar\" updated=\"2027-01-02T10:00:00+01:00\" -->\n| Lot | Responsable | Résultat attendu | Dépend de | État |\n| --- | --- | --- | --- | --- |\n| 1 | Claude (Pilote) | Premier lot | - | {state} |\n| 2 | Claude (Suite) | Second lot | 1 | En cours |\n");
    let bar = |v: &View| {
        let st = v.c.0.st();
        assert_eq!(st.body.folders.iter().map(|f| (f.info.id.as_str(), f.project.as_deref())).collect::<Vec<_>>(), [("Atlas-01", Some("atlas"))]);
        st.body.folders[0].info.progress.as_ref().unwrap().percent
    };
    put(&file, &text("En cours"), 0);
    v.read();
    assert!(v.teams().is_empty(), "its card takes the place of the one of the team");
    assert_eq!(bar(&v), 0);
    put(&file, &text("Validée"), 0);
    v.read();
    assert_eq!(bar(&v), 50);
    assert!(v.behind("Atlas-01").starts_with("Orchestrator | "), "and it opens the same conversation: {}", v.behind("Atlas-01"));
}

#[test]
fn the_file_its_ai_is_asked_for_takes_the_place_of_the_team() {
    a_bar_for_the_whole_mission(&|_| json!([]));
}

#[test]
fn the_same_for_a_folder_inside_a_project() {
    a_bar_for_the_whole_mission(&|p| json!([cfg("Work", &p.dir("Work"), false)]));
}

#[test]
fn there_is_room_for_forty() {
    let row = |n: usize, followed: bool| Row { key: format!("{n:016x}"), followed, since_ms: n as i64, ..Row::default() };
    let mut rows: Vec<Row> = (1..=40).map(|n| row(n, n != 30)).collect();
    make_room(&mut rows, &[]).unwrap();
    assert!(rows.len() == 39 && rows.iter().all(|r| r.followed), "the one that is not wanted goes first");
    make_room(&mut rows, &[]).unwrap();
    assert_eq!(rows.len(), 39);
    rows.push(row(41, true));
    make_room(&mut rows, &[]).unwrap();
    assert_eq!(rows[0].since_ms, 2, "then the oldest that is not there any more");
    // All of them are there.
    let p = pc();
    p.family();
    let mut v = view(p, json!([]));
    v.look();
    let one = v.teams().remove(0);
    let shown: Vec<LiveTeam> = (1..=40).map(|n| LiveTeam { key: format!("{n:016x}"), ..one.clone() }).collect();
    let mut rows: Vec<Row> = (1..=40).map(|n| row(n, true)).collect();
    assert_eq!(make_room(&mut rows, &shown), Err("full"));
    assert_eq!(rows.len(), 40);
}

// ---------------------------------------------------------------- the conversation behind a card

/// A mission written in the project of this folder, with a row of its table for each one of its team.
fn mission(dir: &Path, id: &str, status: &str, team: &[&str]) {
    let state = if status == "completed" { "Terminée" } else { "En cours" };
    let rows: String = team.iter().map(|t| format!("| Part | {t} | {state} |\n")).collect();
    put(
        &dir.join("AI-Coordination").join(id).join("TASKS.md"),
        &format!("# {id}\n<!-- mission id=\"{id}\" status=\"{status}\" owner=\"claude\" title=\"Import\" updated=\"2026-12-26T10:00+01:00\" -->\n\n| Lot | Responsable | État |\n|---|---|---|\n{rows}"), 0,
    );
}
fn plain(m: &LiveMember) -> String {
    format!("{}{}", m.name.as_deref().unwrap_or("-"), if m.archived { " (archived)" } else { "" })
}
impl View {
    /// The next round, which reads the documents too.
    fn read(&mut self) {
        self.w.last_docs = 0;
        self.look();
    }
    fn entry(&self, id: &str) -> Option<CardTalk> {
        let st = self.c.0.st();
        let key = st.body.folders.iter().find(|f| f.info.id == id).map(|f| format!("f:{}", f.key)).unwrap_or_else(|| panic!("no card {id}"));
        st.body.talks.iter().find(|t| t.card == key).cloned()
    }
    /// `Lead | Dev, Tests`: the one to open, then the others by name. A star for the one the user picked.
    fn behind(&self, id: &str) -> String {
        let Some(t) = self.entry(id) else { return "nothing".into() };
        let mut others: Vec<String> = t.others.iter().map(plain).collect();
        others.sort();
        format!("{}{} | {}", if t.chosen { "*" } else { "" }, t.talk.as_ref().map_or("?".into(), plain), others.join(", "))
    }
    /// Picks the one with this name for this card.
    fn choose(&self, id: &str, name: Option<&str>) -> Result<(), String> {
        let t = self.entry(id).unwrap();
        let key = name.map(|n| t.talk.iter().chain(&t.others).find(|m| m.name.as_deref() == Some(n)).unwrap_or_else(|| panic!("no {n}")).key.clone());
        self.c.choose_talk(&t.card, key.as_deref()).map(drop)
    }
}
const SHOWN: Result<Opened, &str> = Ok(Opened { filled: false, archived: false });

#[test]
fn the_card_of_a_project_has_the_conversation_that_leads_it() {
    let p = pc();
    let d = p.family();
    let other = p.dir("Work/Other");
    p.claude(8, &other, "cli", "Elsewhere", 2);
    let mut v = view(p, json!([cfg("Atlas App", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    v.read();
    assert!(v.teams().is_empty(), "its card stands for it");
    assert_eq!(v.behind("ATL-1"), "Orchestrator | 01 · Engine, 02 · Window, Elsewhere");
    let t = v.entry("ATL-1").unwrap();
    assert!(t.likely && !t.chosen && t.others[2].name.as_deref() == Some("Elsewhere"), "what has nothing in common comes last");
    let st = v.c.0.st();
    let json = serde_json::to_value(v.c.0.snapshot(&st, v.now)).unwrap();
    let keys = |v: &Value| {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort_unstable();
        k.join(" ")
    };
    assert_eq!(keys(&json["talks"][0]), "card chosen likely others talk");
    assert_eq!(keys(&json["talks"][0]["talk"]), "ai done key lastMs name state sub total");
    let all = json.to_string();
    for word in [SAID, "local_1", &uid(1), &uid(8), "goals"] {
        assert!(!all.contains(word), "{word}");
    }
}

#[test]
fn the_jobs_of_the_card_tell_which_team_it_is() {
    let p = pc();
    let (d, far) = (p.dir("Work/Atlas"), p.dir("Work/Kept elsewhere"));
    for (n, title, by) in [(1, "Orchestrator", 0), (2, "01 · Engine", 1), (3, "02 · Window", 1), (4, "03 · Tests", 1), (5, "Lead of the site", 0), (6, "Engine", 5)] {
        p.card(n, &far, title, by, 2, false);
        p.log(n, &far, &[], 2);
    }
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude (Engine)", "Claude (Window)", "Claude (Tests)"]);
    mission(&d, "ATL-2", "in_progress", &["Claude (Engine)", "Claude (Sound)", "Claude (Words)"]);
    v.read();
    assert!(v.behind("ATL-1").starts_with("Orchestrator | "), "{}", v.behind("ATL-1"));
    assert!(v.behind("ATL-2").starts_with("? | "), "one job in common is not enough: {}", v.behind("ATL-2"));
    let t = v.entry("ATL-2").unwrap();
    assert!(t.likely && t.others.iter().take(2).all(|m| ["Orchestrator", "Lead of the site"].contains(&m.name.as_deref().unwrap())), "those who lead come first");
}

#[test]
fn without_a_lead_it_is_the_only_one_or_a_choice() {
    let p = pc();
    let (one, two, none) = (p.dir("Work/One"), p.dir("Work/Two"), p.dir("Work/None"));
    p.claude(1, &one, "cli", "Alone here", 2);
    p.claude(2, &two, "cli", "First", 2);
    p.codex(3, &two, "Codex Desktop", "\"vscode\"", 3);
    let mut v = view(p, json!([cfg("One", &one, false), cfg("Two", &two, false), cfg("None", &none, false)]));
    for (d, id) in [(&one, "ONE-1"), (&two, "TWO-1"), (&none, "NON-1")] {
        mission(d, id, "in_progress", &["Claude"]);
    }
    v.read();
    assert_eq!(v.behind("ONE-1"), "Alone here | -, First");
    assert!(!v.entry("ONE-1").unwrap().likely);
    assert_eq!(v.behind("TWO-1"), "? | -, Alone here, First");
    let t = v.entry("TWO-1").unwrap();
    assert!(t.likely && t.others[2].name.as_deref() == Some("Alone here"));
    assert_eq!((v.behind("NON-1").as_str(), v.entry("NON-1").unwrap().likely), ("? | -, Alone here, First", false), "nothing in common with any of them");
}

#[test]
fn nobody_at_work_is_an_entry_with_no_one_in_it() {
    let p = pc();
    let d = p.dir("Work/Atlas");
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    mission(&d, "ATL-2", "cancelled", &["Claude"]);
    v.read();
    assert_eq!((v.behind("ATL-1").as_str(), v.behind("ATL-2").as_str()), ("? | ", "nothing"));
}

#[test]
fn a_conversation_of_the_page_is_opened_in_its_app() {
    let p = pc();
    let (d, solo) = (p.family(), p.dir("Work/Solo"));
    p.claude(4, &d, "cli", "In a terminal", 2);
    p.codex(6, &d, "Codex Desktop", "\"vscode\"", 3);
    p.card(7, &solo, "With an agent", 0, 1, false);
    p.log(7, &solo, &[], 1);
    p.agent(7, &solo, "a", "Reads", false, &[], 0);
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("ATL-1"), "Orchestrator | -, 01 · Engine, 02 · Window, In a terminal, With an agent");
    let t = v.entry("ATL-1").unwrap();
    let key = |name: Option<&str>| t.talk.iter().chain(&t.others).find(|m| m.name.as_deref() == name).unwrap().key.clone();
    let w = door();
    for name in [Some("Orchestrator"), Some("In a terminal"), None] {
        assert_eq!(v.c.open_talk(&w, &key(name)), SHOWN, "{name:?}");
    }
    let resume = format!("resume {} in {}", uid(4), d.to_string_lossy());
    assert_eq!(w.did.take(), ["claude://claude.ai/epitaxy/local_1".to_string(), resume, format!("codex://threads/{}", uid(6))]);
    // An agent is inside a conversation: that one opens.
    let team = &v.teams()[0];
    assert!(team.agents[0].sub);
    assert_eq!(v.c.open_talk(&w, &team.agents[0].key), SHOWN);
    assert_eq!(w.did.take(), ["claude://claude.ai/epitaxy/local_7"]);
    // Nothing is opened for a key that was never shown, nor for what would be an identifier, a link or a path.
    for key in ["0000000000000000", &uid(1), "claude://code/new", "..", ""] {
        assert_eq!(v.c.open_talk(&w, key), Err("gone"), "{key}");
    }
    assert_eq!(v.c.open_talk(&FakeDoor { apps: vec!["claude"], ..door() }, &key(None)), Err("no_app"));
    assert_eq!(v.c.open_talk(&FakeDoor { resumes: false, ..door() }, &key(Some("In a terminal"))), Err("not_in_app"));
    assert_eq!(v.c.open_talk(&FakeDoor { longest: 0, ..door() }, &key(Some("Orchestrator"))), Err("failed"));
    // Its file is gone, or its folder is forbidden since the page was drawn.
    fs::remove_file(v.p.path(4, &d)).unwrap();
    assert_eq!(v.c.open_talk(&w, &key(Some("In a terminal"))), Err("gone"));
    v.c.0.st().settings.denied.push(d.to_string_lossy().into_owned());
    assert_eq!(v.c.open_talk(&w, &key(Some("Orchestrator"))), Err("gone"));
    assert!(w.did.take().is_empty());
}

#[test]
fn an_archived_one_is_shown_for_its_tile_only_and_says_so() {
    let p = pc();
    let d = p.dir("Work/Atlas");
    p.card(1, &d, "Put away", 0, 9 * 24 * 60, true);
    p.log(1, &d, &[], 9 * 24 * 60);
    p.card(2, &d, "In use", 0, 1, false);
    p.log(2, &d, &[], 1);
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("ATL-1"), "In use | ");
    let tile = Made { key: "aaaaaaaabbbbbbbb".into(), id: "ATL-1".into(), folder: d.to_string_lossy().into_owned(), draft: json!({ "talk": { "ai": "Claude", "id": uid(1) } }), ..Made::default() };
    v.c.0.made().list.push(tile);
    v.read();
    v.look();
    assert_eq!(v.behind("ATL-1"), "Put away (archived) | In use");
    let t = v.entry("ATL-1").unwrap();
    assert_eq!(serde_json::to_value(&t).unwrap()["talk"]["archived"], true);
    let w = door();
    assert_eq!(v.c.open_talk(&w, &t.talk.unwrap().key), Ok(Opened { filled: false, archived: true }));
    assert_eq!(w.did.take(), ["claude://claude.ai/epitaxy/local_1"]);
}

#[test]
fn the_one_the_user_picks_stays_for_the_next_numbers_too() {
    let p = pc();
    let d = p.family();
    let other = p.dir("Work/Other");
    p.claude(9, &other, "cli", "Over there", 2);
    let mut v = view(p, json!([cfg("Atlas", &d, false), cfg("Other", &other, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    mission(&other, "ATL-7", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.c.choose_talk("f:0123456789abcdef", None).map(drop), Err("gone".into()));
    assert_eq!(v.c.choose_talk(&v.entry("ATL-1").unwrap().card, Some("0123456789abcdef")).map(drop), Err("gone".into()));
    assert!(!v.file().exists(), "nothing was chosen");
    v.choose("ATL-1", Some("02 · Window")).unwrap();
    let want = "*02 · Window | 01 · Engine, Orchestrator, Over there";
    assert_eq!(v.behind("ATL-1"), want, "at once");
    v.read();
    assert_eq!(v.behind("ATL-1"), want);
    assert!(v.behind("ATL-7").starts_with("Over there | "), "another project with the same letters");
    let kept = fs::read_to_string(v.file()).unwrap();
    for word in ["ATL", "Atlas", "atlas", "Window", "Work", "local_", &uid(2)] {
        assert!(!kept.contains(word), "{word}");
    }
    // The next mission, once the app was closed and opened again.
    v.restart();
    mission(&d, "ATL-1", "completed", &["Claude"]);
    mission(&d, "ATL-2", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("ATL-2"), want);
    // Another one for this card, then none: the app looks for it by itself again.
    v.choose("ATL-2", Some("01 · Engine")).unwrap();
    assert!(v.behind("ATL-2").starts_with("*01 · Engine | "));
    assert_eq!(load(&v.file()).talks.len(), 2);
    v.choose("ATL-2", None).unwrap();
    assert_eq!(v.behind("ATL-2"), "Orchestrator | 01 · Engine, 02 · Window, Over there");
    assert!(load(&v.file()).talks.is_empty());
    v.restart();
    v.read();
    assert!(v.behind("ATL-2").starts_with("Orchestrator | "));
}

#[test]
fn a_pick_goes_to_no_other_team_and_to_no_project_nobody_knows() {
    let p = pc();
    let d = p.family();
    let head = |id: &str, project: &str| format!("<!-- mission id=\"{id}\"{project} status=\"in_progress\" owner=\"claude\" title=\"Import\" updated=\"2026-12-26T10:00+01:00\" -->\n");
    let root = [("HUB-1", " project=\"North\""), ("HUB-2", " project=\"South\""), ("HUB-3", " project=\"north\""), ("KIT-1", ""), ("KIT-2", "")];
    put(&p.e.root.join("TASKS.md"), &format!("# Work\n\n{}", root.iter().map(|(id, p)| head(id, p)).collect::<String>()), 0);
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    mission(&d, "ATL-3", "in_progress", &["Claude", "Codex"]);
    v.read();
    let both = |v: &View| (v.behind("ATL-1").split(" | ").next().unwrap().to_string(), v.behind("ATL-3").split(" | ").next().unwrap().to_string());
    v.choose("ATL-1", Some("02 · Window")).unwrap();
    assert_eq!(both(&v), ("*02 · Window".into(), "Orchestrator".into()));
    // What is undone for one team stays for the other one.
    v.choose("ATL-3", Some("01 · Engine")).unwrap();
    v.choose("ATL-3", None).unwrap();
    assert_eq!(both(&v), ("*02 · Window".into(), "Orchestrator".into()));
    v.read();
    assert_eq!(both(&v), ("*02 · Window".into(), "Orchestrator".into()));
    let of = |v: &View, id: &str| v.c.0.st().body.talks.iter().find(|t| t.card == format!("m:{id}")).unwrap_or_else(|| panic!("no {id}")).clone();
    for id in ["HUB-1", "KIT-1"] {
        let t = of(&v, id);
        let lead = t.talk.iter().chain(&t.others).find(|m| m.name.as_deref() == Some("Orchestrator")).unwrap().key.clone();
        v.c.choose_talk(&t.card, Some(&lead)).unwrap();
    }
    assert_eq!(root.map(|(id, _)| of(&v, id).chosen), [true, false, true, true, false]);
}

#[test]
fn a_name_is_not_enough_for_one_that_leads_in_another_project() {
    for known in [true, false] {
        let p = pc();
        let (site, other) = (p.dir("Work/Site"), p.dir("Work/Other"));
        for (n, name, by) in [(1, "Lead · the site again", 0), (2, "Words", 1), (3, "Pictures", 1)] {
            p.card(n, &other, name, by, 2, false);
            p.log(n, &other, &[], 2);
        }
        let mut projects = vec![cfg("Site", &site, false)];
        projects.extend(known.then(|| cfg("Other", &other, false)));
        let mut v = view(p, json!(projects));
        mission(&site, "SIT-1", "in_progress", &["Claude"]);
        mission(&site, "SIT-5", "in_progress", &["Claude (Words)", "Claude (Pictures)"]);
        v.read();
        assert_eq!(v.behind("SIT-1"), if known { "? | Lead · the site again" } else { "Lead · the site again | " }, "{known}");
        assert!(v.behind("SIT-5").starts_with("Lead · the site again | "), "its jobs are enough: {}", v.behind("SIT-5"));
    }
}

#[test]
fn a_pick_made_during_a_round_is_not_lost() {
    let p = pc();
    let d = p.family();
    let mut v = view(p, json!([cfg("Atlas", &d, false)]));
    mission(&d, "ATL-1", "in_progress", &["Claude"]);
    v.read();
    let body = v.c.0.st().body.clone();
    v.w.teams_gen = v.c.0.teams_gen.load(Ordering::SeqCst);
    v.choose("ATL-1", Some("02 · Window")).unwrap();
    v.w.publish(0, body, None, false);
    assert!(v.behind("ATL-1").starts_with("*02 · Window | "));
    // Not written: nothing changes on the page either.
    fs::create_dir(v.file().with_extension("json.tmp")).unwrap();
    assert_eq!(v.choose("ATL-1", Some("Orchestrator")), Err("not_saved".into()));
    assert!(v.behind("ATL-1").starts_with("*02 · Window | "));
}

#[test]
fn a_team_the_user_follows_says_who_leads_there() {
    let p = pc();
    let d = p.dir("Work/Two");
    p.claude(1, &d, "cli", "First", 2);
    p.claude(2, &d, "cli", "Second", 3);
    let mut v = view(p, json!([cfg("Two", &d, false)]));
    v.look();
    let team = v.team();
    let second = v.key("Second");
    v.c.follow_team(&team).unwrap();
    v.look();
    if v.teams()[0].lead.key != second {
        v.c.lead_team(&team, &second).unwrap();
    }
    mission(&d, "TWO-1", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("TWO-1"), "Second | First");
}

#[test]
fn a_private_card_opens_without_a_name_and_gives_nothing_to_the_others() {
    let p = pc();
    let d = p.family();
    let open = p.dir("Work/Open");
    p.claude(9, &open, "cli", "In the open", 2);
    let mut v = view(p, json!([cfg("Quiet", &d, true), cfg("Open", &open, false)]));
    mission(&d, "QUI-1", "in_progress", &["Claude"]);
    mission(&open, "OPN-1", "in_progress", &["Claude"]);
    v.read();
    assert_eq!(v.behind("OPN-1"), "In the open | ", "what is private is not offered here");
    assert_eq!(v.behind("QUI-1"), "- | -, -, -");
    let json = serde_json::to_string(&v.entry("QUI-1").unwrap()).unwrap();
    for word in ["Quiet", "Atlas", "Orchestrator", "Engine", "Window", "In the open", "Work"] {
        assert!(!json.contains(word), "{word}");
    }
    let w = door();
    assert_eq!(v.c.open_talk(&w, &v.entry("QUI-1").unwrap().talk.unwrap().key), SHOWN);
    assert_eq!(w.did.take(), ["claude://claude.ai/epitaxy/local_1"]);
}

#[test]
fn a_card_of_a_forbidden_folder_has_no_entry() {
    let p = pc();
    let (secret, d) = (denied_dir(&p.e), p.dir("Work/Atlas"));
    p.claude(1, &secret, "cli", "Kept out", 1);
    p.claude(2, &d, "cli", "Shown", 1);
    let head = |id: &str, project: &str| format!("<!-- mission id=\"{id}\" project=\"{project}\" status=\"in_progress\" owner=\"claude\" title=\"Import\" updated=\"2026-12-26T10:00+01:00\" -->\n");
    put(&p.e.root.join("TASKS.md"), &format!("# Work\n\n{}\n{}", head("OPN-1", "atlas"), head("SEC-1", "secret")), 0);
    let mut v = view(p, json!([cfg("Atlas", &d, false), cfg("Secret", &secret, false)]));
    v.read();
    let cards: Vec<String> = v.c.0.st().body.talks.iter().map(|t| t.card.clone()).collect();
    assert_eq!(cards, ["m:OPN-1"]);
    let t = v.c.0.st().body.talks[0].clone();
    assert_eq!((t.talk.as_ref().map(plain).as_deref(), t.others.len()), (Some("Shown"), 0));
}

#[test]
fn a_damaged_file_has_no_pick_either() {
    let p = pc();
    let v = view(p, json!([]));
    let key = "aaaaaaaabbbbbbbb";
    let pick = |card: &str, line: &str, talk: &str| json!({ "card": card, "line": line, "talk": talk });
    let bad = [pick("C:\\x", "", key), pick(key, "../x", key), pick(key, "", "claude://x"), json!({ "card": key }), pick(key, "", key), pick(key, key, key)];
    put(&v.file(), &json!({ "talks": bad }).to_string(), 0);
    assert_eq!(load(&v.file()).talks.len(), 2);
    put(&v.file(), &json!({ "talks": vec![pick(key, key, key); 900] }).to_string(), 0);
    assert_eq!(load(&v.file()).talks.len(), 200);
    put(&v.file(), "{\"talks\":7}", 0);
    assert!(load(&v.file()).talks.is_empty());
}

// ---------------------------------------------------------------- the real files of this PC, on demand

/// `cargo test -p ai-interact -- --ignored --nocapture the_teams_of_this_pc`: times and counts only, never a name. Everything is only read.
#[test]
#[ignore]
fn the_teams_of_this_pc() {
    let p = pc();
    let real = crate::coord::talks::Sources::now(&p.e.live);
    let claude = real.home.as_ref().unwrap().join(".claude").join("projects");
    let mut v = view(p, json!([]));
    *v.c.0.places.lock().unwrap() = Some(crate::coord::talks::Sources { claude, ..real });
    for round in 0..4 {
        let (t, before) = (Instant::now(), v.w.teams.reads);
        let settings = v.c.0.st().settings.clone();
        v.w.look_for_teams(1_000_000 + round * 60_000, &settings, &[]);
        println!("round {round}: {} ms, {} files read", t.elapsed().as_millis(), v.w.teams.reads - before);
    }
    let t = Instant::now();
    let settings = v.c.0.st().settings.clone();
    v.w.look_for_teams(1_000_000 + 3 * 60_000 + 500, &settings, &[]);
    println!("between two readings: {} us", t.elapsed().as_micros());
    for t in &v.w.teams.list {
        let bar = |m: &LiveMember| m.done.zip(m.total).map_or("-".into(), |(d, n)| format!("{d}/{n}"));
        println!("{:?}: {} members, lead {}, others {}, bars {}", t.how, 1 + t.agents.len(), bar(&t.lead), t.others.len(), t.agents.iter().map(bar).collect::<Vec<_>>().join(" "));
    }
}

/// The same with the documents of the settings of this PC: how many cards have their conversation, and how long it takes.
#[test]
#[ignore]
fn the_cards_of_this_pc() {
    let Some(file) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("AI-Interact").join("coordination.json")) else { return };
    let real = load_settings(&file).unwrap();
    let p = pc();
    let places = crate::coord::talks::Sources::now(&p.e.live);
    let claude = places.home.as_ref().unwrap().join(".claude").join("projects");
    let mut v = view(p, json!([]));
    v.c.0.st().settings = Settings { enabled: true, ..real };
    *v.c.0.places.lock().unwrap() = Some(crate::coord::talks::Sources { claude, ..places });
    v.read();
    let settings = v.c.0.st().settings.clone();
    for round in 1..4 {
        let (t, before) = (Instant::now(), v.w.teams.reads);
        v.w.look_for_teams(v.now + round * 60_000, &settings, &[]);
        println!("round {round}: {} ms, {} files read", t.elapsed().as_millis(), v.w.teams.reads - before);
    }
    let talks = &v.w.teams.talks;
    let sure = talks.iter().filter(|t| t.talk.is_some()).count();
    println!("{} missions, {} folders, {} cards not closed: {sure} sure, {} to pick, {} with nobody; {} teams left", v.w.missions.len(), v.w.folders.list.len(), talks.len(), talks.iter().filter(|t| t.talk.is_none() && !t.others.is_empty()).count(), talks.iter().filter(|t| t.talk.is_none() && t.others.is_empty()).count(), v.w.teams.list.len());
    for t in talks {
        let lead = |m: &LiveMember| m.name.as_deref().is_some_and(|n| memcore_core::coord::team::says_lead(n));
        println!("sure {}, says it leads {}, archived {}, likely {}, others {} of which {} say they lead", t.talk.is_some(), t.talk.as_ref().is_some_and(lead), t.talk.as_ref().is_some_and(|m| m.archived), t.likely, t.others.len(), t.others.iter().filter(|m| lead(m)).count());
    }
}
