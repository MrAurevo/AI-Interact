# Set up AI-Interact with an AI assistant

Paste one of these prompts into your coding assistant (Claude Code, or any other assistant that can run
commands on your Windows PC). Each prompt stands on its own: it names the repository, says exactly what to do,
and says what the assistant must not do. Replace the example paths in `<angle brackets>` with your own.

Repository: <https://github.com/Mr-Aurevo-X/AI-Interact> (source only: there is no release to download).

In every prompt, `<clone>` is the folder where you cloned the repository, for example `C:\Projects\AI-Interact`.

---

## 1. Check the requirements and build

```text
Build AI-Interact from https://github.com/Mr-Aurevo-X/AI-Interact on this Windows PC. It is source only:
there is no release to download.
1. Check the requirements from its README: Windows 10/11 64-bit, Git, Rust stable with the MSVC toolchain,
   the Microsoft C++ Build Tools (Desktop development with C++), the WebView2 Runtime, and the Tauri CLI v2
   (cargo install tauri-cli --version "^2" --locked). Run git --version, cargo --version and
   cargo tauri --version. Tell me what is missing and ask me before installing anything.
2. Clone the repository into <C:\Projects\AI-Interact> (ask me first if that folder already exists).
3. In the clone run, in this order: cargo build --release -p memcore-hook, then cargo tauri build.
4. Tell me the full paths of target\release\ai-interact.exe and of the installer in
   target\release\bundle\nsis\. Do not run the installer and do not start the app unless I ask.
Rules: change nothing outside the clone. Do not edit ~/.claude/settings.json. Do not push, fork or open
anything on GitHub.
```

## 2. Run it as a desktop app

```text
Start AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) as a desktop app.
Use <clone>\target\release\ai-interact.exe. If it does not exist, stop and tell me to build it first
(prompt 1 of AI-SETUP.md). Start it without arguments and without waiting for it to exit.
Then tell me: the tray icon is in the notification area; Ctrl+Alt+I switches between the corner window and
the full window; Ctrl+Alt+F switches the corner window between Faces and Brain.
Rules: do not install, change or remove anything. Do not edit ~/.claude/settings.json.
```

## 3. Run it in the browser

```text
Start AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) in browser mode.
Run <clone>\target\release\ai-interact.exe --browser without waiting for it to exit. It serves the interface
on http://127.0.0.1:3646 and opens it in my default browser. If that port is taken, use --port 3747 instead
and give me the address. If the exe does not exist, stop and tell me to build it first (prompt 1).
Rules: do not install, change or remove anything. Do not open the port to other machines.
```

## 4. Install, repair or remove the hooks

```text
Help me with the Claude Code hooks of AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact).
Do not edit ~/.claude/settings.json yourself: the app does it with a backup.
1. Make sure AI-Interact is running (<clone>\target\release\ai-interact.exe); start it if not.
2. Tell me to open the full window (Ctrl+Alt+I) and press the hooks button in the top bar, or use the tray
   menu "Install / Repair / Remove hooks...". Explain the label: Install hooks = none yet; Repair hooks =
   stale (press it after every rebuild); Remove hooks = all in place, pressing it removes only AI-Interact's
   entries.
3. When I say it is done, read ~/.claude/settings.json (read only) and confirm that the hook entries point to
   %LOCALAPPDATA%\AI-Interact\bin\ai-interact-hook.exe, and list which backup was made in
   %LOCALAPPDATA%\AI-Interact\backups\.
4. Remind me to start a new Claude Code session so the hooks are loaded.
Rules: never write to ~/.claude/settings.json, never delete a backup, never touch hooks of other tools.
```

### Codex sessions (optional)

```text
Connect Codex to AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) on this Windows PC.
1. Check that %LOCALAPPDATA%\AI-Interact\bin\ai-interact-hook.exe exists. If not, stop: the Claude Code hooks
   must be installed from the app first (prompt 4).
2. Read the section "Codex sessions (optional)" of the README and show me the entries it gives.
3. Ask me: this project only (<project>\.codex\hooks.json) or every project (%USERPROFILE%\.codex\hooks.json)?
   If the file exists, copy it next to itself with the date in its name, then add the entries without changing
   the others. Show me the result before writing it.
4. Tell me to review the new hooks in Codex (/hooks in its command line) and to open a new Codex session.
Rules: change no other Codex setting, never approve the hooks for me, never touch ~/.claude/settings.json.
```

## 5. Add code folders

```text
Add code folders to AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) so its brain is drawn from them.
Folders to add: <C:\Projects> <D:\Work>
Use the command line of <clone>\target\release\ai-interact.exe, one folder at a time, in PowerShell:
  Start-Process "<exe>" -ArgumentList 'roots','add','"<folder>"' -Wait -NoNewWindow
Then run roots list the same way and show me the list. A refusal (missing folder, network drive, drive root,
folder inside one already listed, duplicate) prints a reason: tell me the reason and do not retry another way.
Rules: only use the roots command; do not edit settings.json by hand; change nothing else.
```

## 6. Choose the faces

```text
Help me choose the faces in AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact). Do not edit any file.
Explain, step by step: open the full window (Ctrl+Alt+I), menu ⚙ → "Face styles...". There are six faces:
Blob (default), Robot, Ghost, Cat, Sphere, Minimal. I can set a default face and one face per project folder;
on the Faces board I can drag the session tiles where I want. Each face shows its session's state (idle,
think, read, write, run, error, done, wait, sleep) and a satellite per sub-agent.
Settings → "Notify when a session waits" adds a desktop notification when a session needs me.
```

## 7. Set up the Tools page (gitleaks, ruff, cargo-audit)

```text
Help me use the Tools page of AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact).
1. Check which of these are on my PATH: gitleaks version, ruff --version, cargo audit --version.
   For each missing one, tell me the official install method and ask me before installing anything.
2. Explain where the tools are: full window, menu ⚙ → "Tools...". The presets gitleaks, ruff and cargo-audit
   are there already. A run covers the files of a session, one code folder, or all code folders.
3. If I want a custom tool, help me fill "Add a tool": name, command (the exe on my PATH or a full path),
   arguments one per line ({target} = a folder, {targets} = the list of files, {root} = the code folder),
   report format, scopes, timeout in seconds. Commands run without a shell.
Rules: do not edit %LOCALAPPDATA%\AI-Interact\settings.json by hand. Do not run any tool on folders I did
not name.
```

## 8. Read a report

```text
Here is an AI-Interact report path: <%LOCALAPPDATA%\AI-Interact\reports\....json>
Read it (read only). It is JSON with the tool, the scope, the folder and a list of findings (file, line,
rule, message). Group the findings by file, say which ones look real and which look like false positives,
and propose fixes one file at a time. Ask me before changing any file.
For gitleaks findings the secret value is not in the report (it is redacted): open the file at that line to
see what it is, and if it is a real secret, tell me to rotate it; never paste the secret back to me.
Rules: do not delete or edit the report; do not commit or push anything.
```

## 9. Uninstall

```text
Help me remove AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) cleanly.
1. Tell me to press "Remove hooks" in its full window (or "Repair hooks" first if that is what it shows), or
   use the tray menu. Do not edit ~/.claude/settings.json yourself. When I say it is done, read it (read only)
   and confirm that no entry mentions ai-interact-hook.
2. Tell me to untick "Launch at startup" in the tray menu, then quit from the tray ("Quit").
3. If I used the installer, tell me to uninstall it from Windows Settings, Apps. Otherwise ask me whether to
   delete the clone folder <clone>, and delete it only if I say yes.
4. Ask me whether to delete %LOCALAPPDATA%\AI-Interact\ (settings, event log, reports, backups). Delete it
   only if I say yes, after listing what is inside.
Rules: never touch ~/.claude/projects or any CLAUDE.md file. Never delete anything I did not confirm.
```

---

## Linux and macOS (unofficial: port it with your assistant)

AI-Interact is built and tested on Windows only. Tauri v2 runs on Linux and macOS, and most of the code
already has non-Windows branches, so a port is mostly a matter of the points listed in the prompts below.
Nobody has tested these ports yet: expect a few build or behaviour fixes, and share what works (an issue or a
pull request) if you like.

### 10. Port and build on Linux

```text
Port AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) to this Linux PC and build it. It is a Tauri v2
app (Rust + vanilla JS) written for Windows; the goal is a working local build for me, not a pull request.
1. Requirements: check and list what is missing, ask me before installing anything: rustup (stable), the
   Tauri CLI v2 (cargo install tauri-cli --version "^2" --locked), and the Tauri v2 Linux prerequisites
   for my distribution (https://v2.tauri.app/start/prerequisites/): webkit2gtk-4.1, libayatana-appindicator3
   (tray icon), librsvg2, build tools, OpenSSL dev files, libxdo dev files.
2. Clone the repository into <~/src/AI-Interact> (ask first if that folder exists).
3. Make these changes, one small commit each, and show me each diff before committing:
   a. Data folder, three places that must give exactly the same folder (add a test for it): Paths::from_env
      in src-tauri/src/live.rs, data_dir in crates/memcore-hook/src/backup.rs and install_salt in
      crates/memcore-hook/src/command.rs. On non-Windows use $XDG_DATA_HOME/ai-interact, falling back to
      ~/.local/share/ai-interact. Keep Windows unchanged, and AIINTERACT_DATA first everywhere. In from_env,
      do the same for the Memory Core import path (~/.local/share/memorycore), or skip the import when that
      folder does not exist.
   b. Bundle: src-tauri/tauri.conf.json bundles ../target/release/ai-interact-hook.exe, which does not exist
      on Linux, so nothing builds. Create src-tauri/tauri.linux.conf.json (Tauri merges it on Linux only):
      that resource set to null, "../target/release/ai-interact-hook": "ai-interact-hook" added, and
      bundle.targets set to ["deb", "appimage"]. Leave tauri.conf.json as it is.
   c. Tool runner (crates/memcore-core/src/toolrun.rs, kill_tree): on Unix, start each tool in its own
      process group (std::os::unix::process::CommandExt::process_group(0)) and on stop/timeout kill the
      whole group (kill -TERM then -KILL on the negative pgid, via libc or nix), so child processes die too.
   d. "Open the finding in VS Code" (open_in_code in src-tauri/src/tools.rs looks for code.cmd on the PATH):
      also look for a plain `code` executable on non-Windows.
   e. Local paths. The app only accepts folders with a drive letter: is_local_disk in
      crates/memcore-core/src/health.rs, and drive_is_local in src-tauri/src/live.rs, which is always false
      outside Windows. On non-Windows accept absolute paths, links resolved, and refuse network mounts (e.g.
      /proc/mounts types nfs, cifs, smb3, sshfs). Write one shared rule and use it for: the code map
      (code.rs), the memory copy (memcopy.rs), "Where was I?" (resume.rs), the hand-over (real_case in
      handover.rs), the Coordination view (resolve_dir and is_full_path in coord.rs) and Project health
      (resolve in projects.rs). Keep every refusal: forbidden folders, links that lead out, network places.
      For "paths that no longer exist", path_re in health.rs also needs a pattern for Linux paths.
   f. Trash (recycled in src-tauri/src/undo.rs answers "no_bin" on non-Windows): use the desktop trash, for
      example `gio trash`, never a permanent deletion. "Undo what the AI did" and the tidying of a closed
      mission in the Coordination view both use it: try it on made-up files only.
   g. May stay unavailable, with a clear message: the folder window of "Start a coordination" (pick in
      src-tauri/src/coord_pick.rs; typing the path works), running a diagnosis in Project health (it starts
      Windows PowerShell; reading an existing report should work), "Go to the session" (app_session_roots in
      src-tauri/src/control.rs only knows the Windows folders of the Claude app) and desktop notifications.
4. Build: cargo build --release -p memcore-hook, then cargo tauri build (or cargo build --release -p
   ai-interact if bundling is off). Run cargo test --workspace and node --test tests/js/*.test.mjs; tests
   that only fail because they use Windows paths or programs (cmd, PowerShell) may be marked #[cfg(windows)],
   tell me which ones. If timed tests fail, run cargo test again with RUST_TEST_THREADS set to your core count.
5. Start target/release/ai-interact and tell me what to check: tray icon (GNOME needs the AppIndicator
   extension), corner window transparency (needs a compositor), global shortcuts Ctrl+Alt+I / Ctrl+Alt+F
   (may not work on Wayland: try an X11 session or change the keys in settings.json), browser mode
   (ai-interact --browser, then http://127.0.0.1:3646).
Rules: keep the app 100 % local (no new network calls). It may write only to its data folder and, through its
own "Install hooks" button, to ~/.claude/settings.json after a backup; never edit ~/.claude/settings.json
yourself and never touch ~/.claude/projects or CLAUDE.md files. Do not push or open anything on GitHub.
```

### 11. Port and build on macOS

```text
Port AI-Interact (https://github.com/Mr-Aurevo-X/AI-Interact) to this Mac and build it. It is a Tauri v2 app
(Rust + vanilla JS) written for Windows; the goal is a working local build for me, not a pull request.
1. Requirements: check and list what is missing, ask me before installing anything: Xcode Command Line
   Tools (xcode-select --install), rustup (stable), the Tauri CLI v2
   (cargo install tauri-cli --version "^2" --locked). See https://v2.tauri.app/start/prerequisites/.
2. Clone the repository into <~/src/AI-Interact> (ask first if that folder exists).
3. Make these changes, one small commit each, and show me each diff before committing:
   a. Data folder, three places that must give exactly the same folder (add a test for it): Paths::from_env
      in src-tauri/src/live.rs, data_dir in crates/memcore-hook/src/backup.rs and install_salt in
      crates/memcore-hook/src/command.rs. On macOS use ~/Library/Application Support/AI-Interact. Keep
      Windows unchanged, and AIINTERACT_DATA first everywhere. Memory Core import path in from_env:
      ~/Library/Application Support/MemoryCore, or skip the import when it is missing.
   b. Bundle: src-tauri/tauri.conf.json bundles ../target/release/ai-interact-hook.exe, which does not exist
      on macOS, so nothing builds. Create src-tauri/tauri.macos.conf.json (Tauri merges it on macOS only):
      that resource set to null, "../target/release/ai-interact-hook": "ai-interact-hook" added, and
      bundle.targets set to ["app", "dmg"]. Leave tauri.conf.json as it is.
   c. Transparent corner window (tauri.conf.json, the "compact" window has transparent: true): add
      "macOSPrivateApi": true under "app" and enable the matching tauri crate feature "macos-private-api"
      in src-tauri/Cargo.toml, or set transparent to false if I prefer not to use private APIs.
   d. Tool runner (crates/memcore-core/src/toolrun.rs, kill_tree): on Unix, start each tool in its own
      process group (std::os::unix::process::CommandExt::process_group(0)) and on stop/timeout kill the
      whole group, so child processes die too.
   e. "Open the finding in VS Code" (src-tauri/src/tools.rs looks for code.cmd): also look for `code`
      (installed from VS Code with "Shell Command: Install 'code' command in PATH").
   f. Local paths. The app only accepts folders with a drive letter: is_local_disk in
      crates/memcore-core/src/health.rs, and drive_is_local in src-tauri/src/live.rs, which is always false
      outside Windows. On macOS accept absolute paths, links resolved, and refuse network shares under
      /Volumes. Write one shared rule and use it for: the code map (code.rs), the memory copy (memcopy.rs),
      "Where was I?" (resume.rs), the hand-over (real_case in handover.rs), the Coordination view (resolve_dir
      and is_full_path in coord.rs) and Project health (resolve in projects.rs). Keep every refusal:
      forbidden folders, links that lead out, network places. For "paths that no longer exist", path_re in
      health.rs also needs a pattern for macOS paths.
   g. Shortcuts: the defaults Ctrl+Alt+I / Ctrl+Alt+F stay valid; offer me Cmd+Alt variants in settings.json.
   h. Trash (recycled in src-tauri/src/undo.rs answers "no_bin" outside Windows): use the macOS Trash, never a
      permanent deletion. "Undo what the AI did" and the tidying of a closed mission in the Coordination view
      both use it: try it on made-up files only.
   i. May stay unavailable, with a clear message: the folder window of "Start a coordination" (pick in
      src-tauri/src/coord_pick.rs; typing the path works), running a diagnosis in Project health (it starts
      Windows PowerShell; reading an existing report should work), "Go to the session" (app_session_roots in
      src-tauri/src/control.rs only knows the Windows folders of the Claude app) and desktop notifications.
4. Build: cargo build --release -p memcore-hook, then cargo tauri build. Run cargo test --workspace and
   node --test tests/js/*.test.mjs; tests that only fail because they use Windows paths may be marked
   #[cfg(windows)], tell me which ones.
5. The app is not signed: tell me how to open it the first time (right-click → Open, or
   xattr -dr com.apple.quarantine on the .app I built myself). Tell me to allow it in System Settings if the
   global shortcuts need Accessibility access. Browser mode: ai-interact --browser, then
   http://127.0.0.1:3646.
Rules: keep the app 100 % local (no new network calls). It may write only to its data folder and, through its
own "Install hooks" button, to ~/.claude/settings.json after a backup; never edit ~/.claude/settings.json
yourself and never touch ~/.claude/projects or CLAUDE.md files. Do not push or open anything on GitHub.
```
