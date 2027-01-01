//! Tests of `coord_crew.rs`: a child of `coord::tests`, for its helpers. Very different ways to set a team up, in a temporary folder.
use super::*;
use crate::coord::crew::{crew_of, Also};
use memcore_core::coord::crew::Crew;

fn put(p: PathBuf, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}
/// An agent as the tools write it. What it is told must never leave its file.
fn md(name: &str, about: &str) -> String {
    format!("---\nname: {name}\ndescription: {about}\ntools: Read\n---\n\nSECRET-BODY of {name}\n")
}
fn plain(p: PathBuf) -> PathBuf {
    strip_verbatim(fs::canonicalize(p).unwrap()).unwrap()
}
/// A project with these files, and what is found there.
fn found(files: &[(&str, &str)]) -> Crew {
    let t = tempfile::tempdir().unwrap();
    let base = plain(t.path().to_path_buf());
    for (f, text) in files {
        put(base.join(f), text);
    }
    let c = crew_of(Some(&base), &Also::default(), None, &[], &Privacy::default());
    assert!(!serde_json::to_string(&c).unwrap().contains("SECRET-BODY"), "{c:?}");
    c
}
/// "Claude* [dev, qa?] | Codex []": the AIs, the lead marked, then their agents, those not ticked marked. The agents of nobody are
/// under the one that leads, where the form puts them (`ownerOf` in `ui/coordination/crew.js`).
fn short(c: &Crew) -> String {
    let lead = c.ais.iter().find(|a| a.lead).map_or("", |a| a.name.as_str());
    let owner = |ai: &str| if ai.is_empty() { lead.to_string() } else { ai.to_string() };
    let of = |ai: &str| {
        let mut n: Vec<String> = c.agents.iter().filter(|a| owner(&a.ai) == ai).map(|a| format!("{}{}", a.name, if a.on { "" } else { "?" })).collect();
        n.sort();
        n.join(", ")
    };
    let mut out: Vec<String> = c.ais.iter().map(|a| format!("{}{} [{}]", a.name, if a.lead { "*" } else { "" }, of(&a.name))).collect();
    let mut rest: Vec<String> = c.agents.iter().map(|a| owner(&a.ai)).filter(|ai| !c.ais.iter().any(|x| x.name == *ai)).collect();
    rest.sort();
    rest.dedup();
    out.extend(rest.iter().map(|ai| format!("({ai}) {}", of(ai))));
    out.join(" | ")
}

#[test]
fn a_folder_of_agents_of_claude() {
    let (dev, qa, ui) = (md("dev", "Codes"), md("testeur", "Tests"), md("ui-designer", "Screens"));
    let c = found(&[(".claude/agents/dev.md", &dev), (".claude/agents/qa.md", &qa), (".claude/agents/web/ui.md", &ui), (".claude/agents/README.md", "how"), (".claude/agents/notes-de-travail.md", "x"), (".claude/commands/go.md", "x"), (".claude/settings.json", "{}")]);
    assert_eq!(short(&c), "Claude* [dev, notes-de-travail?, testeur, ui-designer]");
    let d = c.agents.iter().find(|a| a.name == "dev").unwrap();
    assert_eq!((d.about.as_str(), d.from.replace('\\', "/").as_str(), d.scope), ("Codes", ".claude/agents/dev.md", "project"));
}

#[test]
fn a_folder_for_each_agent_under_any_name() {
    for top in [".claude", ".claude/modèles d'IA", ".claude/agents"] {
        let at = |f: &str| format!("{top}/{f}");
        let files = [(at("dev/consignes.md"), "# Dev\nTu codes."), (at("dev/memoire.md"), "x"), (at("concepteur/CLAUDE.md"), "Tu conçois."), (at("architecte/AGENT.md"), "**Rôle** : les plans")];
        let mut all: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        all.extend([(".claude/skills/pdf/SKILL.md", "---\nname: pdf\ndescription: x\n---\n"), (".claude/commands/dev/go.md", "x"), (".claude/references/api.md", "x")]);
        let c = found(&all);
        assert_eq!(short(&c), "Claude* [architecte, concepteur, dev]", "{top}");
        assert_eq!(c.agents.iter().find(|a| a.name == "architecte").unwrap().about, "les plans");
    }
}

#[test]
fn each_tool_keeps_its_own_agents() {
    let (a, b) = (md("dev", "Codes"), md("reviewer", "Reads"));
    let c = found(&[
        (".claude/agents/dev.md", &a), (".claude/agents/orchestrator.md", &md("orchestrator", "Shares the work")), (".codex/agents/review.toml", "name = \"review\"\ndescription = \"Reads\"\ndeveloper_instructions = \"SECRET-BODY\"\n"),
        (".gemini/agents/reviewer.md", &b), (".github/agents/docs.agent.md", "---\ndescription: Writes the docs\n---\nSECRET-BODY"), (".github/workflows/ci.yml", "name: ci\n"), (".factory/droids/qa.md", &md("qa", "Tests")),
        (".kiro/agents/planner.json", "{\"name\":\"planner\",\"description\":\"Plans\",\"prompt\":\"SECRET-BODY\"}"), (".roomodes", "customModes:\n- slug: arch\n  name: Architect\n  roleDefinition: Designs\n"),
        ("opencode.json", "{\"agent\":{\"fixer\":{\"description\":\"Fixes\",\"prompt\":\"SECRET-BODY\"}}}"), (".newtool/agents/scout.md", &md("scout", "Looks")),
    ]);
    let s = short(&c);
    assert!(s.starts_with("Claude* [dev, orchestrator, scout] | "), "the AI with the orchestrator leads, and has the agents of nobody: {s}");
    for x in ["Codex [review]", "Gemini [reviewer]", "Copilot [docs]", "Factory [qa]", "Kiro [planner]", "Roo Code [Architect]", "OpenCode [fixer]"] {
        assert!(s.contains(x), "{x}: {s}");
    }
}

#[test]
fn agents_beside_the_code_and_code_that_is_called_agents() {
    assert_eq!(short(&found(&[("agents/dev.md", &md("dev", "x")), ("agents/lea.md", "Elle dessine."), ("agents/run.py", "x"), ("docs/agents/testeur.md", "x"), ("docs/agents/how-it-works.md", "x")])), "() dev, how-it-works?, lea?, testeur");
    assert_eq!(short(&found(&[("agents/base.py", "x"), ("agents/config.json", "{\"model\":1}"), ("roles/nginx/README.md", "x"), ("roles/nginx/tasks/main.yml", "- name: x\n"), ("src/agents/prompt.md", "x"), ("models/user.md", "x")])), "");
}

#[test]
fn a_team_written_in_the_texts_the_ais_read() {
    let c = found(&[("CLAUDE.md", "# Jeu\n\nVoir @docs/organisation.md\n"), ("docs/organisation.md", "## Équipe\n- **Orchestrateur** : Claude\n- **Dev** : code\n- **Concepteur** : écrans\n- **Relecteur** : Codex\n"), ("README.md", "## Team\n- Bob : boss\n")]);
    assert_eq!(short(&c), "Claude* [Concepteur, Dev] | Codex []");
    assert_eq!(c.ais[1].role.as_deref(), Some("Relecteur"));
    assert_eq!(short(&found(&[("AGENTS.md", "# Agents\n\n| Agent | Mission |\n|---|---|\n| dev | code |\n| qa | tests |\n")])), "() dev, qa");
    assert_eq!(short(&found(&[("GEMINI.md", "You are the orchestrator.\n"), ("agents/dev.md", &md("dev", "x"))])), "Gemini* [dev]");
    // The same agents in a file and in the text: once.
    assert_eq!(short(&found(&[("CLAUDE.md", "## Sous-agents\n- `dev` : code\n- `qa` : tests\n"), (".claude/agents/dev.md", &md("dev", "x")), (".claude/agents/qa.md", &md("qa", "x"))])), "Claude* [dev, qa]");
}

#[test]
fn files_and_folders_of_the_user_wherever_they_are() {
    let t = tempfile::tempdir().unwrap();
    let (base, out) = (plain(t.path().to_path_buf()).join("jeu"), plain(t.path().to_path_buf()).join("ailleurs"));
    put(base.join("main.rs"), "x");
    put(out.join("mon suivi.md"), "## Qui fait quoi\n| IA | Rôle |\n|---|---|\n| Claude | Orchestrateur |\n| Codex | Tests |\n\n| Tâche | Qui | État |\n|---|---|---|\n| x | Codex | fait |\n");
    put(out.join("mes agents/dev.md"), &md("dev", "Codes"));
    put(out.join("mes agents/léa.md"), "Elle dessine.");
    put(out.join("autre/.claude/agents/qa.md"), &md("qa", "Tests"));
    let p = |x: &str| vec![out.join(x).to_string_lossy().into_owned()];
    let of = |also: Also| short(&crew_of(Some(&base), &also, None, &[], &Privacy::default()));
    assert_eq!(of(Also::default()), "");
    assert_eq!(of(Also { files: p("mon suivi.md"), ..Also::default() }), "Claude* [] | Codex []");
    assert_eq!(of(Also { files: p("mon suivi.md"), agent_dirs: p("mes agents"), ..Also::default() }), "Claude* [dev, léa?] | Codex []");
    assert_eq!(of(Also { dirs: p("mes agents"), ..Also::default() }), "() dev", "a folder followed for its texts: only what is surely an agent");
    assert_eq!(of(Also { agent_dirs: p("autre"), ..Also::default() }), "Claude* [qa]");
    assert_eq!(of(Also { agent_dirs: p("autre/.claude"), ..Also::default() }), "Claude* [qa]");
    assert_eq!(of(Also { agent_dirs: p("autre/.claude/agents"), ..Also::default() }), "Claude* [qa]");
    assert_eq!(of(Also { files: p("autre/.claude/agents/qa.md"), ..Also::default() }), "Claude* [qa]");
    assert_eq!(of(Also { agent_dirs: p("rien"), files: p("rien.md"), ..Also::default() }), "");
}

#[test]
fn the_agents_of_every_project_are_offered_and_not_taken() {
    let t = tempfile::tempdir().unwrap();
    let (base, home) = (plain(t.path().to_path_buf()).join("jeu"), plain(t.path().to_path_buf()).join("moi"));
    put(base.join(".claude/agents/dev.md"), &md("dev", "Of the project"));
    put(home.join(".claude/agents/dev.md"), &md("dev", "Mine"));
    put(home.join(".claude/agents/relecteur.md"), &md("relecteur", "Reads"));
    put(home.join(".codex/agents/x.toml"), "name = \"x\"\ndescription = \"y\"\n");
    put(home.join(".claude/projects/secret/notes.md"), "SECRET-BODY");
    let c = crew_of(Some(&base), &Also::default(), Some(&home), &[], &Privacy::default());
    assert_eq!(short(&c), "Claude* [dev, relecteur?] | (Codex) x?");
    assert_eq!(c.agents[0].about, "Of the project");
    assert_eq!((c.agents[1].scope, c.agents[1].from.replace('\\', "/").as_str()), ("user", "~/.claude/agents/relecteur.md"));
    // One that the project speaks of is one of its own.
    put(base.join("CLAUDE.md"), "## Agents\n- relecteur : relit tout\n");
    assert_eq!(short(&crew_of(Some(&base), &Also::default(), Some(&home), &[], &Privacy::default())), "Claude* [dev, relecteur] | (Codex) x?");
}

#[test]
fn forbidden_places_stay_out_and_nothing_is_touched() {
    let t = tempfile::tempdir().unwrap();
    let base = plain(t.path().to_path_buf());
    put(base.join(".claude/agents/dev.md"), &md("dev", "x"));
    put(base.join("prive/agents/espion.md"), &md("espion", "x"));
    put(base.join("prive/suivi.md"), "## Équipe\n- Dev : x\n");
    let denied = denied_comps(&[base.join("prive").to_string_lossy().into_owned()]);
    let before = hashes(&base);
    let also = Also { files: vec![base.join("prive/suivi.md").to_string_lossy().into_owned()], agent_dirs: vec![base.join("prive/agents").to_string_lossy().into_owned()], ..Also::default() };
    assert_eq!(short(&crew_of(Some(&base), &also, None, &denied, &Privacy::default())), "Claude* [dev]");
    assert_eq!(before, hashes(&base));
    let all = denied_comps(&[base.join(".claude").to_string_lossy().into_owned(), base.join("prive").to_string_lossy().into_owned()]);
    assert_eq!(short(&crew_of(Some(&base), &also, None, &all, &Privacy::default())), "");
}

#[test]
fn a_very_large_collection_stays_bounded() {
    let t = tempfile::tempdir().unwrap();
    let base = plain(t.path().to_path_buf());
    for i in 0..450 {
        put(base.join(format!(".claude/agents/a{i}.md")), &md(&format!("agent-{i}"), "x"));
    }
    let c = crew_of(Some(&base), &Also::default(), None, &[], &Privacy::default());
    assert!(c.more && c.agents.len() == 120, "{}", c.agents.len());
}
