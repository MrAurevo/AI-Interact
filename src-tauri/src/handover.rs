//! The hand-over of one live session (`memcore_core::handover`): read-only. No full path is sent: the page already
//! knows the session's folder, and files are given from it.

use crate::live::{drive_is_local, now_ms, Live};
use memcore_core::handover::{gather, Handover};
use std::path::Path;
use tauri::State;

/// `None` when the session has left.
pub fn read(live: &Live, id: &str) -> Option<Handover> {
    let (mut out, folder) = {
        let core = live.lock();
        let session = core.faces.snapshot(now_ms()).into_iter().find(|s| s.id == id)?;
        (gather(core.faces.facts(), id, &session.folder), session.folder)
    };
    real_case(&mut out.files, &folder);
    Some(out)
}

/// Facts keep folder names in lower case: give back the spelling of the disk for the files still there.
/// Never on a network drive, which could make the window wait. Two names that differ by their case alone: left as it is.
#[cfg(not(windows))]
fn real_case(files: &mut [String], folder: &str) {
    let base = Path::new(folder);
    if !drive_is_local('/') || !memcore_place::is_local(base) {
        return;
    }
    let mut known: std::collections::HashMap<std::path::PathBuf, Vec<String>> = Default::default();
    for file in files.iter_mut().filter(|f| f.contains('/')) {
        let mut spelled: Vec<String> = Vec::new();
        for name in file.split('/') {
            let dir = base.join(spelled.join("/"));
            let names = known.entry(dir).or_insert_with_key(|dir| {
                // A link may lead elsewhere: it is not looked into.
                let plain = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) || dir == base;
                let list = plain.then(|| std::fs::read_dir(dir).ok()).flatten().into_iter().flatten().flatten();
                list.map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            });
            let exact = names.iter().find(|n| *n == name);
            let mut same = names.iter().filter(|n| n.to_lowercase() == name.to_lowercase());
            let Some(found) = exact.or_else(|| same.next().filter(|_| same.next().is_none())) else { break };
            spelled.push(found.clone());
        }
        if spelled.len() == file.split('/').count() {
            *file = spelled.join("/");
        }
    }
}

/// Facts keep folder names in lower case: give back the spelling of the disk for the files still there.
/// Never on a network drive, which could make the window wait.
#[cfg(windows)]
fn real_case(files: &mut [String], folder: &str) {
    let mut chars = folder.chars();
    let local = matches!((chars.next(), chars.next()), (Some(d), Some(':')) if drive_is_local(d));
    if !local {
        return;
    }
    for file in files.iter_mut().filter(|f| f.contains('/')) {
        let Ok(real) = std::fs::canonicalize(Path::new(folder).join(file.as_str())) else { continue };
        let parts: Vec<_> = real.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        let depth = file.split('/').count();
        if let Some(from) = parts.len().checked_sub(depth) {
            let spelled = parts[from..].join("/");
            // A link may lead elsewhere: only a change of case is taken.
            if spelled.to_lowercase() == file.to_lowercase() {
                *file = spelled;
            }
        }
    }
}

#[tauri::command]
pub fn get_handover(live: State<'_, Live>, id: String) -> Option<Handover> {
    read(&live, &id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_get_their_spelling_back() {
        let root = std::env::temp_dir().join(format!("ai-handover-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Src").join("Ui")).unwrap();
        std::fs::write(root.join("Src").join("Ui").join("App.js"), "").unwrap();
        let mut files = vec!["src/ui/App.js".to_string(), "gone/Old.js".to_string(), "Top.js".to_string()];
        real_case(&mut files, &root.to_string_lossy());
        assert_eq!(files, ["Src/Ui/App.js", "gone/Old.js", "Top.js"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
