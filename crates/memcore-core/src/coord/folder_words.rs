//! Words looked for in the documents of a coordination folder. They are written in French or in English, as the app is, and
//! both are understood, with the status codes.
use regex::Regex;
use std::sync::OnceLock;

/// Lower case, accents and typographic marks folded: "Clôturée" and "cloturee" are the same word.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'î' | 'ï' | 'í' => out.push('i'),
            'ô' | 'ö' | 'ó' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
            'ç' => out.push('c'),
            'œ' => out.push_str("oe"),
            '’' => out.push('\''),
            '*' | '`' => {}
            '\u{a0}' | '\u{202f}' => out.push(' '),
            // An accent written as a mark of its own, after its letter.
            '\u{300}'..='\u{36f}' => {}
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

/// A lot state as written in a table: the words of the owner's rules, or a status code. What follows a mark ("Bloquée : disque
/// plein") is a comment; any other word after it makes the state unknown rather than guessed.
pub fn lot_state(cell: &str) -> &'static str {
    const WORDS: [(&str, &str); 61] = [
        ("terminee (a controler)", "delivered"), ("termine (a controler)", "delivered"),
        ("attribuee", "assigned"), ("attribue", "assigned"), ("prise en charge", "accepted"), ("pris en charge", "accepted"),
        ("en cours", "doing"), ("en attente", "waiting"), ("en relecture", "review"),
        ("corrections demandees", "changes"), ("correction demandee", "changes"),
        ("bloquee", "blocked"), ("bloque", "blocked"), ("decision necessaire", "decision"), ("decision attendue", "decision"),
        ("terminee", "delivered"), ("termine", "delivered"), ("validee", "validated"), ("valide", "validated"),
        ("cloturee", "closed"), ("cloture", "closed"), ("annulee", "cancelled"), ("annule", "cancelled"),
        ("assigned", "assigned"), ("taken on", "accepted"), ("accepted", "accepted"), ("in progress", "doing"),
        ("waiting for review", "review"), ("in review", "review"), ("under review", "review"),
        ("waiting for approval", "decision"), ("waiting for a decision", "decision"), ("waiting", "waiting"), ("on hold", "waiting"),
        ("changes requested", "changes"), ("change requested", "changes"), ("corrections requested", "changes"), ("changes needed", "changes"),
        ("decision needed", "decision"), ("decision required", "decision"), ("decision awaited", "decision"),
        ("finished", "delivered"), ("done", "delivered"), ("delivered", "delivered"), ("closed", "closed"), ("canceled", "cancelled"),
        ("in_progress/accepted", "accepted"), ("in_progress/changes", "changes"), ("in_progress/validated", "validated"),
        ("waiting_review/delivered", "delivered"), ("ready/assigned", "assigned"), ("planned/waiting", "waiting"),
        ("ready", "assigned"), ("planned", "waiting"), ("in_progress", "doing"), ("waiting_review", "review"), ("waiting_approval", "decision"),
        ("blocked", "blocked"), ("completed", "closed"), ("cancelled", "cancelled"), ("validated", "validated"),
    ];
    let c = fold(cell).replace(" / ", "/");
    WORDS
        .iter()
        .find(|(w, _)| c.strip_prefix(w).is_some_and(ends_there))
        .map_or("unknown", |(_, s)| s)
}
/// Nothing more, or a mark and a comment.
fn ends_there(rest: &str) -> bool {
    let r = rest.trim_start();
    r.is_empty() || r.starts_with([':', ',', '.', ';', '(', '|', '—', '–']) || r.starts_with("- ")
}

/// The same in the state column of a coordination, where "to do" can only be a state: anywhere else it begins many a sentence.
pub fn row_state(cell: &str) -> &'static str {
    let c = fold(cell);
    match lot_state(cell) {
        "unknown" if ["a faire", "to do", "todo"].iter().any(|w| c.strip_prefix(w).is_some_and(ends_there)) => "waiting",
        s => s,
    }
}

/// What a column of the lot table holds, from its heading.
pub fn column(head: &str) -> Option<&'static str> {
    let h = fold(head);
    let is = |list: &[&str]| list.iter().any(|w| h.starts_with(w));
    if is(&["lot"]) || matches!(h.as_str(), "task" | "tasks" | "task id") {
        Some("lot")
    } else if is(&["responsable", "responsible", "owner", "assignee", "in charge"]) {
        Some("owner")
    } else if is(&["resultat", "result", "expected result", "outcome"]) {
        Some("result")
    } else if is(&["fichier", "file", "reserved file"]) {
        Some("files")
    } else if is(&["depend"]) {
        Some("depends")
    } else if is(&["verification", "controle", "check", "final check"]) {
        Some("check")
    } else if is(&["etat", "state", "statut", "status"]) {
        Some("state")
    } else if is(&["poids", "weight"]) {
        Some("weight")
    } else if is(&["phase", "etape"]) {
        Some("phase")
    } else if h == "ia" || h == "ai" || is(&["participant"]) {
        Some("ai")
    } else if is(&["role"]) {
        Some("role")
    } else {
        None
    }
}
/// The same, with the words people use instead of the ones the message asks for: "Tâche | Qui | État".
pub fn loose_column(head: &str) -> Option<&'static str> {
    column(head).or_else(|| match fold(head).as_str() {
        "tache" | "taches" | "travail" | "work" => Some("task"),
        "qui" | "who" | "agent" | "agents" | "assigne a" | "assigned to" => Some("who"),
        _ => None,
    })
}

struct W {
    level: Regex,
    lead: Regex,
    team: Regex,
    project: Regex,
    blocker: Regex,
    replaces: Regex,
}
fn w() -> &'static W {
    static R: OnceLock<W> = OnceLock::new();
    R.get_or_init(|| {
        let re = |s: &str| Regex::new(s).unwrap();
        W {
            level: re(r"(?i)\b(?:niveau|level)\s*:\s*\**\s*(simple|standard|avanc|advanced)"),
            lead: re(r"(?i)^[\s>*-]*(?:orchestrat(?:eur|rice|or)|pilote|lead(?: ai)?|coordinat(?:eur|rice|or)|chef d['’]orchestre)\s*\**\s*:\s*\**\s*([^.;|]+)"),
            team: re(r"(?i)\b(participants?)\s*\**\s*:\s*\**\s*([^|]+)"),
            project: re(r"(?i)^[\s>*-]*(?:projet|project)\s*\**\s*:\s*\**\s*([^`|]+)"),
            blocker: re(r"(?i)^[\s>*-]*(?:blocages?|blockers?)\b[^:]*:\s*(.+)$"),
            replaces: re(r"(?i)\b(?:remplacement de|remplace|replaces|replacing)\s+([^\s\],.;)][^\],.;)]*)"),
        }
    })
}

pub fn level(line: &str) -> Option<&'static str> {
    let c = w().level.captures(line)?;
    Some(match &c[1].to_lowercase()[..2] {
        "si" => "simple",
        "st" => "standard",
        _ => "advanced",
    })
}

/// "Orchestrateur : Claude. Participants : …": the one who leads. "Orchestrateur : dirige les autres" says what it does instead.
pub fn lead(line: &str) -> Option<String> {
    w().lead.captures(line).map(|c| c[1].trim().to_string()).filter(|n| n.starts_with(|c: char| c.is_uppercase() || !c.is_alphabetic()) || super::agents::ai_of(n).is_some())
}

/// "Participants : A (role), B (role)" or "Participant : A, role": who takes part, with a role when one is given.
pub fn team(line: &str) -> Vec<(String, Option<String>)> {
    let Some(c) = w().team.captures(line) else { return Vec::new() };
    let rest = c[2].trim().trim_end_matches('.');
    if !c[1].to_lowercase().ends_with('s') {
        let (n, r) = rest.split_once(',').map_or((rest, None), |(n, r)| (n, Some(r)));
        let (n, own) = name_role(n);
        return vec![(n, own.or(r.map(|r| r.trim().to_string())))];
    }
    split_flat(rest).iter().map(|p| name_role(p)).collect()
}

/// "Codex (code, tests)" as a name and a role.
pub fn name_role(s: &str) -> (String, Option<String>) {
    match s.split_once('(') {
        Some((n, r)) => (n.trim().to_string(), Some(r.trim().trim_end_matches(')').trim().to_string()).filter(|r| !r.is_empty())),
        None => (s.trim().to_string(), None),
    }
}

/// Several names in one cell or sentence: cut at commas and at the word "and", never inside brackets.
pub fn split_flat(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0);
    for word in s.split_inclusive(' ') {
        if depth == 0 && matches!(word.trim().to_lowercase().as_str(), "et" | "and" | "&" | "+") {
            out.push(std::mem::take(&mut cur));
            continue;
        }
        for c in word.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth = (depth - 1).max(0),
                _ => {}
            }
            if depth == 0 && matches!(c, ',' | '/' | ';') {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.push(c);
            }
        }
    }
    out.push(cur);
    out.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// The paths of a "files" cell: what stands between marks, or else what is cut by commas. A word that does not look like a path is left out.
pub fn paths(cell: &str) -> Vec<String> {
    let marked: Vec<&str> = cell.split('`').skip(1).step_by(2).collect();
    let parts: Vec<&str> = if marked.is_empty() { cell.split([',', ';']).flat_map(|p| p.split(" et ")).flat_map(|p| p.split(" and ")).collect() } else { marked };
    let ext = |s: &str| s.rsplit_once('.').is_some_and(|(a, e)| !a.is_empty() && (1..=8).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()));
    parts
        .into_iter()
        .map(|p| p.trim().trim_end_matches(['.', ' ']).trim())
        .filter(|p| !p.is_empty() && p.len() <= 260 && !p.contains(['*', '?', '<', '>', '|']) && (p.contains(['/', '\\']) || ext(p)))
        .take(50)
        .map(String::from)
        .collect()
}

/// One of the words, in a part of the sentence that does not say "no" or "without" before it.
fn says(text: &str, words: &[&str]) -> bool {
    const NO: [&str; 13] = ["aucun", "sans ", "pas de", "pas d'", "ne pas", "interdi", "jamais", "no ", "without ", "not ", "n't ", "never ", "forbid"];
    fold(text).split(['.', ',', ';', ':', '(']).any(|p| words.iter().filter_map(|w| p.find(w)).min().is_some_and(|at| !NO.iter().any(|n| p[..at].contains(n))))
}
/// The lot that puts everything together.
pub fn is_join(text: &str) -> bool {
    says(text, &["integration", "fusion", "merge"])
}
/// It builds the program, as far as its line tells.
pub fn is_build(text: &str) -> bool {
    says(text, &["compil", "cargo build", "tauri build"])
}

/// The section that lists who takes part, one AI per line.
pub fn is_team_heading(h: &str) -> bool {
    let f = fold(h);
    ["equipe", "participants", "ia participantes", "team"].iter().any(|w| f.starts_with(w))
}

/// "Projet : name, `path`": the name only. A path read in a document is never used.
pub fn project(line: &str) -> Option<String> {
    let c = w().project.captures(line)?;
    let n = c[1].trim().trim_end_matches(['(', ',', '-', ':']).trim();
    (!n.is_empty()).then(|| n.to_string())
}

/// What blocks, or what has to be decided, in a report; nothing when it says there is nothing.
pub fn blocker<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    // A report keeps its earlier sections: the last line written is the one that holds.
    let t = lines.filter_map(|l| w().blocker.captures(l)).last()?[1].trim().to_string();
    let f = fold(&t);
    let none = ["aucun", "neant", "rien", "none", "nothing", "no blocker", "no blockers", "n/a", "sans objet"].iter().any(|n| f.strip_prefix(n).is_some_and(|r| r.trim_start_matches('e').trim_matches(['.', ' ']).is_empty()));
    (!none).then_some(t)
}

/// "[ID] | Reprise par Codex, remplacement de Claude": the AI that is replaced.
pub fn replaces(line: &str) -> Option<String> {
    w().replaces.captures(line).map(|c| c[1].trim().to_string())
}

/// Words that stand in the place of a name when nobody has the lot.
pub fn is_nobody(name: &str) -> bool {
    matches!(fold(name).as_str(), "" | "-" | "—" | "–" | "aucun" | "aucune" | "personne" | "a definir" | "a attribuer" | "none" | "nobody" | "no one" | "to be defined" | "tbd" | "?" | "tous" | "toutes" | "all" | "everyone")
}

/// The role says that this AI reads the work of others.
pub fn is_review(role: &str) -> bool {
    let f = fold(role);
    f.contains("relect") || f.contains("relecteur") || f.contains("review")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_read_as_displayed_or_as_codes_and_never_guessed() {
        for (cell, want) in [
            ("Attribuée", "assigned"), ("**Prise en charge**", "accepted"), ("En cours", "doing"), ("en attente (lot 1)", "waiting"), ("En relecture", "review"),
            ("Corrections demandées", "changes"), ("Bloquée : disque plein", "blocked"), ("Décision nécessaire", "decision"), ("Terminée (à contrôler)", "delivered"),
            ("Terminée", "delivered"), ("Validée", "validated"), ("CLÔTURÉE", "closed"), ("Annulée", "cancelled"), ("`ready`", "assigned"), ("planned", "waiting"),
            ("in_progress / changes", "changes"), ("waiting_review", "review"), ("completed", "closed"),
            ("En cours de relecture", "unknown"), ("pas terminée", "unknown"), ("", "unknown"), ("Terminée à moitié", "unknown"), ("valideur", "unknown"),
        ] {
            assert_eq!(lot_state(cell), want, "{cell}");
        }
    }

    #[test]
    fn to_do_is_a_state_in_its_column_only() {
        for cell in ["À faire", "A faire : après le lot 1", "**à faire**", "To do", "TODO", "To do (after 1)"] {
            assert_eq!((row_state(cell), lot_state(cell)), ("waiting", "unknown"), "{cell}");
        }
        for (cell, want) in [("À faire valider", "unknown"), ("Todo app", "unknown"), ("To document", "unknown"), ("", "unknown"), ("En cours", "doing"), ("Validée", "validated")] {
            assert_eq!(row_state(cell), want, "{cell}");
        }
    }

    #[test]
    fn english_documents_are_read_like_french_ones() {
        for (cell, want) in [
            ("Assigned", "assigned"), ("**Taken on**", "accepted"), ("In progress", "doing"), ("Waiting (task 1)", "waiting"), ("In review", "review"), ("Waiting for review", "review"),
            ("Changes requested", "changes"), ("Blocked: disk full", "blocked"), ("Decision needed", "decision"), ("Finished (to be checked)", "delivered"), ("Finished, to be checked", "delivered"),
            ("Done", "delivered"), ("Validated", "validated"), ("Closed", "closed"), ("Cancelled", "cancelled"), ("Canceled", "cancelled"),
            ("not finished", "unknown"), ("Done in part", "unknown"), ("almost done", "unknown"), ("In progress of review", "unknown"), ("Waiting for Sam", "unknown"),
        ] {
            assert_eq!(lot_state(cell), want, "{cell}");
        }
        for (head, want) in [("Task", "lot"), ("Owner", "owner"), ("Result", "result"), ("Expected result", "result"), ("Files", "files"), ("Depends on", "depends"), ("Check", "check"), ("State", "state"), ("Weight", "weight"), ("Phase", "phase")] {
            assert_eq!(column(head), Some(want), "{head}");
        }
        assert_eq!(column("Task force"), None);
        assert_eq!([loose_column("Tâche"), loose_column("**Qui**"), loose_column("État"), loose_column("Tâche force")], [Some("task"), Some("who"), Some("state"), None]);
        assert_eq!(lead("- Lead: Claude. Participants: Codex (code), Gemini").as_deref(), Some("Claude"));
        assert_eq!(team("- Lead: Claude. Participants: Codex (code, tests) and Gemini."), vec![("Codex".into(), Some("code, tests".into())), ("Gemini".into(), None)]);
        assert_eq!(level("- Level: Advanced"), Some("advanced"));
        assert_eq!(project("- Project: Demo, `D:\\Demo`").as_deref(), Some("Demo"));
        for none in ["none", "None.", "nothing", "no blockers", "n/a"] {
            assert_eq!(blocker(format!("- Blockers and decisions needed: {none}").lines()), None, "{none}");
        }
        assert_eq!(blocker("- Blockers: keep the old format?".lines()).as_deref(), Some("keep the old format?"));
        assert_eq!(blocker("- Blockers: nothing works any more".lines()).as_deref(), Some("nothing works any more"));
        assert_eq!(replaces("# A-1 | Takeover by Codex, replacing Claude 2").as_deref(), Some("Claude 2"));
        assert!(is_join("Integration and merge") && !is_join("Do not merge") && !is_build("Never compile here"));
        assert!(is_nobody("Nobody"));
    }

    #[test]
    fn the_team_is_read_from_the_shapes_seen_in_real_documents() {
        assert_eq!(lead("- Pilote : Claude. Participants : Codex (code, tests), Gemini").as_deref(), Some("Claude"));
        assert_eq!(team("- Pilote : Claude. Participants : Codex (code, tests) et Gemini."), vec![("Codex".into(), Some("code, tests".into())), ("Gemini".into(), None)]);
        assert_eq!(team("- Pilote : Claude. Participant : Codex, relecteur"), vec![("Codex".into(), Some("relecteur".into()))]);
        assert_eq!(lead("| Claude | Pilote : coordination |"), None);
        assert_eq!(lead("- Claude 1 : pilote (bilan)"), None);
        for l in ["- **Orchestrateur** : Claude. Participants : Codex", "Orchestrator: Claude", "Coordinatrice : Claude", "- Chef d’orchestre : Claude", "Pilote : claude"] {
            assert!(lead(l).is_some_and(|n| n.trim_matches('*').eq_ignore_ascii_case("claude")), "{l}");
        }
        assert_eq!(lead("- Orchestrateur : répartit le travail"), None);
        assert_eq!(level("Vérification attendue : `node --test` passe. Niveau : Simple."), Some("simple"));
        assert_eq!(level("- Niveau : avancé"), Some("advanced"));
        assert_eq!(level("- Niveau : inconnu"), None);
        assert_eq!(project("- Projet : Démo été, `D:\\Demo`").as_deref(), Some("Démo été"));
        assert_eq!(project("Projet : Démo (`D:\\Demo`)").as_deref(), Some("Démo"));
        assert_eq!(blocker("- Blocages et décisions nécessaires : aucun.".lines()), None);
        assert_eq!(blocker("- Blocages et décisions nécessaires : garder l’ancien format ?".lines()).as_deref(), Some("garder l’ancien format ?"));
        assert_eq!(replaces("# A-1 | Reprise par Codex, remplacement de Claude 2").as_deref(), Some("Claude 2"));
    }
}
