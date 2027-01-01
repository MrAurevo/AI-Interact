//! Windows' own "Select folder" and "Open" windows, for the form "Start a coordination" (`ui/coordination/start-dialog.js`). They give
//! the paths the user picked and nothing else: nothing is read or kept here, and nothing is written.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

static OPEN: AtomicBool = AtomicBool::new(false);

/// One window at a time; gives the place back even when the thread that shows it fails.
struct Turn;
impl Turn {
    fn take() -> Option<Turn> {
        (!OPEN.swap(true, Ordering::AcqRel)).then_some(Turn)
    }
}
impl Drop for Turn {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::Release);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Folder,
    Files,
}

/// The folder picked by the user, `None` when they gave up (or when the window is open already).
#[tauri::command]
pub async fn choose_project_folder(app: AppHandle) -> Result<Option<String>, String> {
    choose_folder(app, None).await
}

/// The same, for a folder of theirs to follow. `start`: the folder the window opens in.
pub async fn choose_folder(app: AppHandle, start: Option<String>) -> Result<Option<String>, String> {
    Ok(ask(app, What::Folder, start).await?.into_iter().next())
}

/// The files picked by the user, none when they gave up.
pub async fn choose_files(app: AppHandle, start: Option<String>) -> Result<Vec<String>, String> {
    ask(app, What::Files, start).await
}

async fn ask(app: AppHandle, what: What, start: Option<String>) -> Result<Vec<String>, String> {
    let Some(turn) = Turn::take() else { return Ok(Vec::new()) };
    #[cfg(windows)]
    let owner = app.get_webview_window("full").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize);
    #[cfg(not(windows))]
    let owner = { let _ = app.get_webview_window("full"); 0 };
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = turn;
        // A thread of its own: the window needs a COM apartment, which must not stay on a thread of the pool.
        std::thread::spawn(move || pick(owner, what, start)).join().map_err(|_| "failed".to_string())?
    })
    .await
    .map_err(|_| "failed".to_string())?
}

#[cfg(windows)]
fn pick(owner: isize, what: What, start: Option<String>) -> Result<Vec<String>, String> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};

    fn show(owner: isize, what: What, start: Option<String>) -> windows::core::Result<Vec<String>> {
        // SAFETY: COM is started on this thread by the caller; each text given by Windows is copied, then freed once.
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let kind = if what == What::Files { FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST } else { FOS_PICKFOLDERS };
            dialog.SetOptions(dialog.GetOptions()? | kind | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT)?;
            if let Some(at) = start.filter(|f| !f.trim().is_empty()) {
                // A folder that is not there only means that the window opens where Windows wants.
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(at.trim().replace('/', "\\")), None) {
                    let _ = dialog.SetFolder(&item);
                }
            }
            match dialog.Show((owner != 0).then_some(HWND(owner as *mut _))) {
                Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(Vec::new()),
                r => r?,
            }
            let all = dialog.GetResults()?;
            let mut out = Vec::new();
            for i in 0..all.GetCount()?.min(50) {
                let raw = all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = raw.to_string();
                CoTaskMemFree(Some(raw.0 as *const _));
                out.extend(path.ok());
            }
            Ok(out)
        }
    }
    // SAFETY: started and ended on this same thread, which was made for this window.
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_err() {
            return Err("failed".into());
        }
    }
    let picked = show(owner, what, start).map_err(|_| "failed".to_string());
    // SAFETY: as above; every COM object of `show` is released.
    unsafe { CoUninitialize() };
    picked
}

#[cfg(not(windows))]
fn pick(_owner: isize, _what: What, _start: Option<String>) -> Result<Vec<String>, String> {
    Err("failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_window_at_a_time_and_the_place_is_given_back() {
        let first = Turn::take();
        assert!(first.is_some());
        assert!(Turn::take().is_none(), "a second click opens nothing");
        drop(first);
        assert!(Turn::take().is_some());
    }
}
