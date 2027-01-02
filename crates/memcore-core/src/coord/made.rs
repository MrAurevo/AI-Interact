//! A coordination made in the app: what it has to remember between "Create" and the first document written by the lead, and the
//! identifier it gives, `atlas-004`: the project, then a number. Pure: the disk is in `src-tauri/src/coord_made.rs`.
use super::folder_words::fold;
use super::ProjectCfg;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const MAX_MADE: usize = 40;
pub const MAX_FILES: usize = 20;
pub const MAX_DIRS: usize = 5;
/// Agents kept for one AI.
pub const MAX_AGENTS: usize = 40;
pub(super) const MAX_ID: usize = 40;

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
/// the one that has its letters (`ATL-4`), only when no other project has the same ones; or else the one that is called like its words
/// (`BLUE-GARDEN-4` for "Blue garden"). One short word says nothing by itself: any project may use it. None at all when it may be of a
/// private project as well as of another one: nothing of the first goes under the name of the second, and it is not named either.
pub fn project_of<'a>(projects: &'a [ProjectCfg], id: &str, named: Option<&str>) -> Option<&'a ProjectCfg> {
    let only = |hits: Vec<&'a ProjectCfg>| <[&ProjectCfg; 1]>::try_from(hits).ok().map(|[p]| p);
    if let Some(p) = named.filter(|n| !n.trim().is_empty()).and_then(|n| super::project_named(projects, n)) {
        return Some(p);
    }
    if let Some((base, _)) = split_id(id) {
        return only(projects.iter().filter(|p| base_of(&p.id) == base).collect());
    }
    let all = letters_of(id);
    let name = all.first().filter(|l| l.contains('-') || l.len() > 6).map(|l| l.to_ascii_lowercase());
    // By its label too: the id of a private project says nothing.
    let called = |p: &ProjectCfg| name.as_ref().is_some_and(|n| base_of(&p.id) == *n || base_of(&p.label) == *n);
    let mut ways: Vec<Vec<&'a ProjectCfg>> = all.iter().map(|l| projects.iter().filter(|p| has_letters(p, l)).collect()).collect();
    ways.push(projects.iter().filter(|p| called(p)).collect());
    if may_be_private(projects, id) && ways.iter().flatten().any(|p| !p.private) {
        return None;
    }
    ways.into_iter().find_map(only)
}

/// Whether an identifier starts with the letters or with the name of a private project, whatever follows them: `SHOP-APP-4` and
/// `SHOP-APP-SEA-4`, for the letters `SHOP-APP` or for "Shop app". The page asks the same (`mayBePrivate`).
fn may_be_private(projects: &[ProjectCfg], id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    let starts = |x: &str| !x.is_empty() && id.strip_prefix(&x.to_ascii_lowercase()).is_some_and(|rest| rest.starts_with('-'));
    projects.iter().filter(|p| p.private).any(|p| p.prefixes.iter().any(|x| starts(x)) || starts(&base_of(&p.id)) || starts(&base_of(&p.label)))
}

/// `ATL` for `ATL-4`, as the settings have them; for `HUB-ATL-4`, all its words, then the first one. Nothing for the identifiers this app gives:
/// they start with the name of their project.
pub fn letters_of(id: &str) -> Vec<String> {
    let all = id.rsplit_once('-').map_or(id, |x| x.0).to_ascii_uppercase();
    let first = all.split('-').next().filter(|l| !l.is_empty() && split_id(id).is_none()).map(String::from);
    first.into_iter().flat_map(|f| if f == all { vec![f] } else { vec![all.clone(), f] }).collect()
}
fn has_letters(p: &ProjectCfg, letters: &str) -> bool {
    p.prefixes.iter().any(|x| x.eq_ignore_ascii_case(letters))
}

/// Letters that several projects have, each with the one project the documents give them to. `said`: the missions whose document names a
/// project, with its id, or what is written when it is none of the settings. Nothing is worked out when two projects are named, when the
/// one named does not have these letters, or when a private project has them too.
pub fn shared_letters<'a>(projects: &[ProjectCfg], said: impl Iterator<Item = (&'a str, &'a str)>) -> HashMap<String, String> {
    let mut named: HashMap<String, BTreeSet<&str>> = HashMap::new();
    for (id, project) in said {
        for l in letters_of(id) {
            named.entry(l).or_default().insert(project);
        }
    }
    let one = |(letters, names): (String, BTreeSet<&str>)| {
        let all: Vec<&ProjectCfg> = projects.iter().filter(|p| has_letters(p, &letters)).collect();
        if names.len() != 1 || all.len() < 2 || all.iter().any(|p| p.private) {
            return None;
        }
        let p = all.iter().find(|p| names.contains(p.id.as_str()))?;
        Some((letters, p.id.clone()))
    };
    named.into_iter().filter_map(one).collect()
}
/// The project of a mission that names none, from `shared_letters`. None when it may be of a private one.
pub fn shared_by<'a>(shared: &'a HashMap<String, String>, projects: &[ProjectCfg], id: &str) -> Option<&'a String> {
    letters_of(id).iter().find_map(|l| shared.get(l)).filter(|_| !may_be_private(projects, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(id: &str, label: &str, prefixes: &[&str]) -> ProjectCfg {
        ProjectCfg { id: id.into(), label: label.into(), path: String::new(), prefixes: prefixes.iter().map(|s| s.to_string()).collect(), private: false }
    }
    fn hidden(p: ProjectCfg) -> ProjectCfg {
        ProjectCfg { private: true, ..p }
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

    #[test]
    fn an_identifier_of_several_words_goes_by_all_of_them_then_by_the_first_one() {
        let all = [p("atlas", "Atlas", &["HUB"]), p("blue-garden", "Blue garden", &["SEA"]), p("sea", "Sea", &["ATL-SEA"]), p("workshop", "Workshop", &[]), p("kit", "Kit", &[]), p("ridge", "Ridge", &["HUB-TOP"])];
        let of = |id: &str| project_of(&all, id, None).map(|p| p.id.as_str());
        let want = [("HUB-SEA-3", Some("atlas")), ("HUB-TOP-3", Some("ridge")), ("ATL-SEA-3 B", Some("sea")), ("ATL-HUB-3", None), ("BLUE-GARDEN-3", Some("blue-garden")), ("WORKSHOP-03", Some("workshop")), ("KIT-3", None), ("ATL-3", None)];
        for (id, project) in want {
            assert_eq!(of(id), project, "{id}");
        }
        // The letters in the settings are others, and say nothing of the name: the name does. Not when two projects have it.
        let mut all = vec![p("north-atlas", "North Atlas", &["NAT"]), p("north", "North", &["NOR"]), p("private", "Hush lab", &[])];
        all[2].private = true;
        let of = |all: &[ProjectCfg], id: &str| project_of(all, id, None).map(|p| p.id.clone());
        assert_eq!(of(&all, "NORTH-ATLAS-08").as_deref(), Some("north-atlas"));
        assert_eq!(of(&all, "NORTH-KIT-08"), None, "a part of a name is not the name");
        assert_eq!(of(&all, "HUSH-LAB-08").as_deref(), Some("private"), "it is known to be private");
        all[1].prefixes = vec!["NORTH".into()];
        assert_eq!(of(&all, "NORTH-ATLAS-08").as_deref(), Some("north"), "the letters come first");
        all[1] = p("north-atlas-2", "North atlas", &[]);
        assert_eq!(of(&all, "NORTH-ATLAS-08"), None);
        // The same for letters that two projects have.
        let all = [p("atlas", "Atlas", &["ATL-HUB"]), p("garden", "Garden", &["ATL-HUB"])];
        let of = |said: &[(&str, &str)], id: &str| shared_by(&shared_letters(&all, said.iter().copied()), &all, id).cloned();
        assert_eq!(of(&[("ATL-HUB-1", "garden"), ("ATL-1", "atlas")], "ATL-HUB-2").as_deref(), Some("garden"));
        assert_eq!(of(&[("ATL-HUB-1", "garden")], "ATL-2"), None);
    }

    #[test]
    fn the_letters_of_a_private_project_give_its_missions_to_no_other_one() {
        let mut all = vec![p("shop", "Shop", &["SHOP"]), hidden(p("private-1", "Hush", &["SHOP-APP"])), p("sea", "Sea", &["SEA"])];
        let of = |all: &[ProjectCfg], id: &str, named: Option<&str>| project_of(all, id, named).map(|p| p.id.clone());
        let want = [("SHOP-3", Some("shop")), ("SHOP-SEA-3", Some("shop")), ("SHOP-APPLE-3", Some("shop")), ("SHOP-APP-08", None), ("SHOP-APP-08.2 B", None), ("SHOP-APP-SEA-08", None)];
        for (id, project) in want {
            assert_eq!(of(&all, id, None).as_deref(), project, "{id}");
        }
        assert_eq!(of(&all, "SHOP-APP-08", Some("Shop")).as_deref(), Some("shop"), "its document says it");
        assert_eq!(of(&all[1..], "SHOP-APP-08", None).as_deref(), Some("private-1"), "no other one: it is known to be private");
        all[1].private = false;
        assert_eq!(of(&all, "SHOP-APP-08", None).as_deref(), Some("private-1"), "nothing to hide: the closest one");
        // Letters that two other projects have.
        let all = [p("shop", "Shop", &["SHOP"]), p("garden", "Garden", &["SHOP"]), hidden(p("private-1", "Hush", &["SHOP-APP"]))];
        let shared = shared_letters(&all, [("SHOP-1", "shop")].into_iter());
        assert_eq!(["SHOP-3", "SHOP-SEA-3", "SHOP-APP-08"].map(|id| shared_by(&shared, &all, id).map(String::as_str)), [Some("shop"), Some("shop"), None]);
    }

    #[test]
    fn the_name_of_a_private_project_alone_does_the_same() {
        let all = [p("shop", "Shop", &["SHOP"]), hidden(p("private-1", "Shop app", &[])), p("kit", "Tools", &["KIT"]), hidden(p("private-2", "Kit", &[]))];
        let of = |id: &str| project_of(&all, id, None).map(|p| p.id.as_str());
        assert_eq!(["SHOP-3", "SHOP-SEA-3", "SHOP-APP-08", "SHOP-APP-SEA-08", "KIT-3"].map(of), [Some("shop"), Some("shop"), None, None, None]);
        let all = [p("shop", "Shop", &["SHOP"]), p("garden", "Garden", &["SHOP"]), hidden(p("private-1", "Shop app", &[]))];
        let shared = shared_letters(&all, [("SHOP-1", "shop")].into_iter());
        assert_eq!(["SHOP-3", "SHOP-APP-08"].map(|id| shared_by(&shared, &all, id).map(String::as_str)), [Some("shop"), None]);
    }

    #[test]
    fn letters_two_projects_have_go_to_the_only_one_the_documents_name() {
        let all = [p("atlas", "Atlas", &["HUB"]), p("garden", "Garden", &["hub", "GAR"]), p("sea", "Sea", &["SEA"])];
        let of = |all: &[ProjectCfg], said: &[(&str, &str)], id: &str| shared_by(&shared_letters(all, said.iter().copied()), all, id).cloned();
        let atlas = Some("atlas".to_string());
        assert_eq!(of(&all, &[("HUB-1", "atlas"), ("HUB-2 A", "atlas"), ("GAR-1", "garden")], "HUB-3"), atlas);
        assert_eq!(of(&all, &[("HUB-1", "atlas")], "HUB-4.2 B"), atlas);
        assert_eq!(of(&all, &[("HUB-1", "atlas"), ("HUB-2", "garden")], "HUB-3"), None, "two are named");
        assert_eq!(of(&all, &[("HUB-1", "atlas"), ("HUB-2", "Somewhere")], "HUB-3"), None, "and one that is not in the settings counts");
        assert_eq!(of(&all, &[], "HUB-3"), None);
        assert_eq!(of(&all, &[("HUB-1", "sea")], "HUB-3"), None, "it does not have these letters");
        assert_eq!(of(&all, &[("SEA-1", "atlas")], "SEA-2"), None, "one project has them: nothing to work out");
        assert_eq!(of(&all, &[("HUB-1", "atlas")], "NORTH-HUB-07"), None, "these are other letters");
        assert_eq!(of(&all, &[("NORTH-HUB-07", "garden"), ("HUB-1", "atlas")], "HUB-3"), atlas);
        assert_eq!(of(&all, &[("HUB-1", "atlas")], "hub-004"), None, "given by this app: the name of a project");
        // A private one among them: nobody is told that a mission could be of it.
        for hidden in ["atlas", "garden"] {
            let all: Vec<ProjectCfg> = all.iter().map(|x| ProjectCfg { private: x.id == hidden, ..x.clone() }).collect();
            assert_eq!(of(&all, &[("HUB-1", "atlas")], "HUB-3"), None, "{hidden}");
        }
    }
}
