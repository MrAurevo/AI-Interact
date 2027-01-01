//! A coordination made in the app: what it has to remember between "Create" and the first document written by the lead, and the
//! identifier it gives, `atlas-004`: the project, then a number. Pure: the disk is in `src-tauri/src/coord_made.rs`.
use super::folder_words::fold;
use super::ProjectCfg;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MAX_MADE: usize = 40;
pub const MAX_FILES: usize = 20;
pub const MAX_DIRS: usize = 5;
/// Agents kept for one AI.
pub const MAX_AGENTS: usize = 40;
const MAX_ID: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Mate {
    pub name: String,
    pub role: String,
    pub lead: bool,
    /// The agents it already has, as they are described in the user's files: it gives them work itself.
    pub agents: Vec<Helper>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Helper {
    pub name: String,
    pub about: String,
}

/// One coordination started here. Nothing of it is written in the project: the lead does that, from the prompt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Made {
    /// What the page sends back to name it.
    pub key: String,
    pub id: String,
    /// Id of its project in the settings, and the folder written there: another project may take the same id later.
    pub project: Option<String>,
    pub project_path: String,
    /// The project is private, or was when it left the settings: its name and its folder stay off the screen.
    pub private: bool,
    /// The folder of the project, links resolved.
    pub folder: String,
    pub title: String,
    pub level: String,
    pub members: Vec<Mate>,
    /// Full paths of the files the user already works with: they are followed as they are.
    pub files: Vec<String>,
    /// Full paths of the folders followed whole: the texts they hold at each look, so that one added later counts too.
    pub dirs: Vec<String>,
    /// What was finished in them already (`own::finished`).
    pub old: Vec<u32>,
    /// The form as it was filled, to write the prompt again in the language of the moment.
    pub draft: Value,
    pub created_ms: i64,
    /// Its documents were seen once: it is no longer waiting to be started, and it does not come back when they are deleted.
    pub found: bool,
    /// It was found in the files of a finished mission: its team is the one of that mission, and what its documents say wins.
    pub inherited: bool,
    /// The missions these files were about before it: what names them there is not another coordination.
    pub past: Vec<String>,
    /// Another mission goes on in its files: this one is over, with what it had then.
    pub over: Option<Over>,
    /// For the page only: the mission whose place it took.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// The tasks a mission had when it ended (`own::before`), and how many of them were done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Over {
    pub tasks: Vec<u32>,
    pub done: usize,
    pub total: usize,
}
impl Made {
    /// It is followed in the user's own files and folders; otherwise in the documents of this app.
    pub fn is_own(&self) -> bool {
        !self.files.is_empty() || !self.dirs.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub list: Vec<Made>,
    /// The last number given for each project: never given twice, even when the coordination was taken off the list.
    pub numbers: BTreeMap<String, u32>,
    /// What comes after the missions that are finished.
    pub follow: super::next::Follow,
}

/// `atlas` and `4` for `atlas-004`.
pub fn split_id(id: &str) -> Option<(&str, u32)> {
    let (base, n) = id.rsplit_once('-')?;
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let ok = id.len() <= MAX_ID && !base.is_empty() && base.bytes().all(plain) && !base.starts_with('-') && !base.ends_with('-') && (3..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| n.parse().ok().map(|n| (base, n)))?
}

/// The first part of the identifiers of a project: its id without accents, short enough for a number to follow.
pub fn base_of(project: &str) -> String {
    let mut out = String::new();
    for c in fold(project).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(MAX_ID - 5);
    let out = out.trim_end_matches('-');
    if out.is_empty() { "project".into() } else { out.to_string() }
}

pub fn id_for(base: &str, n: u32) -> String {
    format!("{base}-{n:03}")
}

/// The highest number a text gives to this project (`atlas-012` somewhere in it).
pub fn highest_in(text: &str, base: &str) -> u32 {
    let low = text.to_ascii_lowercase();
    let free = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '-');
    low.match_indices(base)
        .filter(|(at, _)| free(low[..*at].chars().next_back()))
        .filter_map(|(at, _)| {
            let digits: String = low[at + base.len()..].strip_prefix('-')?.chars().take_while(char::is_ascii_digit).collect();
            // Four digits may be a year: the numbers this app gave are kept apart (`Store::numbers`).
            (digits.len() == 3 && free(low[at + base.len() + 1 + digits.len()..].chars().next())).then(|| digits.parse().ok())?
        })
        .max()
        .unwrap_or(0)
}

/// The project a mission belongs to: the one its document names; or else the one its identifier starts with (`atlas-004`); or else
/// the one that has its letters (`ATL-4`), only when no other project has the same ones.
pub fn project_of<'a>(projects: &'a [ProjectCfg], id: &str, named: Option<&str>) -> Option<&'a ProjectCfg> {
    let only = |mut hits: Box<dyn Iterator<Item = &'a ProjectCfg> + 'a>| hits.next().filter(|_| hits.next().is_none());
    if let Some(p) = named.filter(|n| !n.trim().is_empty()).and_then(|n| super::project_named(projects, n)) {
        return Some(p);
    }
    if let Some((base, _)) = split_id(id) {
        let base = base.to_string();
        return only(Box::new(projects.iter().filter(move |p| base_of(&p.id) == base)));
    }
    let prefix = id.split('-').next().unwrap_or("").to_string();
    only(Box::new(projects.iter().filter(move |p| !prefix.is_empty() && p.prefixes.iter().any(|x| x.eq_ignore_ascii_case(&prefix)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(id: &str, label: &str, prefixes: &[&str]) -> ProjectCfg {
        ProjectCfg { id: id.into(), label: label.into(), path: String::new(), prefixes: prefixes.iter().map(|s| s.to_string()).collect(), private: false }
    }

    #[test]
    fn the_number_comes_after_the_name_of_the_project() {
        assert_eq!(id_for(&base_of("testproject"), 4), "testproject-004");
        assert_eq!(id_for(&base_of("Projet été 2"), 12), "projet-ete-2-012");
        assert_eq!(base_of("プロジェクト"), "project");
        let long = id_for(&base_of(&"a-".repeat(40)), 9999);
        assert!(long.len() <= MAX_ID && split_id(&long).is_some(), "{long}");
        assert_eq!(split_id("atlas-2-001"), Some(("atlas-2", 1)));
        for bad in ["atlas-4", "atlas", "-004", "ATL-004", "atlas-00004", "atlas 2-004", "a--004", ""] {
            assert_eq!(split_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_numbers_already_written_are_found() {
        let t = "# atlas-002 | x\n<!-- mission id=\"Atlas-011\" -->\natlas-2-040, my-atlas-077, atlas-2027, atlas-0123a, `atlas-009`";
        assert_eq!(highest_in(t, "atlas"), 11);
        assert_eq!(highest_in(t, "atlas-2"), 40);
        assert_eq!(highest_in("été atlas", "atlas"), 0);
    }

    #[test]
    fn two_projects_are_never_taken_for_each_other() {
        let all = [p("atlas", "Atlas", &["HUB"]), p("atlas-2", "Atlas (2)", &["HUB"]), p("bou", "Boussole", &["BOU"]), p("été", "Été", &[])];
        let of = |id: &str, named: Option<&str>| project_of(&all, id, named).map(|p| p.id.as_str());
        assert_eq!(of("atlas-001", None), Some("atlas"));
        assert_eq!(of("atlas-2-001", None), Some("atlas-2"));
        assert_eq!(of("ete-001", None), Some("été"));
        assert_eq!(of("HUB-1", None), None, "two projects have these letters");
        assert_eq!(of("HUB-1", Some("Boussole")), Some("bou"), "the name written wins");
        assert_eq!(of("BOU-1", None), Some("bou"));
        assert_eq!(of("BOU-1", Some("Somewhere else")), Some("bou"));
        assert_eq!(of("other-001", None), None);
        assert_eq!(of("", None), None);
    }
}
