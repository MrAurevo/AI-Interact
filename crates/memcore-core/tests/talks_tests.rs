use memcore_core::talks::*;

const ID: &str = "0a1b2c3d-1111-4222-8333-444455556666";

/// What a browser or an app reads back from a link.
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn only_a_plain_identifier_is_one() {
    assert!(is_session_id(ID) && is_session_id(&ID.to_uppercase()));
    for no in ["", "x", &ID[1..], &format!("{ID}0"), &ID.replace('-', "0"), &ID.replace('a', "g"), "0a1b2c3d-1111-4222-8333-44445555666 ", "--resume-1111-4222-8333-444455556666", "0a1b2c3d-1111-4222-8333-4444555566&6", "é1b2c3d-1111-4222-8333-444455556666"] {
        assert!(!is_session_id(no), "{no}");
    }
}

#[test]
fn the_folder_is_the_one_that_gives_the_name_of_where_it_is_kept() {
    let head = br#"{"type":"queue","content":"she wrote \"cwd\":\"D:\\Fake\" here"}
{"cwd":"D:\\Else\\where","entrypoint":"claude-desktop"}
{"cwd":"D:\\Projet \u00e9t\u00e9\\App","entrypoint":"cli"}
{"cwd":"D:\\Cut"#;
    let claude_cwd = |head: &[u8], slug: &str| claude_folders(head).into_iter().find(|c| kept_as(c, slug));
    assert_eq!(claude_cwd(head, "D--Projet--t--App").as_deref(), Some("D:\\Projet été\\App"));
    assert_eq!(claude_cwd(head, "d--else-where").as_deref(), Some("D:\\Else\\where"));
    assert_eq!(claude_cwd(head, "D--Fake"), None, "what somebody typed is not a field");
    assert_eq!(claude_cwd(head, "D--Cut"), None);
    assert_eq!(claude_entry(head).as_deref(), Some("claude-desktop"));
    assert_eq!(claude_entry(br#"{"entrypoint":null,"x":1}{"entrypoint":"cli"}"#).as_deref(), Some("cli"));
    assert_eq!(claude_cwd(b"", "x"), None);
    assert_eq!(claude_folders(head), ["D:\\Else\\where", "D:\\Projet été\\App"], "both of them, in order");
    assert_eq!(claude_folders(&[head.as_slice(), b"\n", head.as_slice()].concat()).len(), 2, "each one once");
    // A name that ends with a backslash, and one with quotation marks in it.
    assert_eq!(claude_cwd(br#"{"cwd":"D:\\"}"#, "D--").as_deref(), Some("D:\\"));
    assert_eq!(claude_cwd(br#"{"cwd":"/home/a\"b"}"#, "-home-a-b").as_deref(), Some("/home/a\"b"));
}

#[test]
fn a_conversation_says_where_it_was_started() {
    for (entry, want) in [(Some("claude-desktop"), Some(Start::App)), (Some("cli"), Some(Start::Terminal)), (None, Some(Start::Terminal)), (Some("claude-vscode"), Some(Start::Editor)), (Some("sdk-cli"), None), (Some("sdk-py"), None)] {
        assert_eq!(claude_start(entry), want, "{entry:?}");
    }
}

#[test]
fn the_title_somebody_gave_wins_and_the_latest_of_each_counts() {
    let ai = |t: &str| format!("{{\"type\":\"ai-title\",\"aiTitle\":\"{t}\",\"sessionId\":\"x\"}}\n");
    let own = |t: &str| format!("{{\"type\":\"custom-title\",\"customTitle\":\"{t}\"}}\n");
    let said = "{\"type\":\"user\",\"message\":\"{\\\"type\\\":\\\"custom-title\\\",\\\"customTitle\\\":\\\"No\\\"}\"}\n";
    assert_eq!(claude_title(format!("cut in the middle\"}}\n{}{said}{}", ai("One"), ai("Two")).as_bytes()).as_deref(), Some("Two"));
    assert_eq!(claude_title(format!("{}{}{}{said}", own("Mine"), ai("Later"), own("  ")).as_bytes()).as_deref(), Some("Mine"));
    assert_eq!(claude_title(said.as_bytes()), None);
    assert_eq!(claude_title(b"{\"type\":\"custom-title\",\"customTitle\":5}\n\xff\xfe"), None);
}

#[test]
fn the_last_date_is_the_one_of_the_last_whole_line_that_has_one() {
    let said = |at: &str| format!("{{\"type\":\"user\",\"timestamp\":\"{at}\",\"message\":\"x\"}}\n");
    let (noon, day) = (1_796_904_000_000, 86_400_000);
    assert_eq!(last_said(said("2026-12-10T12:00:00.123Z").as_bytes()), Some(noon + 123));
    // A cut first line, then lines without a date: the title, and what the app writes long after.
    let after = "{\"type\":\"ai-title\",\"aiTitle\":\"T\"}\n{\"type\":\"last\",\"snapshot\":{\"timestamp\":\"2026-12-25T20:28:00.000Z\"}}\n";
    let cut = "imestamp\":\"2026-12-30T12:00:00.000Z\"}\n";
    assert_eq!(last_said(format!("{cut}{}{}{after}", said("2026-12-09T12:00:00.000Z"), said("2026-12-10T12:00:00Z")).as_bytes()), Some(noon));
    // What somebody typed is not a date, and the order of the lines counts, not the dates.
    let typed = r#"{"message":"{\"timestamp\":\"2026-12-31T12:00:00.000Z\"}","timestamp":"2026-12-11T12:00:00.000Z"}"#;
    assert_eq!(last_said(typed.as_bytes()), Some(noon + day));
    for no in ["", "{}", "[1]", "{\"timestamp\":5}", "{\"timestamp\":\"soon\"}", "{\"timestamp\":\"99999999999-12-10T12:00:00Z\"}", "{\"timestamp\":\"2026-12-10T12:00:999999999999999999999Z\"}", "{\"timestamp\":\"é026-12-10T12:00:00Z\"}", cut] {
        assert_eq!(last_said(no.as_bytes()), None, "{no}");
    }
}

#[test]
fn a_file_of_the_app_that_is_something_else_is_skipped() {
    let a = app_talk(r#"{"sessionId":"local_1","cliSessionId":"abc","cwd":"D:\\x","title":"T","isArchived":true,"more":{"a":[1]}}"#).unwrap();
    assert_eq!((a.cli_session_id.as_str(), a.title.as_deref(), a.cwd.as_deref()), ("abc", Some("T"), Some("D:\\x")));
    assert_eq!(app_talk(r#"{"cliSessionId":"abc","title":null}"#).unwrap().title, None);
    assert!(a.archived() && a.used() == 0.0);
    assert_eq!(app_talk(r#"{"cliSessionId":"abc","lastActivityAt":1798000000000}"#).unwrap().used(), 1_798_000_000_000.0);
    assert_eq!(app_talk(r#"{"cliSessionId":"abc","lastActivityAt":"soon"}"#).unwrap().used(), 0.0);
    for other in [r#"{"cliSessionId":"abc"}"#, r#"{"cliSessionId":"abc","isArchived":false}"#, r#"{"cliSessionId":"abc","isArchived":null}"#, r#"{"cliSessionId":"abc","isArchived":"true"}"#] {
        assert!(!app_talk(other).unwrap().archived(), "{other}");
    }
    for no in [r#"["abc","T"]"#, r#"{"title":"T"}"#, "{ cut", "", "null"] {
        assert_eq!(app_talk(no), None, "{no}");
    }
}

#[test]
fn a_thread_of_codex_is_read_in_its_first_line() {
    let line = |by: &str, source: &str| codex_head(format!(r#"{{"type":"session_meta","payload":{{"id":"{ID}","cwd":"D:\\App","originator":"{by}","source":{source}}}}}"#).as_bytes());
    assert_eq!(line("Codex Desktop", "\"vscode\"").unwrap(), CodexHead { id: ID.into(), cwd: "D:\\App".into(), from: Start::App });
    assert_eq!(line("codex_cli_rs", "\"cli\"").unwrap().from, Start::Terminal);
    assert_eq!(line("codex_vscode", "\"vscode\"").unwrap().from, Start::Editor);
    assert!(line("codex_exec", "\"exec\"").is_none() && line("codex_sdk_ts", "\"cli\"").is_none(), "started by a program");
    assert!(line("Codex Desktop", r#"{"subagent":"review"}"#).is_none(), "an agent of another thread");
    for no in ["", "{}", "[]", r#"{"type":"session_meta"}"#, r#"{"type":"turn","payload":{"id":"x","cwd":"D:\\App"}}"#, r#"{"type":"session_meta","payload":{"id":"../x","cwd":"D:\\App","source":"cli"}}"#] {
        assert!(codex_head(no.as_bytes()).is_none(), "{no}");
    }
    let names = codex_names("{\"id\":\"a\",\"thread_name\":\"Old\"}\nnot json\n{\"id\":\"b\"}\n{\"id\":\"a\",\"thread_name\":\" New \"}\n");
    assert_eq!((names.len(), names["a"].as_str()), (1, "New"));
}

#[test]
fn a_worktree_counts_for_its_project() {
    assert_eq!(owner_of(r"D:\My App\.claude\worktrees\blue-fox"), (r"D:\My App", "blue-fox"));
    assert_eq!(owner_of(r"D:\My App\.claude\worktrees\blue-fox\src\ui"), (r"D:\My App", "blue-fox"));
    assert_eq!(owner_of("/home/me/app/.claude/worktrees/red"), ("/home/me/app", "red"));
    for p in [r"D:\My App", r"D:\My App\src", r"D:\My App\.claude", "/home/me"] {
        assert_eq!(owner_of(p), (p, ""));
    }
    let f = r"D:\My App";
    assert!(may_hold("D--My-App", f) && may_hold("d--my-app", f) && may_hold("D--My-App--claude-worktrees-blue-fox", f));
    assert!(may_hold("D--My-App-AI-Coordination", f), "its follow-up is part of it");
    assert!(!may_hold("D--My-App-AI-Coordination-HUB-1", f) && !may_hold("D--My-App-2", f) && !may_hold("D--My", f) && !may_hold("D--My-App-src", f));
}

#[test]
fn nothing_in_a_message_or_a_path_can_change_a_link() {
    let (folder, text) = (r"D:\Mes projets\Été & Cie #1", "Salut à toi !\n100 % sûr ?\r\n&folder=C:\\Windows&q=\"x\" + 1 = 2 #fin 🦊");
    let link = message_link(Ai::Claude, folder, text).unwrap();
    let (q, f) = link.strip_prefix("claude://code/new?q=").unwrap().split_once("&folder=").unwrap();
    assert_eq!((decode(q).as_str(), decode(f).as_str()), (text, folder));
    assert!(link["claude://code/new?".len()..].bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%=&".contains(&b)));
    assert_eq!(link.matches('&').count(), 1);
    let link = message_link(Ai::Codex, folder, text).unwrap();
    let (q, f) = link.strip_prefix("codex://new?prompt=").unwrap().split_once("&path=").unwrap();
    assert_eq!((decode(q).as_str(), decode(f).as_str()), (text, folder));
    assert_eq!(encode("é a&%\n"), "%C3%A9%20a%26%25%0A");
    assert_eq!(folder_link(Ai::Claude, "D:\\a b"), "claude://code/new?folder=D%3A%5Ca%20b");
    assert_eq!(folder_link(Ai::Codex, "/home/me"), "codex://new?path=%2Fhome%2Fme");
    assert_eq!(thread_link(ID).unwrap(), format!("codex://threads/{ID}"));
    assert_eq!(thread_link("x?a=b"), None);
}

#[test]
fn a_message_too_long_for_a_link_is_left_out_of_it() {
    let fits = |t: &str| message_link(Ai::Claude, "D:\\x", t).is_some();
    assert!(fits(&"a".repeat(MAX_MESSAGE)) && !fits(&"a".repeat(MAX_MESSAGE + 1)));
    // Counted as the apps do: two for one of these.
    assert!(!fits(&format!("{}🦊", "a".repeat(MAX_MESSAGE - 1))));
    // Short enough, but not once it is written in a link.
    assert!(!fits(&"é".repeat(5_000)) && fits(&"é".repeat(4_000)));
    let (head, tail) = ("claude://code/new?q=".len(), "&folder=D%3A%5Cx".len());
    let room = MAX_LINK - head - tail;
    let n = room / 6;
    let text = |left: usize| format!("{}{}", "é".repeat(n), "a".repeat(left));
    assert!(fits(&text(room - n * 6 - 1)) && !fits(&text(room - n * 6)), "under the limit, not at it");
    assert!(!fits("") && !fits(" \n"), "nothing to put in it");
}

#[test]
fn what_the_page_gets_has_the_names_it_expects() {
    let t = Talk { ai: Ai::Claude, id: ID.into(), title: None, last_ms: 5, from: Start::Terminal, sub: String::new(), busy: false, archived: true };
    assert_eq!(serde_json::to_string(&t).unwrap(), format!(r#"{{"ai":"Claude","id":"{ID}","title":null,"lastMs":5,"from":"terminal","sub":"","busy":false,"archived":true}}"#));
    assert_eq!((Ai::named("Codex"), Ai::named("claude"), Ai::named("Gemini")), (Some(Ai::Codex), None, None));
}

#[test]
fn a_line_for_a_terminal_holds_nothing_that_ends_it() {
    let ps = |dir: &str, exe: &str| resume_line(Shell::PowerShell, Ai::Claude, dir, exe, ID);
    assert_eq!(ps(r"D:\My App\Été & Cie", r"C:\Users\me\.local\bin\claude.exe").unwrap(), format!(r"Set-Location -LiteralPath 'D:\My App\Été & Cie'; & 'C:\Users\me\.local\bin\claude.exe' --resume {ID}"));
    // PowerShell takes each of these for the quotation mark that ends the text; the others are plain letters there.
    assert_eq!(ps("D:\\L'été ‘a’ ‚b‛", "C:\\c.exe").unwrap(), format!("Set-Location -LiteralPath 'D:\\L''été ‘‘a’’ ‚‚b‛‛'; & 'C:\\c.exe' --resume {ID}"));
    assert_eq!(ps("D:\\$(calc);`x\"{0}", "C:\\c.exe").unwrap(), format!("Set-Location -LiteralPath 'D:\\$(calc);`x\"{{0}}'; & 'C:\\c.exe' --resume {ID}"));
    let sh = |dir: &str| resume_line(Shell::Sh, Ai::Codex, dir, "/usr/bin/codex", ID);
    assert_eq!(sh("/home/me/it's $HOME").unwrap(), format!(r"cd -- '/home/me/it'\''s $HOME' && '/usr/bin/codex' resume {ID}"));
    for odd in ["", " ", "D:\\a\nb", "D:\\a\rb", "D:\\a\u{7}", "D:\\a\u{202e}b", "D:\\a\u{2028}b", "D:\\a\u{200b}b"] {
        assert!(ps(odd, "C:\\c.exe").is_none() && ps("D:\\a", odd).is_none() && sh(odd).is_none(), "{odd:?}");
    }
    assert!(resume_line(Shell::PowerShell, Ai::Claude, "D:\\a", "C:\\c.exe", &format!("{ID}; calc")).is_none());
}
