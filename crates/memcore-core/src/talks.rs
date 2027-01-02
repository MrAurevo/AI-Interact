//! The conversations a project already has with Claude and Codex, pure part: what is read in the first and the last bytes of a transcript,
//! and the links that open a conversation in its app. No disk here (`src-tauri/src/coord_talks.rs` reads it). A title, a date and a folder are
//! the only things taken from a transcript: never a word of what was said.
use crate::backfill::parse_ts;
use crate::coord::privacy::is_hidden;
use crate::faces::project_slug;
use crate::resume::project_folder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// The longest message the Claude app takes in a link, and the longest link made here.
pub const MAX_MESSAGE: usize = 14_336;
pub const MAX_LINK: usize = 26_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum Ai {
    Claude,
    Codex,
}
impl Ai {
    pub fn named(name: &str) -> Option<Ai> {
        [(Ai::Claude, "Claude"), (Ai::Codex, "Codex")].into_iter().find(|(_, n)| *n == name).map(|(a, _)| a)
    }
    /// The kind of link its app answers to.
    pub fn scheme(self) -> &'static str {
        match self {
            Ai::Claude => "claude",
            Ai::Codex => "codex",
        }
    }
}

/// Where a conversation was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    App,
    Terminal,
    Editor,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Talk {
    pub ai: Ai,
    pub id: String,
    pub title: Option<String>,
    pub last_ms: i64,
    pub from: Start,
    /// The name of its worktree, "" in the folder of the project itself.
    pub sub: String,
    /// An AI is at work in it now, as far as the app was told.
    pub busy: bool,
    /// Archived in the Claude app: it opens with no place to write in until it is taken out of there.
    pub archived: bool,
}

/// `8-4-4-4-12` hexadecimal digits and nothing else: an identifier goes into a link and on a command line.
pub fn is_session_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

/// When something was last said, in the last bytes of a transcript of Claude or of Codex: the date of its last whole line that has one. The
/// date of the file does not tell: the Claude app writes in old ones too, and the one of a file that stays open comes late.
pub fn last_said(tail: &[u8]) -> Option<i64> {
    const KEY: &[u8] = b"\"timestamp\"";
    tail.rsplit(|b| *b == b'\n').filter(|line| line.windows(KEY.len()).any(|w| w == KEY)).find_map(|line| {
        let v: Value = serde_json::from_slice(line).ok()?;
        let (at, s) = (|s: &str, n: usize| s.as_bytes().get(n).copied(), v["timestamp"].as_str()?);
        // `2026-12-31T23:59:59.123Z` and nothing longer: a number out of bounds would give any date at all.
        let plain = s.len() <= 32 && [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')].iter().all(|(n, c)| at(s, *n) == Some(*c));
        plain.then(|| parse_ts(s)).flatten()
    })
}

// ---------------------------------------------------------------- Claude

/// The texts written for `key` in these bytes, in order. Searched as raw bytes: the first lines may be cut, or hold a whole picture. A
/// quotation mark inside a text is written `\"`, so what somebody typed is never taken for a field.
fn texts_of<'a>(bytes: &'a [u8], key: &str) -> impl Iterator<Item = String> + 'a {
    let mark = format!("\"{key}\":").into_bytes();
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let found = bytes[at..].windows(mark.len()).position(|w| w == mark)?;
        at += found + mark.len();
        let rest = bytes[at..].trim_ascii_start();
        if rest.first() != Some(&b'"') {
            continue;
        }
        let mut escaped = false;
        let end = rest.iter().skip(1).position(|b| {
            let ends = *b == b'"' && !escaped;
            escaped = *b == b'\\' && !escaped;
            ends
        })?;
        if let Ok(s) = serde_json::from_slice(&rest[..end + 2]) {
            return Some(s);
        }
    })
}

/// The folders these bytes of a transcript speak of, in order, each one once. A conversation that was carried on in another folder names
/// both of them.
pub fn claude_folders(bytes: &[u8]) -> Vec<String> {
    texts_of(bytes, "cwd").fold(Vec::new(), |mut all, c| {
        if !all.contains(&c) {
            all.push(c);
        }
        all
    })
}

/// The conversations of this folder are kept under this name.
pub fn kept_as(folder: &str, slug: &str) -> bool {
    project_slug(folder).eq_ignore_ascii_case(slug)
}

pub fn claude_entry(head: &[u8]) -> Option<String> {
    texts_of(head, "entrypoint").next()
}

/// `None`: started by a program, not by somebody.
pub fn claude_start(entry: Option<&str>) -> Option<Start> {
    match entry {
        // Older versions did not say it, and there was only the terminal.
        None | Some("cli") => Some(Start::Terminal),
        Some("claude-desktop") => Some(Start::App),
        Some(e) if e.starts_with("sdk") => None,
        Some(_) => Some(Start::Editor),
    }
}

/// The title in the last bytes of a transcript: the one somebody gave, else the one Claude gave. The latest of each counts.
pub fn claude_title(tail: &[u8]) -> Option<String> {
    let (mut given, mut made) = (None, None);
    for line in tail.split(|b| *b == b'\n') {
        // Most lines are long and say nothing of it.
        if !line.windows(7).take(400).any(|w| w == b"-title\"") {
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Value>(line) else { continue };
        let text = |k: &str| v[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
        match v["type"].as_str() {
            Some("custom-title") => given = text("customTitle").or(given),
            Some("ai-title") => made = text("aiTitle").or(made),
            _ => {}
        }
    }
    given.or(made)
}

/// What is read in a file where the Claude app keeps one of its conversations.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppTalk {
    pub cli_session_id: String,
    #[serde(default)]
    pub title: Option<String>,
    /// The folder it goes on in.
    #[serde(default)]
    pub cwd: Option<String>,
    /// Anything but `true` is no: a file of another shape still gives the rest.
    #[serde(default)]
    is_archived: Value,
    #[serde(default)]
    last_activity_at: Value,
}
impl AppTalk {
    pub fn archived(&self) -> bool {
        self.is_archived == true
    }
    /// When the app used it last: two accounts can keep the same conversation.
    pub fn used(&self) -> f64 {
        self.last_activity_at.as_f64().unwrap_or(0.0)
    }
}

/// `None` for anything else: the app does not document these files, and some of them are lists.
pub fn app_talk(text: &str) -> Option<AppTalk> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with('{').then(|| serde_json::from_str(text).ok()).flatten()
}

// ---------------------------------------------------------------- Codex

#[derive(Debug, Clone, PartialEq)]
pub struct CodexHead {
    pub id: String,
    pub cwd: String,
    pub from: Start,
}

/// The first line of a Codex thread. `None`: another format, an agent of another thread, or a thread started by a program.
pub fn codex_head(line: &[u8]) -> Option<CodexHead> {
    let v: Value = serde_json::from_slice(line).ok()?;
    let p = v.get("payload").filter(|_| v["type"] == "session_meta")?;
    let (id, cwd) = (p["id"].as_str().filter(|i| is_session_id(i))?, p["cwd"].as_str().filter(|c| !c.is_empty())?);
    let source = match &p["source"] {
        Value::Null => "",
        Value::String(s) => s.as_str(),
        _ => return None, // `{ "subagent": … }`
    };
    let by = p["originator"].as_str().unwrap_or("").to_lowercase();
    if matches!(source, "exec" | "mcp") || by.contains("exec") || by.contains("sdk") {
        return None;
    }
    let from = if by.contains("desktop") {
        Start::App
    } else if source == "cli" || by.contains("cli") || by.contains("tui") {
        Start::Terminal
    } else {
        Start::Editor
    };
    Some(CodexHead { id: id.to_string(), cwd: cwd.to_string(), from })
}

/// The names of the threads, from the list Codex keeps: the last line written for a thread counts.
pub fn codex_names(index: &str) -> HashMap<String, String> {
    let name = |l: &str| {
        let v: Value = serde_json::from_str(l).ok()?;
        Some((v["id"].as_str()?.to_string(), v["thread_name"].as_str()?.trim().to_string()))
    };
    index.lines().filter_map(name).collect()
}

// ---------------------------------------------------------------- both

/// The worktree of a project this folder is in, with the folder of that project: `…\X\.claude\worktrees\blue` is `…\X` and `blue`. Anything
/// else is its own project, and "".
pub fn owner_of(cwd: &str) -> (&str, &str) {
    let owner = project_folder(cwd);
    let rest = cwd[owner.len()..].trim_start_matches(['/', '\\']);
    (owner, rest.split(['/', '\\']).filter(|s| !s.is_empty()).nth(2).unwrap_or(""))
}

/// The folders of transcripts that may be about `folder`: its own, those of its worktrees, and the one of its follow-up. Two folders may
/// give the same name, so what is in them is checked too.
pub fn may_hold(slug: &str, folder: &str) -> bool {
    let (slug, own) = (slug.to_ascii_lowercase(), project_slug(folder).to_ascii_lowercase());
    slug.strip_prefix(&own).is_some_and(|rest| rest.is_empty() || rest == "-ai-coordination" || rest.starts_with("--claude-worktrees-"))
}

// ---------------------------------------------------------------- links

/// Every byte but letters, digits and `-_.~` as `%XX`: nothing in a message or a path can change the link around it.
pub fn encode(s: &str) -> String {
    use std::fmt::Write;
    s.bytes().fold(String::with_capacity(s.len() * 2), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

/// A new conversation in this folder, with nothing in it.
pub fn folder_link(ai: Ai, folder: &str) -> String {
    match ai {
        Ai::Claude => format!("claude://code/new?folder={}", encode(folder)),
        Ai::Codex => format!("codex://new?path={}", encode(folder)),
    }
}

/// The same with the message in it, left for the user to send. `None` when there is no message, or when it is too long for a link.
pub fn message_link(ai: Ai, folder: &str, message: &str) -> Option<String> {
    // Counted as the apps do, in UTF-16 units.
    if message.trim().is_empty() || message.encode_utf16().count() > MAX_MESSAGE {
        return None;
    }
    let (text, folder) = (encode(message), encode(folder));
    let link = match ai {
        Ai::Claude => format!("claude://code/new?q={text}&folder={folder}"),
        Ai::Codex => format!("codex://new?prompt={text}&path={folder}"),
    };
    (link.len() < MAX_LINK).then_some(link)
}

/// A thread of Codex in its app. `None` for anything that is not an identifier.
pub fn thread_link(id: &str) -> Option<String> {
    is_session_id(id).then(|| format!("codex://threads/{id}"))
}

// ---------------------------------------------------------------- a line for a terminal

/// The terminal a line is written for: PowerShell on Windows, a plain `sh` elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    PowerShell,
    Sh,
}
impl Shell {
    /// A text between quotation marks that nothing in it can close. PowerShell takes the curly ones for the straight one.
    fn quoted(self, s: &str) -> String {
        match self {
            Shell::PowerShell => format!("'{}'", s.chars().flat_map(|c| std::iter::repeat_n(c, if matches!(c, '\'' | '‘' | '’' | '‚' | '‛') { 2 } else { 1 })).collect::<String>()),
            Shell::Sh => format!("'{}'", s.replace('\'', r"'\''")),
        }
    }
}

/// The line that goes on with a conversation in a terminal: into the folder it was started in, then its program by its full path. `None`
/// when one of them holds a sign that is not seen, or that would end the line: it is pasted by somebody who reads it first.
pub fn resume_line(shell: Shell, ai: Ai, dir: &str, program: &str, id: &str) -> Option<String> {
    let odd = |s: &str| s.trim().is_empty() || s.chars().any(|c| is_hidden(c) || matches!(c, '\u{2028}' | '\u{2029}'));
    if !is_session_id(id) || odd(dir) || odd(program) {
        return None;
    }
    let (dir, program) = (shell.quoted(dir), shell.quoted(program));
    let resume = match ai {
        Ai::Claude => "--resume",
        Ai::Codex => "resume",
    };
    Some(match shell {
        Shell::PowerShell => format!("Set-Location -LiteralPath {dir}; & {program} {resume} {id}"),
        Shell::Sh => format!("cd -- {dir} && {program} {resume} {id}"),
    })
}
