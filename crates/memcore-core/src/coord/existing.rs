//! What a project may already have to make several AIs work together, whoever set it up: the rule files each AI reads by itself,
//! and the follow-up documents people keep beside them. Names only: the disk is read by `src-tauri/src/coord_look.rs`.
use super::folder;

/// A file or a folder an AI reads by itself, from the project folder, and the AI it is for ("" = several).
/// They are named to the user; the files are opened only to find the team they describe (`crew`).
pub const RULES: [(&str, &str); 21] = [
    ("CLAUDE.md", "Claude"),
    (".claude/CLAUDE.md", "Claude"),
    (".claude/rules", "Claude"),
    ("AGENTS.md", ""),
    ("AGENT.md", ""),
    ("CODEX.md", "Codex"),
    ("GEMINI.md", "Gemini"),
    (".github/copilot-instructions.md", "Copilot"),
    (".cursor/rules", "Cursor"),
    (".cursorrules", "Cursor"),
    (".windsurf/rules", "Windsurf"),
    (".windsurfrules", "Windsurf"),
    (".clinerules", "Cline"),
    (".roo/rules", "Roo Code"),
    (".roorules", "Roo Code"),
    (".junie/guidelines.md", "Junie"),
    (".kiro/steering", "Kiro"),
    (".aider.conf.yml", "Aider"),
    ("CONVENTIONS.md", ""),
    ("memory-bank", ""),
    (".ai/rules", ""),
];

/// Names that say "several people or AIs follow this work": one is enough.
const STRONG: [&str; 8] = ["tasks.md", "handoff.md", "handover.md", "locks.json", "mission.md", "regles.md", "coordination.md", "binome.md"];
/// Names found in any project: they count only when several are together, or beside a strong one.
const WEAK: [&str; 16] = [
    "progress.md", "decisions.md", "review.md", "plan.md", "todo.md", "status.md", "roadmap.md", "deployment.md", "codex.md", "bilan.md", "risques.md", "integration.md", "reprise.md",
    "notes.md", "journal.md", "context.md",
];
const WEAK_ENOUGH: usize = 3;

/// A follow-up document this module knows.
pub fn is_known(name: &str) -> bool {
    let low = name.to_lowercase();
    is_strong(name) || WEAK.contains(&low.as_str())
}
fn is_strong(name: &str) -> bool {
    STRONG.contains(&name.to_lowercase().as_str()) || folder::of_one(name).is_some()
}
/// These names, found in one folder, look like the follow-up of a shared work.
pub fn is_followed(names: &[String]) -> bool {
    names.iter().any(|n| is_strong(n)) || names.iter().filter(|n| is_known(n)).count() >= WEAK_ENOUGH
}

/// The name of a text without its ending, in lower case; `None` when it is not one.
fn text_stem(name: &str) -> Option<String> {
    const TEXT: [&str; 9] = [".md", ".markdown", ".mdx", ".txt", ".text", ".rst", ".adoc", ".org", ".mdc"];
    let low = name.to_lowercase();
    TEXT.iter().find_map(|e| low.strip_suffix(e)).filter(|s| !s.is_empty() && !s.starts_with('.')).map(String::from)
}
/// What is followed in a folder the user gave whole: every text, whatever it is about.
pub fn is_followed_whole(name: &str) -> bool {
    text_stem(name).is_some() || is_known(name)
}
/// A text the user may already share between AIs, whatever its name: offered by name, and opened only once the user ticked it.
pub fn is_text(name: &str) -> bool {
    const OTHER: [&str; 15] = ["readme", "license", "licence", "copying", "changelog", "changes", "contributing", "contributors", "security", "code_of_conduct", "code-of-conduct", "notice", "authors", "third-party-notices", "requirements"];
    let Some(stem) = text_stem(name) else { return false };
    !OTHER.iter().any(|o| stem == *o || stem.strip_prefix(o).is_some_and(|r| r.starts_with(['.', '-', '_'])))
}

/// A folder that is never looked at: hidden, or made by a tool.
pub fn is_skipped(dir: &str) -> bool {
    const HIDDEN_BUT_SEEN: [&str; 4] = [".ai", ".agents", ".coordination", ".ai-coordination"];
    const MADE: [&str; 12] = ["node_modules", "target", "build", "dist", "vendor", "venv", "out", "bin", "obj", "__pycache__", "$recycle.bin", "system volume information"];
    let low = dir.to_lowercase();
    (low.starts_with('.') && !HIDDEN_BUT_SEEN.contains(&low.as_str())) || MADE.contains(&low.as_str())
}

/// A mission somebody may go on with. `unknown`: it is there, but its documents do not say where it stands.
pub fn is_open(state: &str) -> bool {
    !matches!(state, "closed" | "cancelled")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn one_clear_name_is_enough_and_common_ones_are_not() {
        assert!(is_followed(&v(&["TASKS.md"])));
        assert!(is_followed(&v(&["Handoff.md"])), "whatever the case");
        assert!(is_followed(&v(&["MISSION-CODEX.md"])));
        assert!(!is_followed(&v(&["TODO.md", "ROADMAP.md"])), "any project has these");
        assert!(is_followed(&v(&["TODO.md", "STATUS.md", "DECISIONS.md"])));
        assert!(!is_followed(&v(&["README.md", "LICENSE", "CHANGELOG.md", "MISSION-.md"])));
        assert!(!is_followed(&[]));
    }

    #[test]
    fn any_text_may_be_shared_and_those_about_the_project_are_not_offered() {
        for n in ["Suivi IA.md", "agent.md", "plan.txt", "Deux IA.MD", "readmeplan.md"] {
            assert!(is_text(n), "{n}");
        }
        for n in ["README.md", "readme.fr.md", "LICENSE.txt", "CHANGELOG.md", "requirements.txt", "main.rs", ".md", "data.csv", "photo.png"] {
            assert!(!is_text(n), "{n}");
        }
        // In a folder given whole, every text counts, and the follow-up documents that are not one.
        for (n, yes) in [("README.md", true), ("agent.txt", true), ("LOCKS.json", true), (".md", false), (".hidden.md", false), ("data.json", false), ("photo.png", false)] {
            assert_eq!(is_followed_whole(n), yes, "{n}");
        }
    }

    #[test]
    fn folders_of_tools_are_skipped_and_those_of_ais_are_not() {
        for d in [".git", ".venv", "node_modules", "Target", "dist"] {
            assert!(is_skipped(d), "{d}");
        }
        for d in ["docs", "AI-Coordination", ".ai", ".agents", "src"] {
            assert!(!is_skipped(d), "{d}");
        }
    }

    #[test]
    fn every_rule_is_a_plain_relative_path() {
        for (p, _) in RULES {
            assert!(!p.starts_with('/') && !p.contains("..") && !p.contains('\\') && !p.contains(':'), "{p}");
        }
    }

    #[test]
    fn a_finished_mission_is_not_offered() {
        assert!(!is_open("closed") && !is_open("cancelled"));
        assert!(is_open("doing") && is_open("unknown") && is_open("decision"));
    }
}
