//! Tests of `coord_talks.rs`: a child of `coord::tests`, for its helpers. Made-up conversations in a temporary folder only, and a door that
//! opens nothing.
use super::*;
use crate::commands::FaceDto;
use crate::coord::talks::{archived_at, at_once, at_work, command_at, ends_well, find_again, open_at, projects_at, resume_command, talks_at, Door, Fence, Line, Opened, Patience, Places, Projects, Sources, Talks};
use crate::live::tests::link_folder;
use memcore_core::faces::project_slug;
use memcore_core::talks::{Ai, Start, Talk};
use std::cell::RefCell;

const SAID: &str = "never leaves this file";

pub(super) fn uid(n: u32) -> String {
    format!("{n:08x}-1111-4222-8333-444455556666")
}
fn soon() -> Instant {
    Instant::now() + Duration::from_secs(60)
}
/// A file of `minutes` ago.
pub(super) fn put(p: &Path, text: &str, minutes: u64) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
    let at = std::time::SystemTime::now() - Duration::from_secs(minutes * 60);
    File::options().write(true).open(p).unwrap().set_modified(at).unwrap();
}

pub(super) struct Pc {
    pub e: Env,
    pub src: Sources,
}
pub(super) fn pc() -> Pc {
    let e = env();
    let at = |n: &str| e.tmp.path().join(n);
    fs::create_dir_all(at("temp")).unwrap();
    let src = Sources { claude: at(".claude").join("projects"), codex: Some(at(".codex")), app: vec![at("claude-code-sessions")], home: Some(e.tmp.path().to_path_buf()), temp: at("temp"), busy: HashSet::new() };
    Pc { e, src }
}
impl Pc {
    pub fn dir(&self, name: &str) -> PathBuf {
        let d = name.split('/').fold(self.e.tmp.path().to_path_buf(), |d, n| d.join(n));
        fs::create_dir_all(&d).unwrap();
        d
    }
    pub fn claude_raw(&self, n: u32, dir: &str, head: &str, tail: &str, minutes: u64) {
        let text = format!("{{\"type\":\"queue-operation\"}}\n{head}\n{{\"type\":\"user\",\"message\":\"{SAID}\"}}\n{tail}\n");
        put(&self.src.claude.join(project_slug(dir)).join(format!("{}.jsonl", uid(n))), &text, minutes);
    }
    pub fn claude(&self, n: u32, dir: &Path, entry: &str, title: &str, minutes: u64) {
        let (dir, json) = (dir.to_string_lossy(), serde_json::to_string(&dir.to_string_lossy()).unwrap());
        let tail = if title.is_empty() { String::new() } else { format!("{{\"type\":\"ai-title\",\"aiTitle\":\"{title}\"}}") };
        self.claude_raw(n, &dir, &format!("{{\"cwd\":{json},\"entrypoint\":\"{entry}\"}}"), &tail, minutes);
    }
    pub fn codex(&self, n: u32, dir: &Path, by: &str, source: &str, minutes: u64) {
        let json = serde_json::to_string(&dir.to_string_lossy()).unwrap();
        let head = format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{}\",\"cwd\":{json},\"originator\":\"{by}\",\"source\":{source},\"base_instructions\":\"{}\"}}}}\n{SAID}\n", uid(n), "x".repeat(70_000));
        put(&self.src.codex.as_ref().unwrap().join("sessions").join("2026").join("12").join("31").join(format!("rollout-{}.jsonl", uid(n))), &head, minutes);
    }
    pub fn app(&self, name: &str, text: &str) {
        put(&self.src.app[0].join("acc").join("org").join(name), text, 0);
    }
    /// A coordinator with the forbidden folder of the tests, and these projects.
    pub fn coord(&self, projects: Value) -> Coord {
        let mut s = settings(&self.e);
        s["projects"] = projects;
        coord(&self.e, s)
    }
    fn fence(&self, c: &Coord, typed: &[String]) -> Fence {
        let s = c.0.st().settings.clone();
        c.fence(&s, typed)
    }
    fn projects(&self, projects: Value) -> Projects {
        let c = self.coord(projects);
        let set = c.0.st().settings.projects.clone();
        projects_at(&self.fence(&c, &[]), &set, &self.src, soon())
    }
    fn talks(&self, dir: &Path) -> Talks {
        talks_at(&self.fence(&self.coord(serde_json::json!([])), &[]), &self.src, &dir.to_string_lossy(), soon()).unwrap()
    }
}
pub(super) fn cfg(label: &str, path: &Path, private: bool) -> Value {
    serde_json::json!({ "label": label, "path": path.to_string_lossy(), "prefixes": [], "private": private })
}
fn names(p: &Projects) -> Vec<&str> {
    p.projects.iter().map(|x| x.name.as_str()).collect()
}
fn ids(t: &Talks) -> Vec<String> {
    t.talks.iter().map(|x| x.id.clone()).collect()
}

// ---------------------------------------------------------------- the projects

#[test]
fn the_projects_with_conversations_come_first_the_latest_on_top() {
    let p = pc();
    let (a, b, c, d) = (p.dir("Work/Projet été"), p.dir("Work/Beta"), p.dir("Work/Gamma"), p.dir("Work/Quiet"));
    p.claude(1, &a, "claude-desktop", "x", 50);
    p.claude(2, &a, "cli", "x", 40);
    // A worktree that is gone by now still counts for its project.
    p.claude(3, &b.join(".claude").join("worktrees").join("blue"), "cli", "x", 5);
    p.codex(4, &c, "Codex Desktop", "\"vscode\"", 20);
    // Started by a program, or an agent: no conversation of somebody.
    p.claude(5, &d, "sdk-cli", "x", 1);
    p.codex(6, &d, "Codex Desktop", "{\"subagent\":\"review\"}", 1);
    let got = p.projects(serde_json::json!([cfg("My quiet one", &d, false), cfg("Gamma Two", &c, false)]));
    assert_eq!(names(&got), ["Beta", "Gamma Two", "Projet été", "My quiet one"]);
    assert_eq!(got.projects[2].path, a.to_string_lossy());
    assert!(got.projects[3].last_ms.is_none() && !got.more);
    let now = now_ms();
    assert!((now - got.projects[2].last_ms.unwrap() - 40 * 60_000).abs() < 60_000, "the latest of its conversations");
    let json = serde_json::to_value(&got).unwrap();
    assert!(json["projects"][0]["lastMs"].is_number() && json["projects"][3]["lastMs"].is_null());
}

#[test]
fn what_is_not_a_project_to_show_stays_out() {
    let p = pc();
    let ok = p.dir("Work/Shown");
    let secret = denied_dir(&p.e);
    let hidden = p.dir("Work/Hidden one");
    let all = [
        secret.clone(), p.dir("Secretplace/inner"), p.dir("Work/about secretplace"), // forbidden, or named after it
        hidden.clone(), p.dir("Work/Hidden one/part"), p.dir("Other/Hidden one/part"), // private, or in a folder of that name
        p.dir("temp/try"), p.dir("scratch-workspaces/one"),
        p.e.tmp.path().to_path_buf(), // the folder of the user itself
        p.e.tmp.path().ancestors().last().unwrap().to_path_buf(), // the disk
        p.e.tmp.path().join("Work").join("Gone"),
    ];
    for (n, d) in all.iter().enumerate() {
        p.claude(n as u32 + 10, d, "cli", "x", 1);
        p.codex(n as u32 + 50, d, "Codex Desktop", "\"vscode\"", 1);
    }
    for (n, d) in [r"\\server\share\x", r"\\?\C:\x", "relative", "//server/share"].into_iter().enumerate() {
        p.claude(n as u32 + 90, Path::new(d), "cli", "x", 1);
    }
    p.claude(1, &ok, "cli", "x", 30);
    let got = p.projects(serde_json::json!([cfg("Hidden one", &hidden, true), cfg("Gone", &all[10], false)]));
    assert_eq!(names(&got), ["Shown"]);
}

#[test]
fn a_project_reached_through_a_link_is_there_once_with_its_conversations() {
    let p = pc();
    let real = p.dir("Work/Real");
    let link = p.dir("Short").join("cut");
    link_folder(&link, &real);
    p.claude(1, &real, "cli", "One", 20);
    p.claude(2, &link, "cli", "Two", 10);
    // A link that leads to a forbidden folder gives nothing away.
    let bad = p.dir("Short").join("bad");
    link_folder(&bad, &denied_dir(&p.e));
    p.claude(3, &bad, "cli", "Three", 1);
    let got = p.projects(serde_json::json!([]));
    assert_eq!(got.projects.iter().map(|x| x.path.clone()).collect::<Vec<_>>(), [real.to_string_lossy()]);
    assert_eq!(ids(&p.talks(&real)), [uid(2), uid(1)]);
    assert_eq!(ids(&p.talks(&link)), [uid(2), uid(1)]);
    let f = p.fence(&p.coord(serde_json::json!([])), &[]);
    assert_eq!(talks_at(&f, &p.src, &bad.to_string_lossy(), soon()).unwrap_err(), "refused");
}

#[test]
fn a_project_around_a_forbidden_folder_says_so() {
    let p = pc();
    let (a, b) = (p.dir("Work/Around"), p.dir("Work/Plain"));
    for (n, d) in [&a, &b].into_iter().enumerate() {
        p.claude(n as u32, d, "cli", "x", n as u64 + 1);
    }
    let c = p.coord(serde_json::json!([]));
    let f = p.fence(&c, &[p.dir("Work/Around/deep/kept").to_string_lossy().into_owned()]);
    let got = projects_at(&f, &[], &p.src, soon());
    assert_eq!(got.projects.iter().map(|x| (x.name.as_str(), x.around)).collect::<Vec<_>>(), [("Around", true), ("Plain", false)]);
    assert_eq!(serde_json::to_value(&got).unwrap()["projects"][0]["around"], true);
}

#[test]
fn the_folder_of_a_follow_up_counts_for_its_project() {
    let p = pc();
    let d = p.dir("Work/App");
    let (inner, deeper, central) = (p.dir("Work/App/AI-Coordination"), p.dir("Work/App/AI-Coordination/app-001"), p.dir("Hub/AI-Coordination"));
    p.claude(1, &d, "cli", "One", 30);
    p.claude(2, &inner, "cli", "Two", 20);
    p.codex(3, &inner, "Codex Desktop", "\"vscode\"", 10);
    p.claude(4, &central, "cli", "Four", 40);
    let c = p.coord(serde_json::json!([]));
    let list = |f: &Fence| projects_at(f, &[], &p.src, soon()).projects.into_iter().map(|x| x.path).collect::<Vec<_>>();
    let show = |d: &Path| d.to_string_lossy().into_owned();
    assert_eq!(list(&p.fence(&c, &[])), [show(&d), show(central.parent().unwrap())]);
    // Asked about one or the other, it is the project, and its follow-up is no worktree.
    for at in [&d, &inner] {
        let t = p.talks(at);
        assert_eq!((t.folder.clone(), ids(&t)), (show(&d), vec![uid(3), uid(2), uid(1)]));
        assert!(t.talks.iter().all(|x| x.sub.is_empty()));
    }
    assert_eq!(p.talks(&deeper).folder, show(&deeper), "only the folder itself");
    // The central folder of the settings stands for itself.
    c.0.st().settings.root = show(&central);
    let f = p.fence(&c, &[]);
    assert_eq!(list(&f), [show(&d), show(&central)]);
    let of = |at: &Path| talks_at(&f, &p.src, &show(at), soon()).unwrap();
    assert_eq!((of(&central).folder, ids(&of(&central))), (show(&central), vec![uid(4)]));
    assert!(ids(&of(central.parent().unwrap())).is_empty());
}

#[test]
fn a_long_list_is_cut_and_says_so() {
    let p = pc();
    for n in 0..101 {
        p.claude(n, &p.dir(&format!("Work/P{n:03}")), "cli", "x", n as u64 + 1);
    }
    let got = p.projects(serde_json::json!([]));
    assert_eq!((got.projects.len(), got.more, got.projects[0].name.as_str(), got.projects[99].name.as_str()), (100, true, "P000", "P099"));
    // No time left: what was found is given, and nothing is said to be complete.
    let c = p.coord(serde_json::json!([]));
    let late = projects_at(&p.fence(&c, &[]), &[], &p.src, Instant::now());
    assert!(late.projects.is_empty() && late.more);
}

// ---------------------------------------------------------------- the conversations

#[test]
fn the_conversations_of_a_project_and_of_its_worktrees_are_listed_by_title_and_date() {
    let p = pc();
    let d = p.dir("Work/Projet été");
    let tree = d.join(".claude").join("worktrees").join("blue-fox");
    p.claude(1, &d, "claude-desktop", "First", 60);
    p.claude(2, &d, "cli", "", 50);
    p.claude(3, &tree, "claude-vscode", "In a tree", 40);
    p.claude(4, &d, "cli", "", 30);
    p.claude(5, &d, "sdk-ts", "By a program", 1);
    p.claude(6, &p.dir("Work/Projet été/src"), "cli", "Another folder", 1);
    p.claude(7, &p.dir("Work/Projet-été"), "cli", "Same name on disk, another folder", 1);
    p.codex(8, &d, "Codex Desktop", "\"vscode\"", 20);
    p.codex(9, &d, "codex_cli_rs", "\"cli\"", 10);
    p.codex(10, &d, "Codex Desktop", "{\"subagent\":\"review\"}", 1);
    let codex = p.src.codex.clone().unwrap();
    put(&codex.join("session_index.jsonl"), &format!("{{\"id\":\"{}\",\"thread_name\":\"A thread\",\"updated_at\":\"x\"}}\ncut", uid(8)), 0);
    fs::create_dir_all(codex.join("archived_sessions")).unwrap();
    fs::copy(codex.join("sessions/2026/12/31").join(format!("rollout-{}.jsonl", uid(9))), codex.join("archived_sessions").join(format!("rollout-{}.jsonl", uid(11)))).unwrap();
    // The Claude app knows one that was started in a terminal, archived or not, and has files of another kind.
    p.app("local_1.json", &format!("{{\"sessionId\":\"local_1\",\"cliSessionId\":\"{}\",\"title\":\"From the app\",\"isArchived\":true,\"lastActivityAt\":9}}", uid(4)));
    // Kept by a second account too, used before: the other one counts, as when it is opened.
    p.app("local_3.json", &format!("{{\"sessionId\":\"local_3\",\"cliSessionId\":\"{}\",\"title\":\"Older account\",\"lastActivityAt\":3}}", uid(4)));
    p.app("local_2.json", "[\"a\",\"b\"]");
    // Files that are no transcript, and one that says nothing.
    let own = p.src.claude.join(project_slug(&d.to_string_lossy()));
    for f in ["agent-1.jsonl", "notes.jsonl", &format!("{}.txt", uid(12))] {
        fs::copy(own.join(format!("{}.jsonl", uid(1))), own.join(f)).unwrap();
    }
    put(&own.join(format!("{}.jsonl", uid(13))), "not a transcript", 0);

    let t = p.talks(&d);
    let talk = |ai, n, title: Option<&str>, from, sub: &str| (ai, uid(n), title.map(String::from), from, sub.to_string());
    let got: Vec<_> = t.talks.iter().map(|x| (x.ai, x.id.clone(), x.title.clone(), x.from, x.sub.clone())).collect();
    assert_eq!(got, [
        talk(Ai::Codex, 9, None, Start::Terminal, ""),
        talk(Ai::Codex, 8, Some("A thread"), Start::App, ""),
        talk(Ai::Claude, 4, Some("From the app"), Start::App, ""),
        talk(Ai::Claude, 3, Some("In a tree"), Start::Editor, "blue-fox"),
        talk(Ai::Claude, 2, None, Start::Terminal, ""),
        talk(Ai::Claude, 1, Some("First"), Start::App, ""),
    ]);
    assert_eq!(t.talks.iter().filter(|x| x.archived).map(|x| x.id.clone()).collect::<Vec<_>>(), [uid(4)], "the archived one is listed all the same, and says so");
    assert!(!t.more && !t.private && t.folder == d.to_string_lossy());
    assert!(!serde_json::to_string(&t).unwrap().contains(SAID));
}

#[test]
fn the_date_is_the_one_of_what_was_last_said_not_the_one_of_the_file() {
    let p = pc();
    let (d, other) = (p.dir("Work/App"), p.dir("Work/Other"));
    let now = now_ms();
    let ago = |hours: i64| memcore_core::coord::docs::iso(now - hours * 3_600_000);
    let said = |hours: i64| format!("{{\"type\":\"user\",\"timestamp\":\"{}\"}}", ago(hours));
    let claude = |n: u32, dir: &Path, tail: String, minutes: u64| {
        let dir = dir.to_string_lossy();
        p.claude_raw(n, &dir, &format!("{{\"cwd\":{},\"entrypoint\":\"cli\"}}", serde_json::to_string(&dir).unwrap()), &tail, minutes);
    };
    // The file of the first was written in long after: the second is the latest one.
    claude(1, &d, said(480) + "\n{\"type\":\"ai-title\",\"aiTitle\":\"Old\"}", 1);
    claude(2, &d, said(48), 60);
    // A last line of 200 KB, then one that says no date at all, and one that is still to come.
    claude(3, &d, format!("{{\"timestamp\":\"{}\",\"picture\":\"{}\"}}", ago(72), "A".repeat(200 << 10)), 2);
    claude(4, &d, String::new(), 24 * 60 * 4);
    claude(5, &d, said(-72), 24 * 60 * 5);
    claude(6, &other, said(120), 0);
    // A thread of Codex: its file says an older date than what is in it.
    p.codex(7, &d, "Codex Desktop", "\"vscode\"", 24 * 60 * 9);
    let thread = p.src.codex.as_ref().unwrap().join("sessions/2026/12/31").join(format!("rollout-{}.jsonl", uid(7)));
    let text = fs::read_to_string(&thread).unwrap() + &said(1) + "\n";
    put(&thread, &text, 24 * 60 * 9);

    let t = p.talks(&d);
    let hours: Vec<_> = t.talks.iter().map(|t| (t.id.clone(), (now - t.last_ms + 1_800_000) / 3_600_000)).collect();
    assert_eq!(hours, [(uid(7), 1), (uid(2), 48), (uid(3), 72), (uid(4), 96), (uid(5), 120), (uid(1), 480)]);
    let got = p.projects(serde_json::json!([]));
    assert_eq!(names(&got), ["App", "Other"], "the one whose file was written last is not the latest");
    assert_eq!(got.projects.iter().map(|p| (now - p.last_ms.unwrap() + 1_800_000) / 3_600_000).collect::<Vec<_>>(), [1, 120]);
}

#[test]
fn a_long_start_is_read_further_and_a_title_is_cleaned() {
    let p = pc();
    let d = p.dir("Work/Pictures");
    let (text, json) = (d.to_string_lossy().into_owned(), serde_json::to_string(&d.to_string_lossy()).unwrap());
    let head = |kb: usize| format!("{{\"picture\":\"{}\"}}\n{{\"cwd\":{json},\"entrypoint\":\"claude-desktop\"}}", "A".repeat(kb << 10));
    p.claude_raw(1, &text, &head(100), &format!("{{\"type\":\"custom-title\",\"customTitle\":\"Ask\\n a.b@unit.example about Secretplace\"}}{}", "\n{\"x\":1}".repeat(50)), 3);
    p.claude_raw(2, &text, &format!("{}\n{{\"picture\":\"{}\"}}", head(300), "A".repeat(100 << 10)), "", 2);
    let t = p.talks(&d);
    assert_eq!(ids(&t), [uid(1)], "one that says nothing in its first 256 KB, nor at its end, nor in the app, is left out");
    assert_eq!(t.talks[0].title.as_deref(), Some("Ask  [email] about [private]"));
}

#[test]
fn a_conversation_carried_on_in_another_folder_is_found_there() {
    let p = pc();
    let (old, new, mine, secret) = (p.dir("Work/Old"), p.dir("Work/New"), p.dir("Work/Mine"), denied_dir(&p.e));
    let json = |d: &Path| serde_json::to_string(&d.to_string_lossy()).unwrap();
    let to = new.to_string_lossy().into_owned();
    // It was started in `from`, and its start says nothing else; `end` is what its last lines say.
    let long = "A".repeat(300 << 10);
    let put = |n: u32, from: &Path, end: &str, minutes: u64| {
        p.claude_raw(n, &to, &format!("{{\"cwd\":{},\"entrypoint\":\"cli\"}}\n{{\"picture\":\"{long}\"}}", json(from)), &format!("{end}\n{{\"type\":\"ai-title\",\"aiTitle\":\"Talk {n}\"}}"), minutes);
    };
    let (here, nothing) = (format!("{{\"cwd\":{}}}", json(&new)), format!("{{\"x\":\"{}\"}}", "B".repeat(70 << 10)));
    let app = |n: u32, dir: &Path| p.app(&format!("{n}.json"), &format!("{{\"sessionId\":\"local_{n}\",\"cliSessionId\":\"{}\",\"cwd\":{}}}", uid(n), json(dir)));
    put(1, &old, &here, 1); // its end says it
    put(2, &old, &nothing, 2); // the app says it
    app(2, &new);
    put(3, &old, &nothing, 3); // nobody does
    put(4, &old, &nothing, 4); // the app speaks of a folder it is not kept for
    app(4, &old);
    put(5, &mine, &here, 5); // it speaks of what was done in a private project
    put(6, &secret, &nothing, 6); // or in a forbidden folder
    app(6, &new);
    // The same when its start names both folders.
    p.claude_raw(7, &to, &format!("{{\"cwd\":{},\"entrypoint\":\"cli\"}}\n{here}", json(&secret)), "", 7);
    let c = p.coord(serde_json::json!([cfg("Mine", &mine, true)]));
    let f = p.fence(&c, &[]);
    let t = talks_at(&f, &p.src, &to, soon()).unwrap();
    assert_eq!(t.talks.iter().map(|t| (t.id.clone(), t.title.as_deref(), t.from)).collect::<Vec<_>>(), [(uid(1), Some("Talk 1"), Start::Terminal), (uid(2), Some("Talk 2"), Start::App)]);
    assert!(talks_at(&f, &p.src, &old.to_string_lossy(), soon()).unwrap().talks.is_empty(), "it is in one list only");
    let got = projects_at(&f, &[], &p.src, soon());
    assert_eq!(names(&got), ["New"]);
    for (n, want) in [(1, Ok(new.clone())), (2, Ok(new.clone())), (3, Err("gone")), (5, Err("gone")), (6, Err("gone")), (7, Err("gone"))] {
        assert_eq!(find_again(&f, &p.src, &new, Ai::Claude, &uid(n), soon()), want, "{n}");
    }
}

#[test]
fn a_conversation_whose_start_names_no_folder_is_not_known_by_its_end_alone() {
    let p = pc();
    let new = p.dir("Work/New");
    let to = new.to_string_lossy().into_owned();
    let here = format!("{{\"cwd\":{},\"entrypoint\":\"cli\"}}", serde_json::to_string(&to).unwrap());
    // It may have been started in a private project: nothing that was read says where.
    p.claude_raw(1, &to, &format!("{{\"picture\":\"{}\"}}", "A".repeat(300 << 10)), &format!("{here}\n{{\"type\":\"ai-title\",\"aiTitle\":\"What nobody should read\"}}"), 1);
    p.claude_raw(2, &to, &format!("{{\"picture\":\"{}\"}}", "A".repeat(300 << 10)), "", 2);
    p.app("2.json", &format!("{{\"sessionId\":\"local_2\",\"cliSessionId\":\"{}\",\"cwd\":{}}}", uid(2), serde_json::to_string(&to).unwrap()));
    let f = p.fence(&p.coord(serde_json::json!([])), &[]);
    assert!(p.talks(&new).talks.is_empty());
    assert!(projects_at(&f, &[], &p.src, soon()).projects.is_empty());
    for n in [1, 2] {
        assert_eq!(find_again(&f, &p.src, &new, Ai::Claude, &uid(n), soon()), Err("gone"), "{n}");
    }
}

#[test]
#[cfg(windows)]
fn a_conversation_whose_file_is_held_by_another_program_is_not_said_to_be_gone() {
    use std::os::windows::fs::OpenOptionsExt;
    let p = pc();
    let d = p.dir("Work/App");
    p.claude(1, &d, "cli", "x", 1);
    p.codex(2, &d, "Codex Desktop", "\"vscode\"", 1);
    p.codex(3, &d, "Codex Desktop", "\"vscode\"", 1);
    let f = p.fence(&p.coord(serde_json::json!([])), &[]);
    let file = |n: u32| match n {
        1 => p.src.claude.join(project_slug(&d.to_string_lossy())).join(format!("{}.jsonl", uid(1))),
        _ => p.src.codex.as_ref().unwrap().join("sessions").join("2026").join("12").join("31").join(format!("rollout-{}.jsonl", uid(n))),
    };
    for (ai, n) in [(Ai::Claude, 1), (Ai::Codex, 2)] {
        let find = |n: u32| find_again(&f, &p.src, &d, ai, &uid(n), soon());
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(file(n)).unwrap();
        assert_eq!((find(n), find(99)), (Err("failed"), Err("gone")), "{n}: another one is not there at all");
        drop(held);
        assert_eq!(find(n), Ok(d.clone()));
        fs::remove_file(file(n)).unwrap();
        assert_eq!(find(n), Err("gone"));
    }
    let _held = fs::OpenOptions::new().read(true).share_mode(0).open(file(3)).unwrap();
    assert_eq!(find_again(&f, &p.src, &d, Ai::Codex, &uid(2), soon()), Err("gone"), "the file of another one says nothing of it");
}

#[test]
fn a_private_worktree_stays_out_of_the_list_of_its_project() {
    let p = pc();
    let d = p.dir("Work/App");
    let (blue, red) = (p.dir("Work/App/.claude/worktrees/blue"), p.dir("Work/App/.claude/worktrees/red"));
    p.claude(1, &d, "cli", "Shown", 9);
    p.claude(2, &red, "cli", "Shown too", 8);
    p.claude(3, &blue, "cli", "What nobody should read", 1);
    p.codex(4, &blue, "Codex Desktop", "\"vscode\"", 1);
    let c = p.coord(serde_json::json!([cfg("Quiet", &blue, true)]));
    let f = p.fence(&c, &[]);
    let t = talks_at(&f, &p.src, &d.to_string_lossy(), soon()).unwrap();
    assert_eq!(ids(&t), [uid(2), uid(1)]);
    assert!(!serde_json::to_string(&t).unwrap().contains("nobody"));
    let got = projects_at(&f, &[], &p.src, soon());
    assert_eq!(names(&got), ["App"]);
    assert!((now_ms() - got.projects[0].last_ms.unwrap() - 8 * 60_000).abs() < 60_000, "its date says nothing of it");
    for (ai, n) in [(Ai::Claude, 3), (Ai::Codex, 4)] {
        assert_eq!(find_again(&f, &p.src, &d, ai, &uid(n), soon()), Err("gone"));
    }
}

#[test]
fn a_private_project_known_by_its_tile_only_is_not_named_elsewhere() {
    let p = pc();
    let (d, quiet, around) = (p.dir("Work/App"), p.dir("Work/Moonbeam"), p.dir("Other/Moonbeam/part"));
    p.claude(1, &d, "cli", "Copy it from moonbeam today", 1);
    p.claude(2, &quiet, "cli", "x", 1);
    p.claude(3, &around, "cli", "x", 1);
    let c = p.coord(serde_json::json!([]));
    c.0.made().list.push(Made { private: true, ..tile("k", &quiet) });
    let f = p.fence(&c, &[]);
    assert_eq!(talks_at(&f, &p.src, &d.to_string_lossy(), soon()).unwrap().talks[0].title.as_deref(), Some("Copy it from [private] today"));
    assert!(talks_at(&f, &p.src, &quiet.to_string_lossy(), soon()).unwrap().private);
    assert_eq!(names(&projects_at(&f, &[], &p.src, soon())), ["App"], "nor a folder in one of that name");
}

#[test]
fn a_look_that_had_to_stop_says_so_and_each_ai_has_its_share() {
    let p = pc();
    let d = p.dir("Work/App");
    p.claude(1, &d, "cli", "x", 1);
    p.codex(2, &d, "Codex Desktop", "\"vscode\"", 1);
    let c = p.coord(serde_json::json!([]));
    let f = p.fence(&c, &[]);
    for (ai, n) in [(Ai::Claude, 1), (Ai::Codex, 2)] {
        assert_eq!(find_again(&f, &p.src, &d, ai, &uid(n), Instant::now()), Err("failed"), "it may still be there");
        assert_eq!(find_again(&f, &p.src, &d, ai, &uid(n), soon()), Ok(d.clone()));
    }
    let t = talks_at(&f, &p.src, &d.to_string_lossy(), Instant::now()).unwrap();
    assert!(t.more && t.talks.is_empty());

    let many: Vec<usize> = (0..5_000).collect();
    let twice = |n: &usize| (n % 2 == 0).then_some(n * 2);
    let count = |got: &[Option<usize>]| got.iter().flatten().count();
    let [mut first, mut second] = Patience::shares(soon(), true);
    let got = at_once(&many, &mut first, twice);
    assert!(got.len() == 5_000 && got.iter().enumerate().take(4_000).all(|(n, g)| *g == twice(&n)), "each one in its place");
    assert_eq!((count(&got), count(&at_once(&many[..9], &mut first, twice)), count(&at_once(&many[..9], &mut second, twice))), (2_000, 0, 5), "many conversations with one leave room for the other");
    let [mut first, mut second] = Patience::shares(Instant::now() + Duration::from_millis(600), true);
    std::thread::sleep(Duration::from_millis(310));
    assert_eq!((count(&at_once(&many[..9], &mut first, twice)), count(&at_once(&many[..9], &mut second, twice))), (0, 5), "and time");
    let [mut alone, _] = Patience::shares(soon(), false);
    assert_eq!(count(&at_once(&many[..9], &mut alone, twice)), 5);
    assert!(at_once(&many[..0], &mut alone, twice).is_empty());
}

/// Claude Code of npm is a script that calls `node`: here a made-up one, with a made-up program of the project under the name it calls.
#[cfg(windows)]
#[test]
fn a_program_of_the_project_is_never_run_in_place_of_node() {
    let e = env();
    let (script, project) = (e.tmp.path().join("npm").join("claude.cmd"), e.tmp.path().join("Project"));
    put(&script, "@call ai-interact-made-up-node %*\r\n@exit /b %errorlevel%\r\n", 0);
    put(&project.join("ai-interact-made-up-node.cmd"), "@echo ran>ran.txt\r\n@exit /b 0\r\n", 0);
    let ran = project.join("ran.txt");
    assert!(!ends_well(resume_command(&script, &project, &uid(1)), Duration::from_secs(20)));
    assert!(!ran.exists());
    // Without that setting it is the one of the project that answers: this test sees the difference.
    let mut bare = resume_command(&script, &project, &uid(1));
    bare.env_remove("NoDefaultCurrentDirectoryInExePath");
    assert!(ends_well(bare, Duration::from_secs(20)));
    assert!(ran.exists());
}

#[test]
fn a_private_project_says_nothing_and_a_forbidden_folder_is_refused() {
    let p = pc();
    let (mine, secret, typed) = (p.dir("Work/Mine"), denied_dir(&p.e), p.dir("Work/Typed"));
    for (n, d) in [&mine, &mine.join("part"), &secret, &typed].into_iter().enumerate() {
        fs::create_dir_all(d).unwrap();
        p.claude(n as u32, d, "cli", "x", 1);
    }
    let c = p.coord(serde_json::json!([cfg("Mine", &mine, true)]));
    let at = |d: &Path, typed: &[String]| talks_at(&p.fence(&c, typed), &p.src, &d.to_string_lossy(), soon());
    for d in [mine.clone(), mine.join("part")] {
        let t = at(&d, &[]).unwrap();
        assert!(t.private && t.talks.is_empty());
    }
    assert_eq!(at(&secret, &[]).unwrap_err(), "refused");
    assert_eq!(at(&typed, &[]).unwrap().talks.len(), 1);
    assert_eq!(at(&typed, &[typed.to_string_lossy().into_owned()]).unwrap_err(), "refused", "typed in the form, not saved yet");
    assert_eq!(at(&p.e.tmp.path().join("nowhere"), &[]).unwrap_err(), "missing");
    for no in ["", "relative", r"\\server\share"] {
        assert_eq!(at(Path::new(no), &[]).unwrap_err(), "refused", "{no}");
    }
}

#[test]
fn a_conversation_an_ai_is_at_work_in_says_so() {
    let face = |id: String, state: &str, detail: &str| FaceDto { id, folder: "x".into(), name: "x".into(), state: state.into(), detail: detail.into(), subagents: 0, last_ms: 0, since_ms: 0, clashes: vec![], verdict: None, looping: None, danger: vec![] };
    let mut faces: Vec<FaceDto> = ["think", "read", "write", "run", "wait", "error", "idle", "done", "sleep"].iter().enumerate().map(|(n, s)| face(uid(n as u32), s, "")).collect();
    // A turn that an error of the service ended is over.
    faces.push(face(uid(20), "error", memcore_core::faces::API_ERROR));
    faces.push(face(format!("codex:{}", uid(30)), "run", ""));
    faces.push(face(format!("gemini:{}", uid(31)), "run", ""));
    let work = at_work(faces);
    let mut want: Vec<(Ai, String)> = (0..6).map(|n| (Ai::Claude, uid(n))).collect();
    want.push((Ai::Codex, uid(30)));
    assert_eq!(work, want.into_iter().collect());

    let mut p = pc();
    let d = p.dir("Work/Live");
    p.claude(0, &d, "cli", "x", 1);
    p.claude(7, &d, "cli", "x", 2);
    p.codex(30, &d, "Codex Desktop", "\"vscode\"", 3);
    p.claude(30, &d, "cli", "x", 4);
    p.src.busy = work;
    assert_eq!(p.talks(&d).talks.iter().map(|t| (t.ai, t.busy)).collect::<Vec<_>>(), [(Ai::Claude, true), (Ai::Claude, false), (Ai::Codex, true), (Ai::Claude, false)]);
}

#[test]
fn links_among_the_transcripts_are_not_followed() {
    let p = pc();
    let d = p.dir("Work/Linked");
    p.claude(1, &d, "cli", "x", 1);
    let own = p.src.claude.join(project_slug(&d.to_string_lossy()));
    let away = p.dir("away").join("kept");
    fs::rename(&own, &away).unwrap();
    link_folder(&own, &away);
    p.codex(2, &d, "Codex Desktop", "\"vscode\"", 1);
    let sessions = p.src.codex.as_ref().unwrap().join("sessions");
    fs::rename(&sessions, p.dir("away").join("sessions")).unwrap();
    link_folder(&sessions, &p.dir("away").join("sessions"));
    assert!(p.talks(&d).talks.is_empty());
    assert!(p.projects(serde_json::json!([])).projects.is_empty());
}

#[test]
fn sixty_conversations_at_most_and_the_same_one_once() {
    let p = pc();
    let d = p.dir("Work/Many");
    for n in 0..61 {
        p.claude(n, &d, "cli", "x", n as u64 + 2);
    }
    // Carried on in a worktree: the same conversation is kept twice.
    p.claude(7, &d.join(".claude").join("worktrees").join("w"), "cli", "x", 1);
    let t = p.talks(&d);
    assert_eq!((t.talks.len(), t.more, t.talks[0].id.clone(), t.talks[0].sub.as_str()), (60, true, uid(7), "w"));
    assert_eq!(t.talks.iter().filter(|x| x.id == uid(7)).count(), 1);
}

// ---------------------------------------------------------------- opening

pub(super) struct FakeDoor {
    pub apps: Vec<&'static str>,
    /// Links up to this length are accepted.
    pub longest: usize,
    pub resumes: bool,
    pub did: RefCell<Vec<String>>,
}
impl Door for FakeDoor {
    fn answers(&self, scheme: &str) -> bool {
        self.apps.contains(&scheme)
    }
    fn open(&self, link: &str) -> bool {
        self.did.borrow_mut().push(link.to_string());
        link.len() <= self.longest
    }
    fn hand_over(&self, _project: &Path, dir: &Path, id: &str) -> bool {
        self.did.borrow_mut().push(format!("resume {id} in {}", dir.to_string_lossy()));
        self.resumes
    }
}
pub(super) fn door() -> FakeDoor {
    FakeDoor { apps: vec!["claude", "codex"], longest: usize::MAX, resumes: true, did: RefCell::default() }
}
fn tile(key: &str, dir: &Path) -> Made {
    Made { key: key.into(), id: "atlas-001".into(), folder: dir.to_string_lossy().into_owned(), ..Made::default() }
}
const YES: Result<Opened, &str> = Ok(Opened { filled: true, archived: false });
const PASTE: Result<Opened, &str> = Ok(Opened { filled: false, archived: false });

#[test]
fn a_new_conversation_is_opened_with_the_message_in_it() {
    let p = pc();
    let d = p.dir("Work/Projet été");
    let (made, f) = ([tile("k", &d), tile("gone", &d.join("nowhere")), tile("no", &denied_dir(&p.e))], p.fence(&p.coord(serde_json::json!([])), &[]));
    let go = |door: &FakeDoor, key: &str, ai: &str, text: &str| open_at(&made, &f, &p.src, door, key, ai, "", text);
    let w = door();
    assert_eq!(go(&w, "k", "Claude", "Read & go"), YES);
    assert_eq!(go(&w, "k", "Codex", "Read & go"), YES);
    let folder = memcore_core::talks::encode(&d.to_string_lossy());
    assert_eq!(w.did.take(), [format!("claude://code/new?q=Read%20%26%20go&folder={folder}"), format!("codex://new?prompt=Read%20%26%20go&path={folder}")]);
    // Too long for a link, no message, or a link Windows does not take: the folder alone, and the message is pasted.
    assert_eq!(go(&w, "k", "Claude", &"a".repeat(20_000)), PASTE);
    assert_eq!(go(&w, "k", "Claude", " "), PASTE);
    assert_eq!(w.did.take(), vec![format!("claude://code/new?folder={folder}"); 2]);
    let short = FakeDoor { longest: 2_083, ..door() };
    assert_eq!(go(&short, "k", "Claude", &"a".repeat(3_000)), PASTE);
    assert_eq!(short.did.take().len(), 2);
    assert_eq!(go(&FakeDoor { longest: 0, ..door() }, "k", "Claude", "x"), Err("failed"));
    let none = FakeDoor { apps: vec!["claude"], ..door() };
    assert_eq!(go(&none, "k", "Codex", "x"), Err("no_app"));
    for (key, ai, want) in [("k", "Gemini", "failed"), ("other", "Claude", "gone"), ("gone", "Claude", "missing"), ("no", "Claude", "failed")] {
        assert_eq!(go(&none, key, ai, "x"), Err(want), "{key} {ai}");
    }
    assert!(none.did.take().is_empty());
}

#[test]
fn only_a_conversation_of_the_folder_of_the_tile_is_opened() {
    let p = pc();
    let (d, other) = (p.dir("Work/App"), p.dir("Work/Other"));
    let tree = p.dir("Work/App/.claude/worktrees/blue");
    p.claude(1, &d, "claude-desktop", "x", 9);
    p.claude(2, &tree, "cli", "x", 8);
    p.claude(3, &d.join(".claude").join("worktrees").join("gone"), "cli", "x", 7);
    p.claude(4, &other, "cli", "x", 1);
    p.claude(5, &d, "sdk-cli", "x", 1);
    p.codex(6, &d, "Codex Desktop", "\"vscode\"", 5);
    p.app("1.json", &format!("{{\"sessionId\":\"local_one\",\"cliSessionId\":\"{}\"}}", uid(1)));
    let made = [tile("k", &d)];
    let c = p.coord(serde_json::json!([]));
    let go = |door: &FakeDoor, ai: &str, id: &str| open_at(&made, &p.fence(&c, &[]), &p.src, door, "k", ai, id, "ignored");
    let w = door();
    assert_eq!(go(&w, "Claude", &uid(1)), PASTE);
    assert_eq!(go(&w, "Claude", &uid(2)), PASTE);
    assert_eq!(go(&w, "Claude", &uid(3)), PASTE);
    assert_eq!(go(&w, "Codex", &uid(6)), PASTE);
    assert_eq!(w.did.take(), [
        "claude://claude.ai/epitaxy/local_one".to_string(),
        format!("resume {} in {}", uid(2), tree.to_string_lossy()),
        format!("resume {} in {}", uid(3), d.to_string_lossy()),
        format!("codex://threads/{}", uid(6)),
    ]);
    // Of another folder, of the other AI, started by a program, unknown, or no identifier at all.
    for (ai, id) in [("Claude", uid(4)), ("Codex", uid(1)), ("Claude", uid(6)), ("Claude", uid(5)), ("Claude", uid(99)), ("Codex", format!("{}&x", uid(6))), ("Claude", "--help".into()), ("Claude", "../x".into())] {
        assert_eq!(go(&w, ai, &id), Err("gone"), "{ai} {id}");
    }
    assert!(w.did.take().is_empty());
    assert_eq!(go(&FakeDoor { resumes: false, ..door() }, "Claude", &uid(2)), Err("not_in_app"));
    assert_eq!(go(&FakeDoor { apps: vec![], ..door() }, "Claude", &uid(2)), Err("no_app"));
    assert_eq!(go(&FakeDoor { longest: 0, ..door() }, "Codex", &uid(6)), Err("failed"));
    // Made private since: none of its conversations opens from here. A new one stays possible: nothing is read for it.
    let private = p.coord(serde_json::json!([cfg("App", &d, true)]));
    let f = p.fence(&private, &[]);
    assert_eq!(open_at(&made, &f, &p.src, &w, "k", "Claude", &uid(1), ""), Err("private"));
    assert_eq!(open_at(&made, &f, &p.src, &w, "k", "Claude", "", "x"), YES);
}

#[test]
fn a_tile_says_that_its_conversation_is_archived() {
    let p = pc();
    let (d, mine) = (p.dir("Work/App"), p.dir("Work/Mine"));
    p.claude(1, &d, "claude-desktop", "x", 9);
    p.claude(2, &d, "claude-desktop", "x", 8);
    let app = |n: u32, archived: bool| p.app(&format!("{n}.json"), &format!("{{\"sessionId\":\"local_{n}\",\"cliSessionId\":\"{}\",\"isArchived\":{archived}}}", uid(n)));
    app(1, true);
    app(2, false);
    let of = |key: &str, dir: &Path, talk: Value| Made { draft: serde_json::json!({ "talk": talk }), ..tile(key, dir) };
    let claude = |n: u32| serde_json::json!({ "ai": "Claude", "id": uid(n) });
    let made = [
        of("one", &d, claude(1)), of("two", &d, claude(2)), of("unknown", &d, claude(3)), of("private", &mine, claude(1)), of("forbidden", &denied_dir(&p.e), claude(1)), of("gone", &d.join("nowhere"), claude(1)),
        of("codex", &d, serde_json::json!({ "ai": "Codex", "id": uid(1) })), of("new", &d, serde_json::json!({ "ai": "Claude", "id": "" })), tile("none", &d),
    ];
    let c = p.coord(serde_json::json!([cfg("Mine", &mine, true)]));
    let f = p.fence(&c, &[]);
    let says = |key: &str| archived_at(&made, &f, &p.src.app, key);
    for (key, want) in [("one", Ok(true)), ("two", Ok(false)), ("unknown", Ok(false)), ("private", Ok(false)), ("codex", Ok(false)), ("new", Ok(false)), ("none", Ok(false)), ("forbidden", Err("failed")), ("gone", Err("missing")), ("other", Err("gone"))] {
        assert_eq!(says(key), want, "{key}");
    }
    // Opening it says so too, as it is at that moment.
    let w = door();
    let go = |n: u32| open_at(&made, &f, &p.src, &w, "one", "Claude", &uid(n), "");
    assert_eq!((go(1), go(2)), (Ok(Opened { filled: false, archived: true }), PASTE));
    app(1, false);
    assert_eq!((go(1), says("one")), (PASTE, Ok(false)), "taken out of the archived ones since");
}

#[test]
fn a_line_for_the_terminal_is_given_with_the_same_checks() {
    let p = pc();
    let (d, other) = (p.dir("Work/L'été & co"), p.dir("Work/Other"));
    let tree = p.dir("Work/L'été & co/.claude/worktrees/blue");
    p.claude(1, &d, "cli", "x", 9);
    p.claude(2, &tree, "cli", "x", 8);
    p.claude(3, &d.join(".claude").join("worktrees").join("gone"), "cli", "x", 7);
    p.claude(4, &other, "cli", "x", 1);
    p.codex(6, &d, "codex_cli_rs", "\"cli\"", 5);
    let made = [tile("k", &d), tile("gone", &d.join("nowhere")), tile("no", &denied_dir(&p.e))];
    let c = p.coord(serde_json::json!([]));
    let f = p.fence(&c, &[]);
    let asked = RefCell::new(Vec::new());
    let there = |ai: Ai, project: &Path| {
        asked.borrow_mut().push((ai, project.to_path_buf()));
        Some(PathBuf::from(format!("/tools/{}", ai.scheme())))
    };
    let line = |dir: &Path, ai: &str, rest: String| {
        let dir = dir.to_string_lossy();
        Ok(Line { command: if cfg!(windows) { format!("Set-Location -LiteralPath '{}'; & '/tools/{ai}' {rest}", dir.replace('\'', "''")) } else { format!("cd -- '{}' && '/tools/{ai}' {rest}", dir.replace('\'', r"'\''")) } })
    };
    let go = |key: &str, ai: &str, id: &str| command_at(&made, &f, &p.src, &there, key, ai, id);
    assert_eq!(go("k", "Claude", &uid(1)), line(&d, "claude", format!("--resume {}", uid(1))));
    assert_eq!(go("k", "Claude", &uid(2)), line(&tree, "claude", format!("--resume {}", uid(2))));
    assert_eq!(go("k", "Claude", &uid(3)), line(&d, "claude", format!("--resume {}", uid(3))), "its worktree is gone");
    assert_eq!(go("k", "Codex", &uid(6)), line(&d, "codex", format!("resume {}", uid(6))));
    assert!(asked.take().iter().all(|(_, project)| *project == d), "the program is never one of the project");
    for (key, ai, id, want) in [
        ("k", "Claude", uid(4), "gone"), ("k", "Codex", uid(1), "gone"), ("k", "Claude", String::new(), "gone"), ("k", "Claude", format!("{}; calc", uid(1)), "gone"),
        ("k", "Gemini", uid(1), "failed"), ("other", "Claude", uid(1), "gone"), ("gone", "Claude", uid(1), "missing"), ("no", "Claude", uid(1), "failed"),
    ] {
        assert_eq!(go(key, ai, &id), Err(want), "{key} {ai} {id}");
    }
    assert!(asked.take().is_empty());
    assert_eq!(command_at(&made, &f, &p.src, &|_, _| None, "k", "Claude", &uid(1)), Ok(Line { command: String::new() }), "the program is not on this PC");
    let private = p.coord(serde_json::json!([cfg("App", &d, true)]));
    assert_eq!(command_at(&made, &p.fence(&private, &[]), &p.src, &there, "k", "Claude", &uid(1)), Err("private"));
}

#[test]
fn claude_code_is_never_taken_from_the_project_and_has_a_time_limit() {
    let e = env();
    let at = |n: &str| e.tmp.path().join(n);
    let exe = if cfg!(windows) { "claude.exe" } else { "claude" };
    let project = at("Project");
    put(&project.join(exe), "x", 0);
    put(&project.join("bin").join(exe), "x", 0);
    let path = std::env::join_paths([project.clone(), project.join("bin"), PathBuf::from("bin"), at("tools")]).unwrap();
    let places = Places { home: Some(at("home")), path: Some(path), roaming: Some(at("roaming")) };
    let find = || places.program(Ai::Claude, &project);
    assert_eq!(find(), None);
    // A link outside the project that leads into it is the project's own program.
    link_folder(&at("tools"), &project.join("bin"));
    assert_eq!(find(), None);
    fs::remove_dir(at("tools")).or_else(|_| fs::remove_file(at("tools"))).unwrap();
    let npm = at("roaming").join("npm").join("claude.cmd");
    let (tools, own) = (at("tools").join(exe), at("home").join(".local").join("bin").join(exe));
    for p in [npm, tools, own] {
        put(&p, "x", 0);
        assert_eq!(find(), Some(p), "the best place wins");
    }
    // Codex has no folder of its own, and one program is never taken for the other.
    let codex = if cfg!(windows) { "codex.exe" } else { "codex" };
    put(&at("home").join(".local").join("bin").join(codex), "x", 0);
    assert_eq!(places.program(Ai::Codex, &project), None);
    put(&at("tools").join(codex), "x", 0);
    assert_eq!(places.program(Ai::Codex, &project), Some(at("tools").join(codex)));

    // `git` stands for Claude Code: a command that is there on every PC where these tests run.
    let git = |args: &[&str]| {
        let mut c = Command::new("git");
        c.args(args);
        c
    };
    assert!(ends_well(git(&["--version"]), Duration::from_secs(20)));
    assert!(!ends_well(git(&["no-such-command"]), Duration::from_secs(20)));
    assert!(!ends_well(Command::new(at("nothing-here")), Duration::from_secs(1)));
    let began = Instant::now();
    let slow = if cfg!(windows) { ("ping", ["-n", "30", "127.0.0.1"]) } else { ("sh", ["-c", "sleep 30", ""]) };
    let mut c = Command::new(slow.0);
    c.args(slow.1);
    assert!(!ends_well(c, Duration::from_millis(300)));
    assert!(began.elapsed() < Duration::from_secs(10));
}

/// On the real data of this PC, times and numbers only: `cargo test --release -p ai-interact real_times -- --ignored --nocapture`.
#[test]
#[ignore = "reads the conversations of this PC"]
fn real_times() {
    let e = env();
    let c = Coord::new(e.live.clone());
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap();
    let src = Sources { claude: home.join(".claude").join("projects"), codex: Some(home.join(".codex")), app: crate::control::roots_now(), home: Some(home), temp: std::env::temp_dir(), busy: HashSet::new() };
    let f = c.fence(&Settings::default(), &[]);
    for round in 1..=2 {
        let t = Instant::now();
        let p = projects_at(&f, &[], &src, soon());
        println!("round {round}: {} projects, more {}, {} ms", p.projects.len(), p.more, t.elapsed().as_millis());
        let (mut worst, mut total, mut untitled, mut from) = (0, 0, 0, [0; 3]);
        for x in &p.projects {
            let t = Instant::now();
            let l: Vec<Talk> = talks_at(&f, &src, &x.path, soon()).unwrap().talks;
            worst = worst.max(t.elapsed().as_millis());
            total += l.len();
            untitled += l.iter().filter(|t| t.title.is_none()).count();
            l.iter().for_each(|t| from[t.from as usize] += 1);
            assert!(!l.is_empty());
        }
        println!("  {total} conversations, {untitled} without a title, app/terminal/editor {from:?}; slowest project {worst} ms");
    }
}

/// The commands begin there, with the lock of the whole app: taken twice by one thread, the app stops for good.
#[test]
fn the_places_of_the_real_app_are_read_without_waiting_for_itself() {
    let e = env();
    let c = coord(&e, settings(&e));
    let (live, want) = (c.0.live.clone(), c.0.live.lock().paths.projects.clone());
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || tell.send(Sources::now(&live).claude));
    assert_eq!(told.recv_timeout(Duration::from_secs(20)).expect("it waits for itself"), want);
}
