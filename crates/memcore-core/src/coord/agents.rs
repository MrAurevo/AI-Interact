//! The agents people already have, whatever the tool that made them: a file each (Markdown, TOML, JSON, YAML), a folder each, or
//! several in one file. Only the name and the first words of the description are taken: what an agent is told stays in its file.
//! Names and texts only: the disk is read by `src-tauri/src/coord_crew.rs`. A team written in a text is read by `crew`.
use super::folder_words::fold;
use serde_json::Value;

const MAX_NAME: usize = 60;
const MAX_ABOUT: usize = 160;
/// Agents written in one file.
const MAX_IN_ONE: usize = 60;

/// The folder a tool keeps for itself in a project, and its AI.
const TOOLS: [(&str, &str); 20] = [
    (".claude", "Claude"), (".codex", "Codex"), (".gemini", "Gemini"), (".copilot", "Copilot"), (".github", "Copilot"), (".cursor", "Cursor"), (".opencode", "OpenCode"),
    (".roo", "Roo Code"), (".kilo", "Kilo Code"), (".kilocode", "Kilo Code"), (".kiro", "Kiro"), (".qwen", "Qwen"), (".factory", "Factory"), (".windsurf", "Windsurf"),
    (".cline", "Cline"), (".grok", "Grok"), (".junie", "Junie"), (".trae", "Trae"), (".augment", "Augment"), (".amazonq", "Amazon Q"),
];
/// Where the tools keep the agents a person has in every project, from their home folder.
pub const AT_HOME: [(&str, &str); 14] = [
    (".claude/agents", "Claude"), (".codex/agents", "Codex"), (".gemini/agents", "Gemini"), (".copilot/agents", "Copilot"), (".cursor/agents", "Cursor"), (".config/opencode/agents", "OpenCode"),
    (".config/opencode/agent", "OpenCode"), (".config/kilo/agents", "Kilo Code"), (".config/kilo/agent", "Kilo Code"), (".kiro/agents", "Kiro"), (".qwen/agents", "Qwen"), (".factory/droids", "Factory"),
    (".grok/agents", "Grok"), (".agents/agents", ""),
];
/// Files of the project folder that hold several agents, and the AI they are for.
pub const IN_ONE: [(&str, &str); 14] = [
    (".roomodes", "Roo Code"), (".kilocodemodes", "Kilo Code"), ("opencode.json", "OpenCode"), ("opencode.jsonc", "OpenCode"), ("kilo.jsonc", "Kilo Code"), ("agents.json", ""), ("agents.yaml", ""),
    ("agents.yml", ""), ("agents.toml", ""), ("team.json", ""), ("team.yaml", ""), ("team.yml", ""), ("crew.yaml", ""), ("crew.yml", ""),
];

/// The names an AI is known by in people's files, and the one shown.
const AIS: [(&str, &str); 32] = [
    ("claude", "Claude"), ("opus", "Claude"), ("sonnet", "Claude"), ("haiku", "Claude"), ("codex", "Codex"), ("chatgpt", "ChatGPT"), ("gpt", "ChatGPT"), ("openai", "ChatGPT"), ("gemini", "Gemini"),
    ("copilot", "Copilot"), ("cursor", "Cursor"), ("muse", "Muse"), ("grok", "Grok"), ("mistral", "Mistral"), ("deepseek", "DeepSeek"), ("qwen", "Qwen"), ("kimi", "Kimi"), ("windsurf", "Windsurf"),
    ("antigravity", "Antigravity"), ("cline", "Cline"), ("kiro", "Kiro"), ("roo", "Roo Code"), ("kilo", "Kilo Code"), ("opencode", "OpenCode"), ("junie", "Junie"), ("aider", "Aider"), ("llama", "Llama"),
    ("perplexity", "Perplexity"), ("jules", "Jules"), ("devin", "Devin"), ("fable", "Claude"), ("gpt4", "ChatGPT"),
];

/// The words of a name, folded: `Code-Reviewer_2` is `code`, `reviewer`, `2`.
pub(super) fn words(s: &str) -> Vec<String> {
    fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}
/// The same agent, however its name is typed: `Code Reviewer`, `code-reviewer`, `agent code_reviewer`.
pub fn key(name: &str) -> String {
    let w = words(name);
    let w = if w.len() > 1 && matches!(w[0].as_str(), "agent" | "subagent") { &w[1..] } else { &w[..] };
    w.join("-")
}

/// The first AI named in `s` as a whole word.
pub fn ai_of(s: &str) -> Option<&'static str> {
    words(s).iter().find_map(|w| AIS.iter().find(|(n, _)| n == w).map(|(_, ai)| *ai))
}
/// Every AI named in `s`, once each.
pub(super) fn ais_in(s: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for ai in words(s).iter().filter_map(|w| AIS.iter().find(|(n, _)| n == w).map(|(_, ai)| *ai)) {
        if !out.contains(&ai) {
            out.push(ai);
        }
    }
    out
}

/// The name of the one that leads the others: "Orchestrateur", "project-coordinator", "chef de projet", "lead".
pub fn leads(name: &str) -> bool {
    const LEADS: [&str; 12] = ["coordinator", "coordinateur", "coordinatrice", "coordonnateur", "coordonnatrice", "pilote", "pilot", "conductor", "maestro", "supervisor", "superviseur", "chef"];
    let w = words(name);
    w.iter().any(|x| x.starts_with("orchestr") || LEADS.contains(&x.as_str())) || matches!(w.join(" ").as_str(), "lead" | "leader" | "lead ai" | "ai lead" | "team lead" | "project lead" | "lead agent" | "agent lead")
}

/// A job somebody has in a team: the name of an agent often is one.
pub fn is_role(name: &str) -> bool {
    const JOBS: [&str; 132] = [
        "dev", "devs", "developpeur", "developpeuse", "developer", "programmer", "programmeur", "programmeuse", "coder", "codeur", "codeuse", "frontend", "backend", "fullstack", "designer", "concepteur", "conceptrice", "graphiste",
        "architect", "architecte", "tester", "testeur", "testeuse", "qa", "reviewer", "relecteur", "relectrice", "critic", "auditor", "auditeur", "auditrice", "writer", "redacteur", "redactrice", "documentaliste", "documentalist",
        "documenter", "analyst", "analyste", "researcher", "chercheur", "chercheuse", "explorer", "explorateur", "devops", "sre", "debugger", "debogueur", "planner", "planificateur", "planificatrice", "strategist", "stratege",
        "manager", "lead", "leader", "chef", "pilote", "orchestrator", "orchestrateur", "orchestratrice", "coordinator", "coordinateur", "coordinatrice", "supervisor", "superviseur", "integrator", "integrateur", "integratrice",
        "expert", "experte", "specialist", "specialiste", "engineer", "ingenieur", "ingenieure", "technicien", "technicienne", "translator", "traducteur", "traductrice", "scientist", "marketer", "marketeur", "seo", "ux", "ui", "dba",
        "admin", "administrateur", "assistant", "assistante", "agent", "subagent", "builder", "implementer", "implementor", "implementeur", "executor", "worker", "validator", "validateur", "verifier", "verificateur", "optimizer",
        "optimiseur", "maintainer", "mainteneur", "monteur", "narrateur", "scenariste", "animateur", "artist", "artiste", "modeleur", "comptable", "juriste", "avocat", "commercial", "vendeur", "professeur", "tuteur", "tutor", "coach",
        "mentor", "editor", "editeur", "refactorer", "consultant", "secretaire", "correcteur", "correctrice",
    ];
    let w = words(name);
    (w.len() == 1 && matches!(w[0].as_str(), "front" | "back" | "review" | "design" | "conception" | "tests" | "security" | "securite")) || w.iter().any(|x| JOBS.contains(&x.as_str()) || x.starts_with("orchestr"))
        || matches!(w.join(" ").as_str(), "product owner" | "scrum master" | "front end" | "back end" | "full stack")
}

/// A folder made to hold agents, whatever its tool calls them. `own`: it stands in the folder of a tool, where the words that mean
/// something else in a project ("models", "modes") can only mean that.
pub fn is_agents_dir(name: &str, own: bool) -> bool {
    const ANYWHERE: [&str; 21] = [
        "agents", "agent", "subagents", "subagent", "sub agents", "sous agents", "ai agents", "agents ai", "agents ia", "ia agents", "agents d ia", "personas", "persona", "roles", "equipe", "equipe ia", "equipe d ia", "ai team", "team ai",
        "crew", "droids",
    ];
    const IN_A_TOOL: [&str; 18] = [
        "modes", "custom modes", "chatmodes", "chat modes", "role", "team", "teams", "experts", "specialists", "specialistes", "assistants", "models", "modeles", "modeles ia", "modeles d ia", "ia", "workers", "profiles",
    ];
    let w = words(name).join(" ");
    ANYWHERE.contains(&w.as_str()) || (own && IN_A_TOOL.contains(&w.as_str()))
}

/// The AI of a tool's own folder.
pub fn tool(dir: &str) -> Option<&'static str> {
    TOOLS.iter().find(|(d, _)| d.eq_ignore_ascii_case(dir)).map(|(_, ai)| *ai)
}
/// Another hidden folder that may be the one of a tool not known here.
pub fn may_be_tool(dir: &str) -> bool {
    const NOT: [&str; 19] = [
        ".git", ".svn", ".hg", ".vscode", ".vs", ".idea", ".venv", ".cache", ".next", ".nuxt", ".gradle", ".cargo", ".tox", ".mypy_cache", ".pytest_cache", ".terraform", ".husky", ".yarn", ".svelte-kit",
    ];
    (dir.starts_with('.') || dir.to_lowercase().starts_with("_bmad")) && dir.len() > 1 && !NOT.iter().any(|n| n.eq_ignore_ascii_case(dir))
}
/// A folder a tool uses for something else than agents.
pub fn is_other(dir: &str) -> bool {
    const OTHER: [&str; 40] = [
        "commands", "command", "skills", "skill", "rules", "hooks", "hook", "plugins", "plugin", "projects", "output-styles", "worktrees", "todos", "tasks", "plans", "plan", "memory", "agent-memory", "agent-memory-local", "docs", "doc",
        "workflows", "workflow", "prompts", "prompt", "steering", "specs", "spec", "templates", "template", "scripts", "logs", "cache", "settings", "mcp", "sessions", "history", "ide", "statsig", "backups",
    ];
    dir.starts_with('.') || OTHER.iter().any(|o| o.eq_ignore_ascii_case(dir))
}
/// A folder of a tool that may hold one agent under a name of its own (`.claude/dev`). `.github` keeps too many other things.
pub fn may_be_one(tool: &str, dir: &str) -> bool {
    !tool.eq_ignore_ascii_case(".github") && self::tool(tool).is_some() && !is_other(dir)
}
/// A visible folder of the project where agents are kept one level further (`docs/agents`).
pub fn may_hold(dir: &str) -> bool {
    ["docs", "doc", "ai", "ia", ".ai", "prompts", "prompt", "ai-coordination", ".ai-coordination", "coordination", ".coordination", ".agents", "agents", "config"].iter().any(|d| d.eq_ignore_ascii_case(dir))
}

/// The name of a file that may describe an agent, without its endings; `None` when it cannot.
pub fn stem_of(file: &str) -> Option<String> {
    let low = file.to_lowercase();
    let end = [".md", ".markdown", ".mdx", ".mdc", ".txt", ".toml", ".jsonc", ".json", ".yaml", ".yml"].iter().find(|e| low.ends_with(*e))?;
    let mut s = &file[..file.len() - end.len()];
    for more in [".agent", ".chatmode", ".mode", ".persona", ".role", ".subagent", ".prompt"] {
        if s.len() > more.len() && s.to_lowercase().ends_with(more) {
            s = &s[..s.len() - more.len()];
        }
    }
    (!s.is_empty() && !s.starts_with('.') && !s.starts_with('_')).then(|| s.to_string())
}
/// A file that speaks of the folder, or a model to copy: never an agent by itself.
pub fn is_aside(stem: &str) -> bool {
    const ASIDE: [&str; 22] = [
        "readme", "index", "license", "licence", "changelog", "template", "gabarit", "exemple", "example", "claude", "agents", "gemini", "codex", "todo", "notes", "settings", "config", "package", "overview", "contributing", "sommaire", "schema",
    ];
    ASIDE.contains(&words(stem).join("-").as_str())
}
/// The file that says what an agent is, in a folder of its own: the lower, the better.
pub fn main_rank(stem: &str, dir: &str) -> Option<usize> {
    const MAIN: [&str; 15] = ["agent", "role", "persona", "prompt", "system", "instructions", "definition", "profile", "profil", "mission", "fiche", "claude", "agents", "readme", "index"];
    let s = words(stem).join("-");
    if s == words(dir).join("-") { Some(0) } else { MAIN.iter().position(|m| *m == s).map(|i| i + 1) }
}
/// From this rank on, the file may only speak of the folder (`README.md`).
pub const LOOSE: usize = 14;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Def {
    pub name: String,
    /// What it is for, in one short line. Empty when the file does not say.
    pub about: String,
    /// The AI or the model it names.
    pub ai: Option<&'static str>,
    /// The file has the lines that describe an agent, not only a text.
    pub clear: bool,
}

/// One line, without the marks of the page, cut at a word.
pub(super) fn line_of(s: &str, max: usize) -> String {
    let s = s.split("<example>").next().unwrap_or("").replace("\\n", "\n").replace("**", "").replace('`', "");
    let s = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").trim_start_matches(['#', '>', '-', '*', ' ']).split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().filter(|c| !c.is_control()).collect();
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    // A whole sentence is better than a cut one.
    if let Some(i) = [". ", " ; "].iter().filter_map(|p| cut.rfind(p)).max().filter(|i| *i > max / 3) {
        return cut[..i].trim_end_matches('.').to_string();
    }
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).trim_end_matches([',', ';', ':', ' ']))
}
fn def(name: &str, about: &str, ai: Option<&'static str>, clear: bool) -> Option<Def> {
    let name = line_of(name, MAX_NAME);
    (!key(&name).is_empty()).then(|| Def { name, about: line_of(about, MAX_ABOUT), ai, clear })
}

/// The agents a file describes. `stem`: the name it has when it gives none.
pub fn read(file: &str, stem: &str, text: &str) -> Vec<Def> {
    let low = file.to_lowercase();
    let ends = |e: &[&str]| e.iter().any(|x| low.ends_with(x));
    let text = text.trim_start_matches('\u{feff}');
    if ends(&[".toml"]) {
        return toml(text, stem);
    }
    if ends(&[".json", ".jsonc", ".yaml", ".yml", "modes"]) {
        let v = if ends(&[".json", ".jsonc"]) || text.trim_start().starts_with('{') { serde_json::from_str(&plain_json(text)).ok() } else { serde_yaml::from_str::<Value>(text).ok() };
        return v.map(|v| values(&v, stem)).unwrap_or_default();
    }
    let (head, body) = front(text);
    let get = |k: &[&str]| head.as_deref().and_then(|h| k.iter().find_map(|k| value_of(h, k)));
    let (name, about) = (get(&["name", "nom", "title", "titre"]), get(&["description", "role", "rôle", "about"]));
    let clear = head.is_some() && (name.is_some() || about.is_some());
    let ai = get(&["ai", "ia", "tool", "outil", "model", "modele", "modèle"]).and_then(|m| ai_of(&m));
    let about = about.or_else(|| first_words(body)).unwrap_or_default();
    def(name.as_deref().unwrap_or(stem), &about, ai, clear).into_iter().collect()
}

/// The lines between `---` at the top of a Markdown file, and the rest.
fn front(text: &str) -> (Option<String>, &str) {
    let Some(rest) = text.trim_start().strip_prefix("---").and_then(|r| r.split_once('\n')).filter(|(l, _)| l.trim().is_empty()).map(|x| x.1) else { return (None, text) };
    let mut at = 0;
    for l in rest.split_inclusive('\n') {
        if l.trim_end() == "---" {
            return (Some(rest[..at].to_string()), &rest[at + l.len()..]);
        }
        at += l.len();
    }
    (None, text)
}
/// A value of these lines. Read one by one: many real files are not good YAML ("Use when: …" without quotes).
fn value_of(head: &str, key: &str) -> Option<String> {
    let mut lines = head.lines();
    let first = lines.by_ref().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (!l.starts_with([' ', '\t', '-']) && k.trim().eq_ignore_ascii_case(key)).then(|| v.trim().to_string())
    })?;
    let more = || lines.take_while(|l| l.starts_with([' ', '\t']) || l.trim().is_empty()).map(str::trim).collect::<Vec<_>>();
    let v = match first.as_str() {
        ">" | ">-" | ">+" | "|" | "|-" | "|+" | "" => more().join(" "),
        // A text between quotes that goes on.
        v if v.starts_with('"') && !(v.len() > 1 && v.ends_with('"')) => format!("{v} {}", more().join(" ")),
        v => v.to_string(),
    };
    let v = v.trim();
    let v = ['"', '\''].iter().find_map(|q| v.strip_prefix(*q).and_then(|x| x.strip_suffix(*q))).unwrap_or(v).replace("\\\"", "\"").replace("''", "'");
    Some(v.trim().to_string()).filter(|v| !v.is_empty())
}
/// What a text without these lines says first: its "Role:" line, or else its first sentence, or else its title.
fn first_words(body: &str) -> Option<String> {
    let mut title = None;
    let mut first = None;
    for l in super::folder::lines(body).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("<!--") && !l.starts_with("---")).take(40) {
        if let Some(v) = labelled(l, &["role", "mission", "description", "objectif", "goal", "purpose"]) {
            return Some(v);
        }
        if l.starts_with('#') {
            title = title.or_else(|| Some(l.trim_matches(['#', ' ']).to_string()));
        } else if first.is_none() && !l.starts_with(['|', '!', '[']) {
            first = Some(l.to_string());
        }
    }
    first.or(title)
}
/// "**Role**: …", "- Mission : …": what stands after one of these words.
pub(super) fn labelled(line: &str, labels: &[&str]) -> Option<String> {
    let (k, v) = line.trim_start_matches(['-', '*', '+', '•', '#', '>', ' ']).split_once(':')?;
    let (k, v) = (fold(k), v.trim().trim_matches(['*', ' ']));
    (labels.contains(&k.trim_matches(['*', ' ', '_'])) && !v.is_empty()).then(|| v.to_string())
}

/// `name = "…"`, `description = """…"""` at the top of a TOML file, and the tables `[agents.name]` of one that holds several.
fn toml(text: &str, stem: &str) -> Vec<Def> {
    let mut out: Vec<(Option<String>, Option<String>, Option<String>, Option<&'static str>)> = vec![(None, None, None, None)];
    let (mut at, mut skip) = (Some(0), None::<&str>);
    let mut lines = text.lines();
    while let Some(l) = lines.next() {
        let t = l.trim();
        if let Some(q) = skip {
            skip = (!t.contains(q)).then_some(q);
            continue;
        }
        if t.starts_with('[') {
            let name = t.trim_matches(['[', ']', ' ']).strip_prefix("agents.").map(|n| n.trim_matches('"').to_string()).filter(|n| !n.contains('.'));
            at = name.map(|n| {
                out.push((Some(n), None, None, None));
                out.len() - 1
            });
            continue;
        }
        let Some((k, v)) = t.split_once('=').filter(|_| !t.starts_with('#')) else { continue };
        let (k, v) = (k.trim(), v.trim());
        let long = ["\"\"\"", "'''"].into_iter().find(|q| v.starts_with(q));
        let value = match long {
            Some(q) => {
                let rest = &v[3..];
                match rest.split_once(q) {
                    Some((x, _)) => x.to_string(),
                    None => {
                        let mut x = rest.to_string();
                        for m in lines.by_ref() {
                            x.push('\n');
                            if let Some((a, _)) = m.split_once(q) {
                                x.push_str(a);
                                break;
                            }
                            x.push_str(m);
                        }
                        x
                    }
                }
            }
            None => ['"', '\''].iter().find_map(|q| v.strip_prefix(*q).and_then(|x| x.split_once(*q)).map(|x| x.0)).unwrap_or("").to_string(),
        };
        let Some(d) = at.map(|i| &mut out[i]).filter(|_| !value.trim().is_empty()) else { continue };
        match k {
            "name" => d.1 = Some(value),
            "description" | "role" => d.2 = d.2.take().or(Some(value)),
            "model" | "ai" | "tool" => d.3 = d.3.or_else(|| ai_of(&value)),
            _ => {}
        }
    }
    let first = out.remove(0);
    let one = (first.1.is_some() || first.2.is_some()).then(|| def(first.1.as_deref().unwrap_or(stem), first.2.as_deref().unwrap_or(""), first.3, true)).flatten();
    one.into_iter().chain(out.into_iter().filter_map(|(k, name, about, ai)| def(name.or(k).as_deref()?, &about.unwrap_or_default(), ai, true))).take(MAX_IN_ONE).collect()
}

/// JSON as some tools write it: with comments, and a comma after the last item.
fn plain_json(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let (mut out, mut i, mut quoted) = (String::with_capacity(text.len()), 0, false);
    while i < c.len() {
        match c[i] {
            '\\' if quoted => {
                out.push(c[i]);
                i += 1;
                out.extend(c.get(i));
            }
            '"' => {
                quoted = !quoted;
                out.push('"');
            }
            '/' if !quoted && c.get(i + 1) == Some(&'/') => {
                while i + 1 < c.len() && c[i + 1] != '\n' {
                    i += 1;
                }
            }
            '/' if !quoted && c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 1;
            }
            ',' if !quoted && c[i + 1..].iter().find(|x| !x.is_whitespace()).is_some_and(|x| matches!(x, '}' | ']')) => {}
            x => out.push(x),
        }
        i += 1;
    }
    out
}
/// One agent, or a list or a table of them under the usual names.
fn values(v: &Value, stem: &str) -> Vec<Def> {
    const MANY: [&str; 11] = ["agents", "agent", "customModes", "modes", "subagents", "roles", "team", "crew", "members", "personas", "equipe"];
    if let Some(all) = MANY.iter().find_map(|k| v.get(k).filter(|x| x.is_object() || x.is_array())) {
        return many(all);
    }
    if let Some(d) = one_value(v, None) {
        return vec![d];
    }
    // A table of agents and nothing around it: `{ "dev": { "description": … } }`.
    let bare = IN_ONE.iter().any(|(f, _)| stem_of(f).is_some_and(|s| s == stem)) && v.as_object().is_some_and(|o| o.values().all(Value::is_object));
    let all = if bare { many(v) } else { Vec::new() };
    if all.is_empty() { one_value(v, Some(stem)).into_iter().collect() } else { all }
}
fn many(v: &Value) -> Vec<Def> {
    let out: Vec<Option<Def>> = match v {
        Value::Array(a) => a.iter().map(|x| x.as_str().and_then(|s| def(s, "", None, true)).or_else(|| one_value(x, None))).collect(),
        Value::Object(o) => o.iter().map(|(k, x)| x.as_str().and_then(|s| def(k, s, None, true)).or_else(|| one_value(x, Some(k)))).collect(),
        _ => Vec::new(),
    };
    out.into_iter().flatten().take(MAX_IN_ONE).collect()
}
/// `name`: the one it has from where it stands.
fn one_value(v: &Value, name: Option<&str>) -> Option<Def> {
    let get = |k: &[&str]| k.iter().find_map(|k| v.get(k).and_then(Value::as_str)).filter(|s| !s.trim().is_empty());
    let about = get(&["description", "role", "whenToUse", "roleDefinition", "goal", "mission"]);
    // Something that says what it is for, or what it is told: any other object is not an agent.
    about.or_else(|| get(&["prompt", "system", "instructions", "developer_instructions", "backstory", "model"]))?;
    let own = get(&["name", "nom", "slug", "id"]);
    def(own.or(name)?, about.unwrap_or(""), get(&["ai", "ia", "tool", "model"]).and_then(ai_of), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(file: &str, text: &str) -> Def {
        let d = read(file, &stem_of(file).unwrap(), text);
        assert_eq!(d.len(), 1, "{file}: {d:?}");
        d[0].clone()
    }

    #[test]
    fn an_agent_is_read_from_the_form_of_every_tool() {
        for (file, text) in [
            ("dev.md", "---\nname: dev\ndescription: Writes the code\nmodel: sonnet\n---\nYou are…"),
            ("dev.md", "---\r\nname: \"dev\"\r\ndescription: 'Writes the code'\r\n---\r\nsecret"),
            ("dev.agent.md", "---\ndescription: |\n  Writes the code\n  and more\nname: dev\n---\n"),
            ("dev.toml", "# mine\nname = \"dev\"\ndescription = \"Writes the code\"\ndeveloper_instructions = \"\"\"\nname = \"trap\"\n\"\"\"\n"),
            ("dev.toml", "description = \"\"\"\nWrites the code\n\"\"\"\nname = 'dev'\n[mcp_servers.x]\nname = \"other\"\n"),
            ("dev.json", "{ // mine\n \"name\": \"dev\", \"description\": \"Writes the code\", \"url\": \"http://x\", }"),
            ("x.yaml", "name: dev\ndescription: Writes the code\n"),
        ] {
            let d = one(file, text);
            assert_eq!((d.name.as_str(), d.about.trim_end_matches(" and more"), d.clear), ("dev", "Writes the code", true), "{text}");
        }
    }

    #[test]
    fn a_description_that_is_not_good_yaml_is_read_all_the_same() {
        let d = one("x.md", "---\nname: code-reviewer\ndescription: Use this agent when: the code is written. Examples: <example>Context: \"a: b\"</example>\ntools: Read\n---\n");
        assert_eq!((d.name.as_str(), d.about.as_str()), ("code-reviewer", "Use this agent when: the code is written. Examples:"));
        let long = one("x.md", &format!("---\nname: a\ndescription: {} end. {}\n---\n", "word ".repeat(20), "more ".repeat(60)));
        assert!(long.about.ends_with("end") && long.about.chars().count() <= 160, "{}", long.about);
    }

    #[test]
    fn a_plain_text_gives_its_name_and_its_first_words() {
        let d = one("Concepteur.md", "# Concepteur\n\nTu conçois les **écrans**.\n\nLe reste.");
        assert_eq!((d.name.as_str(), d.about.as_str(), d.clear), ("Concepteur", "Tu conçois les écrans.", false));
        assert_eq!(one("dev.txt", "Bonjour\n- **Rôle** : coder l'app\n").about, "coder l'app");
        assert_eq!(one("dev.md", "").about, "");
    }

    #[test]
    fn several_agents_in_one_file() {
        let names = |f: &str, t: &str| read(f, &stem_of(f).unwrap_or(f.to_string()), t).into_iter().map(|d| format!("{}={}", d.name, d.about)).collect::<Vec<_>>();
        assert_eq!(names(".roomodes", "customModes:\n  - slug: dev\n    name: Dev\n    roleDefinition: Codes\n  - slug: qa\n    description: Tests\n"), ["Dev=Codes", "qa=Tests"]);
        assert_eq!(names(".roomodes", "{\"customModes\":[{\"slug\":\"dev\",\"roleDefinition\":\"Codes\"}]}"), ["dev=Codes"]);
        assert_eq!(names("opencode.jsonc", "{\"$schema\":\"x\",\"agent\":{\"review\":{\"description\":\"Reads\"},\"x\":{\"mode\":1}}}"), ["review=Reads"]);
        assert_eq!(names("agents.yaml", "dev:\n  role: Codes\nqa:\n  role: Tests\n"), ["dev=Codes", "qa=Tests"]);
        assert_eq!(names("agents.toml", "[agents.dev]\ndescription = \"Codes\"\n[agents.qa]\ndescription = \"Tests\"\n"), ["dev=Codes", "qa=Tests"]);
        // Something else under a name that is ours.
        assert!(names("package.json", "{\"name\":\"app\",\"version\":\"1\"}").is_empty());
        assert!(names("opencode.json", "{\"theme\":\"dark\"}").is_empty());
        assert!(names("x.yaml", "- a\n- b: [").is_empty());
    }

    #[test]
    fn folders_and_files_are_told_apart_by_their_names() {
        for d in ["agents", "Sub-Agents", "sous_agents", "Équipe", "droids", "personas"] {
            assert!(is_agents_dir(d, false), "{d}");
        }
        assert!(!is_agents_dir("models", false) && is_agents_dir("modèles d'IA", true) && !is_agents_dir("src", true));
        assert_eq!((tool(".claude"), tool(".CODEX"), tool("src")), (Some("Claude"), Some("Codex"), None));
        assert!(may_be_one(".claude", "concepteur") && !may_be_one(".claude", "commands") && !may_be_one(".github", "workflows") && !may_be_one(".foo", "dev"));
        assert!(may_be_tool(".zed") && !may_be_tool(".git") && !may_be_tool("src"));
        assert_eq!(stem_of("front.agent.md").as_deref(), Some("front"));
        assert!(stem_of("run.py").is_none() && stem_of("_template.md").is_none() && stem_of(".md").is_none());
        assert!(is_aside("README") && is_aside("CLAUDE") && !is_aside("dev"));
        assert!(main_rank("dev", "Dev") == Some(0) && main_rank("AGENT", "dev") < main_rank("README", "dev") && main_rank("notes", "dev").is_none());
    }

    #[test]
    fn names_say_who_leads_and_which_ai() {
        for n in ["Orchestrateur", "project-orchestrator", "chef de projet", "Coordinateur", "lead", "Pilote"] {
            assert!(leads(n), "{n}");
        }
        for n in ["tech-lead", "dev", "Codex", "leadership notes"] {
            assert!(!leads(n), "{n}");
        }
        assert!(is_role("senior-backend") && is_role("Développeuse") && is_role("front") && !is_role("workflow") && !is_role("architecture"));
        assert_eq!((ai_of("claude-opus-5"), ai_of("gpt-5"), ai_of("gemini-2.5-pro"), ai_of("inherit")), (Some("Claude"), Some("ChatGPT"), Some("Gemini"), None));
        assert_eq!(ais_in("Codex then Claude (opus)"), ["Codex", "Claude"]);
        assert_eq!((key("Code_Reviewer"), key("agent code reviewer"), key("Agent")), ("code-reviewer".into(), "code-reviewer".into(), "agent".into()));
    }
}
