# AI-Interact

**See what your AI assistants do, check it, undo it, and make them work together.** AI-Interact is a local app for Windows and Linux, for people
who work with one AI or several: Claude Code, Codex, or any other that can run a command on its events. Each running session gets
a pixel-art face in a corner of your screen. The app tells you whether tests were really run, warns you about risky commands,
puts files back, prepares the message that hands the work to another AI, and follows a job shared by several of them. It also draws
the memory of Claude Code as a living 3D brain. Everything stays on your machine.

| | Claude Code | Codex | Any other AI |
|---|---|---|---|
| Faces, live activity, activity on the brain | yes, one button | yes, [a file to add](#codex-sessions-optional) | yes, if it can run a command on its events ([how](#any-other-ai-optional)) |
| Really done?, Going in circles, Careful!, My rules, Undo, Hand over | yes | yes | yes, as far as its events tell |
| [Coordination](#coordination-several-ais-on-one-job) of a shared job | yes | yes | yes, even a chat in a web page |
| Memory views, context gauge, Go to session | yes | no | no |

Claude Code and Codex are the two that have been tried. The memory views need Claude Code, because they read the files it keeps.

![AI-Interact demo](docs/media/ai-interact-demo.gif)

Full demo video (about one minute): [docs/media/ai-interact-demo.mp4](docs/media/ai-interact-demo.mp4). Both show made-up
projects and sessions, in the English interface.

AI-Interact is the **final version** of [ai-brain-visualizer](https://github.com/Mr-Aurevo-X/ai-brain-visualizer)
and [Memory Core](https://github.com/Mr-Aurevo-X/Memory-Core): everything both of them did, in one app,
finished and pushed further.

> **Windows** is the main platform. **Linux** builds from the same source and was tried on one PC (CachyOS, KDE Plasma, Wayland).
> **macOS** is not ported: a prompt tells your AI assistant what to adapt. See [Linux and macOS](#linux-and-macos).
>
> **Source only.** There is no ready-made `.exe`, installer or release to download. You build it yourself
> (about 10 minutes the first time), and you are free to change it for your own needs. There is no update
> check either: your copy stays exactly as you built it. If you prefer to let an AI assistant do the setup,
> every step has a copy-paste prompt in [AI-SETUP.md](AI-SETUP.md).

---

## Contents

1. [What you get](#what-you-get)
2. [What it reads and writes](#what-it-reads-and-writes)
3. [Requirements](#requirements)
4. [Build it](#build-it)
5. [Two ways to run it: app or browser](#two-ways-to-run-it-app-or-browser)
6. [First launch, step by step](#first-launch-step-by-step)
7. [The hooks](#the-hooks)
8. [Code folders](#code-folders)
9. [Brain styles](#brain-styles)
10. [Faces](#faces)
11. [The corner window and shortcuts](#the-corner-window-and-shortcuts)
12. [Checking what a session did](#checking-what-a-session-did)
13. [Undo what the AI did](#undo-what-the-ai-did)
14. [Where was I?](#where-was-i)
15. [Working on the memory](#working-on-the-memory)
16. [Coordination: several AIs on one job](#coordination-several-ais-on-one-job)
17. [Project health](#project-health)
18. [Tools: gitleaks, ruff, cargo-audit and your own](#tools-gitleaks-ruff-cargo-audit-and-your-own)
19. [Every setting](#every-setting)
20. [Command line](#command-line)
21. [Coming from Memory Core](#coming-from-memory-core)
22. [Privacy and network](#privacy-and-network)
23. [Troubleshooting](#troubleshooting)
24. [Uninstall](#uninstall)
25. [Set it up with an AI assistant](#set-it-up-with-an-ai-assistant)
26. [Linux and macOS](#linux-and-macos)
27. [Development](#development)
28. [Support the project](#support-the-project)
29. [Disclaimer](#disclaimer)
30. [License](#license)

---

## What you get

**Full window (inspection mode).**

- **The brain.** Your code folders grow the brain: every folder becomes a branch, every file a point. When a
  session reads or writes a file, the matching spot lights up and the activity travels to it.
- **The spine.** One vertebra per project that Claude Code has memory for. Click a vertebra to dive into that
  project's galaxy (its memories); **Esc** or **← Overview** brings you back.
- **The memory (hippocampus).** Memory files and `CLAUDE.md` rings. Memories that Claude Code loads into a
  session flash when they are recalled.
- **Map.** The same memories without 3D: one bubble per project, or a list to sort.
- **Session card** (click a face): what the session changed, whether it is really done, what it waits for, and what needs care.
- **Coordination** (off until you turn it on): several AIs on one job, who does what and what waits for you.
- **Reload** (next to ⚙, or **F5** / **Ctrl+R**): reads memories, code folders, settings and coordinations again without closing the app, and
  brings you back to the same view. It asks before dropping a coordination or coordination settings you have not saved yet; text typed elsewhere
  is not kept. It installs nothing: a new version still has to be started again. In browser mode, use the browser's own reload.
- **Side panel.** Three tabs:
  - **Activity**: what the AI is doing right now, files written today, live sessions with their context
    gauge (how full each session's context window is);
  - **Memory**: search ("What would Claude recall?"), latest memories;
  - **Code**: folders, files, lines of code, languages, disk size of your code folders.
- **Memory health** (menu ⚙): broken links, orphan memories, duplicates, paths that no longer exist,
  memories never recalled.
- **Zen**: hides everything but the visual (**Esc** to leave).

**Corner window (compact mode).** A small always-on-top window in a corner of the screen, with two modes:

- **Faces**: one pixel-art face per live session, with the project name, the agent (Claude, Codex or another) and what
  the session is doing (thinking, reading, writing, running a command, waiting for you, done, error…). A small
  satellite orbits the face for each sub-agent the session runs.
- **Brain**: a small live brain.

**Tools.** Run command-line checkers you already have (gitleaks for secrets, ruff for Python, cargo-audit for
Rust dependencies, or any tool you declare) on the files a session touched, on one folder or on all your code
folders. A console shows the progress live, and the report is saved with its path ready to hand to an AI.

**Tray icon.** Show / Hide, Open in browser, Click-through, Launch at startup, hooks, Quit.

---

## What it reads and writes

| | What | How |
|---|---|---|
| **Reads** | `~/.claude/projects/**` | Memory files. From session transcripts: paths, timestamps, session and tool ids, session titles, model name and token counts. **Never message content.** |
| **Reads** | `CLAUDE.md` files loaded by Claude Code | To draw the rule rings. |
| **Reads** | The Claude app's list of Code sessions (`claude-code-sessions`) | When you press **Go to session** on a face: the session id and its last activity, to open the right session. When you [continue a project](#coordination-several-ais-on-one-job): the conversation ids and titles. |
| **Reads** | Claude Code and Codex conversations (`~/.claude/projects`, `~/.codex`) | Only for **Start a coordination** and the button of its tiles: which projects have conversations, and for each its title, date, folder and where it was started. **Never what was said.** |
| **Reads** | Your code folders | File names, sizes and line counts. Never sent anywhere. |
| **Reads** | Coordination documents | Only when the [Coordination view](#coordination-several-ais-on-one-job) is on: known file names in the folders you named, and `git status` of the projects you listed. |
| **Reads** | Claude and Codex session files and transcripts | When the Coordination view is on, to [follow a job under way](#follow-a-job-already-under-way): session names, numbers of steps, states and dates. **Never the text of a step, a message or a prompt.** |
| **Reads** | The agents you described | Only while you fill in **Start a coordination** or its settings: the files of your agents, in the project, in the folders you add and in your home folder (`~/.claude/agents`, `~/.codex/agents`...), and the rule files of the project (`CLAUDE.md`, `AGENTS.md`...). Only the names and one short line on each agent are kept, for those you choose. |
| **Writes** | `%LOCALAPPDATA%\AI-Interact\` | Its own data: `settings.json`, `events.jsonl`, `backups\`, `bin\`, `reports\`, `gitleaks.toml`, and `diagnostic.jsonl` if you turn the [diagnostic trace](SECURITY.md#hardening) on. Also `resume.json` (Where was I?), `rules.json` (My rules), `coordination.json`, `coordination-journal.json` and `coordination-made.json` (the tiles you created, what you chose for finished missions, and the title of the conversation you picked, except for a private project), `coordination-teams.json` (the teams you follow or ignore), `projects.json`, and `undo\` (copies of your files, only when Undo is on). |
| **Writes** | `~/.claude/settings.json` | **Only** when you press Install / Repair / Remove hooks, and always after a backup in `%LOCALAPPDATA%\AI-Interact\backups\`. |
| **Writes** | Your project folders | **Only on your click**: **Put back** and **Undo this** ([Undo](#undo-what-the-ai-did)), a takeover document you confirm, or coordination documents you send to the Recycle Bin ([Coordination](#coordination-several-ais-on-one-job)). |
| **Writes** | A new folder you choose | Only for **Take the memory to another PC**. |

Your memories and your `CLAUDE.md` files are **never modified**. Your code is never modified unless you ask to put a file back.

---

## Requirements

- **Windows 10 or 11, 64-bit.** The rest of this list is for Windows; for Linux, see [Linux and macOS](#linux-and-macos).
- **[Claude Code](https://docs.claude.com/en/docs/claude-code/overview)**, for the memory views and the one-button
  setup of the hooks. [Codex](#codex-sessions-optional) and [other AIs](#any-other-ai-optional) can be added next to it.
- **Microsoft Edge WebView2 Runtime** (already there on Windows 11 and on up-to-date Windows 10).
- **[Git](https://git-scm.com/download/win)** to clone the repository.
- **[Rust](https://rustup.rs/)**, stable, MSVC toolchain (the default of `rustup` on Windows).
- **Microsoft C++ Build Tools** ("Desktop development with C++"), see the
  [Tauri prerequisites for Windows](https://v2.tauri.app/start/prerequisites/).
- **Tauri CLI v2**: `cargo install tauri-cli --version "^2" --locked`
- Optional: **[Node.js](https://nodejs.org/) 22 or later**, only to run the JavaScript tests.
- Optional, for the Tools page: the tools themselves, for example
  [gitleaks](https://github.com/gitleaks/gitleaks), [ruff](https://docs.astral.sh/ruff/) or
  [cargo-audit](https://crates.io/crates/cargo-audit). AI-Interact never downloads them for you.

Check what you have in PowerShell:

```powershell
git --version
cargo --version
cargo tauri --version
node --version   # optional
```

---

## Build it

```powershell
git clone https://github.com/MrAurevo/AI-Interact.git
cd AI-Interact
cargo build --release -p memcore-hook
cargo tauri build
```

Run the two `cargo` commands in this order: the first builds the hook relay, the second bundles it with the app.

You get:

| File | What it is |
|---|---|
| `target\release\ai-interact.exe` | The app. Runs as is, nothing to install. |
| `target\release\ai-interact-hook.exe` | The hook relay your AIs call (see [The hooks](#the-hooks)). |
| `target\release\bundle\nsis\AI-Interact_2.4.0_x64-setup.exe` | An optional installer (per user, Start menu entry). |

Nothing is code-signed: if you run the installer, Windows SmartScreen may ask you to confirm
(**More info → Run anyway**). Running `target\release\ai-interact.exe` directly avoids the installer altogether.
An antivirus may also flag a fresh, unsigned build by mistake (false positive). Never turn it off for that, and
do not run a ready-made `.exe` found elsewhere: none is official.

To update later: quit AI-Interact, `git pull`, run the same two build commands, start it again, then press
**Repair hooks** if the button shows it (coming from 1.0.0 or 1.1.0, it does: the relay changed). What changed: [CHANGELOG.md](CHANGELOG.md).

---

## Two ways to run it: app or browser

Below, `ai-interact` stands for the full path of the program: `target\release\ai-interact.exe` in your clone,
or the installed copy if you used the installer.

| | **App** | **Browser** |
|---|---|---|
| Start | `ai-interact.exe` (double-click, or the Start menu entry if installed) | `ai-interact.exe --browser` |
| Where | Its own window, the corner window and a tray icon | Your default browser at `http://127.0.0.1:3646` |
| Data | Live | Live, the same data |

**As an app.** Start it normally. It opens in compact mode (the corner window) or full mode, and puts an icon
in the notification area (tray). **Ctrl+Alt+I** switches between compact and full.

**In the browser.** `ai-interact --browser` starts AI-Interact without a window and opens
`http://127.0.0.1:3646` in your default browser. Options:

- `--port N`: another port (1-65535), for example `ai-interact --browser --port 3747`;
- `--no-open`: serve the page without opening the browser (open the address yourself).

```powershell
.\target\release\ai-interact.exe --browser
.\target\release\ai-interact.exe --browser --port 3747 --no-open
```

From a running app, the tray item **Open in browser** does the same. Only one AI-Interact runs at a time:
`--browser` while the app already runs asks that app to serve the page. The page is served on `127.0.0.1`
only and refuses requests coming from other websites. Close the tab whenever you like; quit from the tray icon.

Other launch option: `--compact` starts directly in the corner window (used by **Launch at startup**).

---

## First launch, step by step

1. **Start it** (app or browser, see above).
2. **Install the hooks**: in the full window, press **Install hooks** in the top bar (or tray menu
   **Install / Repair / Remove hooks…**). Without hooks you still see your memories, but no live sessions,
   faces or activity. Details: [The hooks](#the-hooks).
3. **Restart your Claude Code sessions** (or open a new one): Claude Code reads its hooks when a session
   starts.
4. **Add a code folder**: menu ⚙ → **Settings…** → **Code folders**, paste a path such as `C:\Projects`,
   press **Add**. The brain grows from it. Details: [Code folders](#code-folders).
5. **Pick a look**: Settings → **Brain style** (Neural, Strings, Atom, Tokamak) and **Theme**.
6. **Pick faces**: menu ⚙ → **Face styles…**. Details: [Faces](#faces).
7. Work with your AI as usual and watch.

If you used Memory Core before, step 4 may already be done: see [Coming from Memory Core](#coming-from-memory-core).

---

## The hooks

AI-Interact reads the memory files on its own. The hooks add what only Claude Code knows, live: which session
runs where, which tool it uses on which file, which memories it loads, when it waits for you, its sub-agents.

**Install** (button in the full window's top bar, or the tray menu):

1. backs up `~/.claude/settings.json` to `%LOCALAPPDATA%\AI-Interact\backups\` (timestamped);
2. copies the relay to `%LOCALAPPDATA%\AI-Interact\bin\ai-interact-hook.exe`, a stable place, so the hooks
   keep working when you rebuild or move your clone;
3. adds AI-Interact's own entries for 14 events: `SessionStart`, `SessionEnd`, `InstructionsLoaded`,
   `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop`, `StopFailure`,
   `Notification`, `PermissionRequest`, `SubagentStart`, `SubagentStop`, `PreCompact`;
4. leaves every other hook alone, and refuses (changing nothing) if `settings.json` is not valid JSON.

The relay reads the event, keeps only a small allow-listed summary (event name, session id, folder, tool name
and tool call id, the paths of the files a tool works on, why a session started or a rule was loaded, the kind of
a notification, never its text, and what a shell command was for: test, build, delete, send…, with an opaque key), sends it to `127.0.0.1:3545`, prints nothing and always exits 0. If the
app is closed or busy, it stops trying after 0.8 second, so it never blocks Claude Code.
**Prompts, the text of commands and file contents are never forwarded.** When [Undo](#undo-what-the-ai-did) is on, the relay also keeps a
copy of a file on this PC just before an AI changes it.

The button's label follows the state:

- **Install hooks**: no AI-Interact entry yet;
- **Repair hooks**: entries exist but are stale (relay missing or outdated, an event missing): repairs them in
  place, after a backup. Press it after rebuilding a new version;
- **Remove hooks**: everything is in place; pressing it removes only AI-Interact's entries, after a backup.

You can always restore a copy from the `backups\` folder.

### Codex sessions (optional)

[Codex](https://developers.openai.com/codex) can feed the same relay, so its sessions get faces, a badge with
the agent's name, satellites on the map and activity lines. AI-Interact does not touch Codex's configuration:
you add the hooks yourself.

1. Install the Claude Code hooks first (see above): that puts the relay in `%LOCALAPPDATA%\AI-Interact\bin\`.
2. Create `.codex\hooks.json` in your project, or `%USERPROFILE%\.codex\hooks.json` for every project. If the
   file already exists, add these entries to it:

```json
{
  "hooks": {
    "SessionStart": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "PreToolUse": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "PostToolUse": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "PermissionRequest": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "Stop": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "timeout": 2, "command": "cmd.exe /d /c call \"%LOCALAPPDATA%\\AI-Interact\\bin\\ai-interact-hook.exe\" --agent codex" }] }]
  }
}
```

3. Codex asks you to review new hooks before it runs them (`/hooks` in its command line), then open a new
   Codex session. See the [Codex hooks documentation](https://developers.openai.com/codex/hooks).

What differs from Claude Code:

- `--agent codex` marks each event as coming from Codex; the same allow-list applies;
- memories, rules and the context gauge are read from Claude Code only;
- Codex often reads files through commands: those reads are not counted;
- a forked Codex session stays hidden until it is used, for up to 15 seconds;
- a session whose end Codex does not report falls asleep, then its face leaves after 12 hours.

To stop, remove these entries from `hooks.json`: the **Remove hooks** button only handles Claude Code.

### Any other AI (optional)

Any AI tool that can run a command on its events can feed the same relay, under its own name:
`ai-interact-hook.exe --agent <name>`. The name is a lowercase word of up to 24 characters (letters, digits,
`-`, `_`), for example `gemini`. Its sessions get their own faces, badge, color, satellites and activity lines.

The command must receive on its standard input the same JSON as a Claude Code hook: `session_id`,
`hook_event_name` (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `SessionEnd`…), `cwd`,
`tool_name` and `tool_input`. A tool that uses other names needs a small script in between. Only Claude Code and Codex
have been tried.

The memories, rules and problems shown are those Claude Code keeps on this PC. The cleanup message of the **Health** tab
works with any AI: for another one than Claude, it explains what these files are.

---

## Code folders

The brain is drawn from the folders you choose. With none, the memory views work and the brain stays empty.

- **Settings**: menu ⚙ → **Settings…** → **Code folders**: paste a path, press **Add**; each folder has a
  remove button. Explorer's "Copy as path" quotes are accepted.
- **Command line**: see [Command line](#command-line).

Rules: an absolute path to an existing folder on a local drive. Refused, with a message: a path that does not
exist, a file, a network share (`\\server\share`) or mapped network drive, a drive root (`E:\`), a folder
inside one already listed, a duplicate. A listed folder that is later deleted stays listed and is skipped until
you remove it.

Folders such as `node_modules`, `target`, `.git`, `.venv`, `dist` and `build` are ignored by the scan.

How the brain is laid out: projects are placed by their real folder, so the shape follows your own tree
(top folder → sub-folders → projects). Projects that live outside your code folders are grouped apart.

---

## Brain styles

Menu ⚙ → **Settings** → **Brain style**:

| Style | Look |
|---|---|
| **Neural** (default) | Glowing fibres and neurons; activity fires along the nerves. |
| **Strings** | String theory: your code on the folded shape of the hidden dimensions, each project a vibrating string, its memories are beads on it. |
| **Atom** | Your files are the balls of the nucleus, your projects are the electrons, on the shells of a real atom. |
| **Tokamak** | A fusion reactor: your code is the ring of plasma held by its magnets, your projects orbit around it. |

All four show the same data. Only one 3D view runs at a time, to keep memory use low.
**Theme** (Neon or Soft) changes the colours of the whole interface.

---

## Faces

One face per live session, whatever the AI: Claude Code, [Codex](#codex-sessions-optional) or [another](#any-other-ai-optional). Menu ⚙ → **Face styles…** (or the **Faces** tab of the full window):

- six faces: **Blob** (default), **Robot**, **Ghost**, **Cat** (pixel art), **Sphere**, **Minimal**;
- a **default face**, plus **one face per project folder** (all sessions in that folder use it);
- on the Faces board, every live session is a tile named after its session: **drag the tiles** wherever you
  like; positions are kept per project folder.

Each face reacts to its session: idle, think, read, write, run, error, done, wait (it needs you), sleep.
A satellite orbits the face for each running sub-agent.

The context gauge warns you: from 80 % the face sweats, from 90 % the drop turns red. **Same file** shows on two sessions that edited
the same file less than 30 minutes apart.

Optional: Settings → **Notify when a session waits** shows a desktop notification when a session starts
waiting for you and no AI-Interact window has focus.

---

## The corner window and shortcuts

The compact window sits in a screen corner, always on top. Move it by dragging; its position is kept.

| Shortcut (default) | Action |
|---|---|
| **Ctrl+Alt+I** | Compact ⇄ full window. Also the way out of click-through. |
| **Ctrl+Alt+F** | Corner window: Faces ⇄ Brain. |

Tray menu: **Show / Hide**, **Open in browser**, **Click-through** (mouse clicks go through the corner window
to what is behind it), **Launch at startup** (starts in the corner window when you log in),
**Install / Repair / Remove hooks…**, **Quit**.

To change a shortcut, quit AI-Interact, edit `%LOCALAPPDATA%\AI-Interact\settings.json` (`"shortcut"` and
`"facesShortcut"`, for example `"Ctrl+Shift+F9"`), then start it again. If both are the same key,
compact/full wins.

---

## Checking what a session did

Click a face to open the card of its session.

- **Really done?** After a session says it has finished: which tests, builds and checks were seen, how they ended, and whether files
  changed after them. "Not verified" means that nothing was seen, not that the work is wrong.
- **Going in circles**: the same command again and again, the same failure, or one file rewritten many times.
- **Careful!** A red mark when a session runs a command that can delete many things at once, sends something online, writes outside the
  folder it started in, or changes what an AI is allowed to do. Any other deletion can be told too (off at first). Nothing is
  blocked or delayed. One switch per kind in Settings.
- **Hand over**: copies a message for another AI or a new session: files changed, last test and build results, what is left to check.
  AI-Interact does not know the goal: ask the current AI for it, and paste it at the marked place.
- **Go to session**: shows a Claude session in the Claude app (application only). This link is not documented by Anthropic and may
  stop working after an update of the Claude app.

Menu ⚙ → **My rules…**: pick rules (never send anything online, never delete by command, never install anything, run the tests
after changing code, stay in the project folder, never change a folder you name). For each open session the page says **Followed so
far**, **Not followed** or **Cannot tell**, and why. It does not read your `CLAUDE.md`: a button copies the rule for you to paste there.

All this comes from the hooks, so it is only as complete as they are. It is a help, not a proof.

---

## Undo what the AI did

Menu ⚙ → **Undo what the AI did…**, or **Changed files** on a session card. **Off until you turn it on**, application only.

- The first version of each file an AI changes is kept, for each session. **Put back** restores one file, or every file of the
  session that only the AI touched. If a file changed since, the page asks. A file made by the AI goes to the Recycle Bin.
- What is replaced is kept too: **Undo this** brings it back.
- **Not covered**: files changed by a command (script, build, deletion in a terminal).
- **Never copied**: `.env*`, keys, certificates, credentials, the folders of the AIs, `.git`, links, network places. They are listed.
- Limits: 5 MB per file, 300 MB in all, 500 files per session, 14 days. The copies stay on this PC and are not encrypted.

It does not replace Git or a backup.

---

## Where was I?

Menu ⚙ → **Where was I?** (application only): project by project, what the sessions changed last and what is left to check, with **Go to session**,
**Open folder**, **Copy a message to resume** and **Done**. After 4 hours or more without work, a line on the map points to it.

It keeps folders, session ids, times, file names, test and build results for 30 days, never messages, commands or file contents.
**Keep this list** turns it off, **Clear the list** erases it.

---

## Working on the memory

- **Map** (next to **Brain**): one bubble per project, one circle per memory, larger when it is read more often. Orange means to check,
  hollow means not read again. **List** shows the same as a table.
- **Act on this memory** (memory card): **Correct it**, **Merge it**, **Out of date**. Each copies a message for the AI of your choice. The app
  changes no memory itself.
- **Sort the memory**: the memories never read again, five at a time, then one message for your AI.
- **Take the memory to another PC** (application only): copies every memory and `CLAUDE.md` into a new folder and checks each file.
  Conversations are not copied, and nothing is encrypted. On the other PC, the AI reads `READ-ME-FIRST.md`.
- The **Memory** tab shows what each project loads before your first message, in estimated tokens.

---

## Coordination: several AIs on one job

When Claude, Codex or others share a job, they can agree through plain files in an `AI-Coordination` folder of the project: who does what,
which files are reserved, who has finished. This view reads those files and tells you what waits for you. **Off until you turn
it on**, application only. It can also [follow a job already under way](#follow-a-job-already-under-way) without any file.

Turn the view on first, in the desktop app: name the coordination folder, the projects to follow and at least one **forbidden
folder**, which is never read. **You already have files your AIs use to work together?** Choose their folder on that first screen: the app
looks at it once, tells what it found and fills in the settings. Nothing in it is changed.

1. **Start a coordination**: choose **New project** or [**Continue an existing project**](#continue-a-project-you-already-have). For a new one,
   describe the job, choose the folder, the AIs, their roles and the level (simple, standard, advanced), then press
   **Create**. The project is added to the list and the tile of the job appears (`my-project-004`). Click it, copy its message into a conversation
   of the orchestrator, the AI that gives the work and checks it. That AI writes the documents, not the app.
   **New project, or one already set up?** The form tells you what it found: a team, rules, a follow-up of the work. Only what is missing is created.

   **You already have a team?** The app reads how the project is set up and fills it in: an AI that has its own agents (`.claude/agents`,
   `.codex/agents`, a folder of your own, or roles written in `CLAUDE.md` or `AGENTS.md`) is one row with its agents under it. Untick those you do
   not want, or add a folder of agents kept elsewhere. One AI with its agents is enough: there is then a single message to copy.
   If the folder already has such files (`AI-Coordination`, `TASKS.md`, `HANDOFF.md`, `CLAUDE.md`, `AGENTS.md`...), the form offers to go on with
   an open mission, to use your own files, or to have new ones created. **Your files can have any name, and a single file for everything is
   enough**: the tile and its progress come from it, and the message can forbid creating any other. They may be anywhere on this computer, and a
   **whole folder** can be given instead of its files: its texts and those of the folders in it are followed (60 at most), and the ones added
   later count by themselves.
   For example, Claude is the orchestrator and Codex reviews, or the other way round. Paste the short message of the orchestrator into the other AI, then
   paste its short reply back. The full instructions and the review stay in the project folder.
2. **Cards**: one per job. Who does what, agents included, finished tasks, what waits for a decision, and the one-sentence message to pass on.
   Agents named only in your files show too: `Claude (backend)` and `Claude (tests)` in the "who" column of a task table are one Claude with two
   agents.
   For an AI that cannot read this disk, **Prepare for …** gathers the documents in one text and lists what looks sensitive in it.
   Read it before you send it.
3. **To check** (figure at the top): a report with no follow-up recorded, two AIs with the same files, a job without news. Notifications are optional.
4. **Go on or hand over**: a document for a new conversation or another AI. You see it and correct it first.
5. **Closing**, then **Clean up the documents**: nothing is ticked at first, and what you tick goes to the Recycle Bin.

### Follow a job already under way

With the view on, there is nothing to create and nothing to send, and the AI does not stop. A line above the cards says **Team at work**, with
**Follow** and **Ignore**. A team is one of these:

- conversations that one of them started (Claude, Codex);
- one conversation that has sub-agents at work, active in the last 6 hours;
- two or more conversations opened by hand in the same project folder and active in the last 6 hours, such as Claude and Codex side by side.

It is offered when it was active in the last 24 hours and no open card already follows that project; a team you follow gives way to that card too.
**Ignore** applies to that team only: a new group, such as conversations opened by hand with one more among them, is offered again. The followed card shows each role with its state and its steps
(3/5). The live states come from [the hooks](#the-hooks); without them a conversation shows as idle,
and its last step counts as finished after 10 minutes with nothing written. The bar is the steps of the one who leads, **for the current request only**; without a list of steps there is no bar
and no percentage. Beside the card you can choose who leads, rename a role, add or remove a conversation of the project, or stop following.

**Follow** also adds the folder of the team to the projects in the settings of the view (without project letters), so that the tracking file an
AI writes there is read and shows on the card. A sub-folder of a project is added too. A private, forbidden or missing folder is never added; the
team is followed all the same.

Three **optional** prompts are there to copy, also while the AI works:

| Prompt | What it asks |
|---|---|
| A bar for the whole mission | Keep the tracking file of the project up to date, or create one if there is none. |
| Bring another AI in | Give another AI some tasks, with files of its own. |
| Where it stands | A report of a few lines, without changing anything. |

**What is read**: the names of the conversations (for a conversation alone with its sub-agents, the name or short label of a sub-agent, which is not
kept), the numbers of steps, states and dates, from the files Claude and Codex keep on this PC. **Never
the text** of a step, a message or a prompt. Nothing is listed for a forbidden folder; the team of a private project is shown without its name,
its folder or the names of its conversations. Nothing is written in your project or in the data of Claude or Codex, and nothing of this is read
while the view is closed.

**What the app keeps**: your choices (teams followed or ignored, which conversations are in them, who leads, names you gave, and the
conversation you picked for a card), with the conversations stored as keys rather than their identifiers, in `%LOCALAPPDATA%\AI-Interact\coordination-teams.json`.
**Stop following** removes a card and leaves the project in your settings. To erase everything, ignored teams included, quit the app and delete that file.

Limits: for Codex the bar comes from its list of steps and could not be tried on a real conversation. Gemini and Antigravity are not detected
by themselves in this version: they are followed through a tracking file you add with **Start a coordination**.

### Open the conversation from a card

The panel of a card has **Open the conversation**: it opens the conversation of the orchestrator in the app of Claude or Codex, or, without one,
the session of the card. When the app is not sure which it is, **Choose the conversation** gives a short list, the most likely first; your
choice is kept for the card and for the missions that go on from it (same project, letters and team), and you can **Change** it or undo it. On a team found at work, each member of
the **Team** tab has **Open** (a sub-agent opens the conversation that started it), and you change the lead in that tab. Nothing is sent or
written in the conversation. An archived one is marked as such, and for a forbidden folder there is no button. To find it, the app reads what
it reads for [teams](#follow-a-job-already-under-way): names and dates, never the text.

### Continue a project you already have

Pick one of the projects that already have Claude or Codex conversations, the latest first, or choose another folder. What the app finds is
filled in: team, agents, rules and follow-up files. Its conversations are listed by title and date of the last exchange (the 60 latest). The latest one of the
orchestrator's AI where no AI is at work is suggested and already picked; you can take another or a **new chat**. What you want to do now is optional: left empty, the message asks the orchestrator to read the
files, say where the project stands and propose what comes next.

When the orchestrator is Claude or Codex, the tile then has a button to open the conversation:

| You picked | What happens |
|---|---|
| A new chat | The app of Claude or Codex opens in the project folder with the message written. You send it. |
| A conversation of the app | It opens. You paste the message. |
| One that is archived in the Claude app | It is marked "archived". It opens, you click "Unarchive" in Claude, then you paste the message. |
| A Claude conversation of a terminal | Claude Code's own command brings it into the Claude app. You paste the message. |
| The app of the AI cannot take it | You get a command to paste in a terminal: it goes to the right folder and starts the program by its full path. |

A message too long for a link is copied instead, and the folder opens on its own. Opening relies on links and commands of the Claude and Codex
apps: an update of theirs may break it, and the message can always be copied and pasted by hand.

Limits: only the title and the date of a conversation are shown. Nothing is listed for forbidden folders, the conversations of a private
project are neither listed nor opened (a new chat still is), and the chats of the claude.ai and ChatGPT websites do not appear. The app reads
only the start and the end of a conversation file, so one that only passed through a private folder in between is not noticed.

### The next mission, same team

A newer mission **goes on from an older one** when both are of the same project (a known one, or the same project name written in their
documents), have the same letters in their identifier (`AB-7`, `AB-8`), the newer has the higher number and the team is the same (the same AIs
with the same roles, in any order). Once both have started, they share **one card**; a mission that is only planned keeps its own card until the
older one finishes:

- while both are open, the card is the newer one, and the older is a line in it, such as "AB-7 is finishing: 5 of 7", that you can click to see
  it. The line also says when the older one waits for your decision or is blocked, and the card is then counted in the filters;
- when the older one finishes, nothing is asked: the newer card takes its place, says which one it follows, and the older is filed with the
  finished ones.

With a different team, there are two cards. When a mission finishes and **nothing follows it yet**, its card stays and offers two choices, which
you can change later:

- **Wait for the next mission**: the card keeps the project, the AIs, their agents and roles, and gives a message that asks the orchestrator to
  prepare the next mission under a new number. It takes the card's place once the orchestrator has written it; the old one is filed with the
  finished ones. If several new missions appear and none has the same letters, each gets its own card and the app does not choose.
- **Close**: the card is filed with the finished ones.

Only missions that finish from now on ask; cancelled ones do not. Nothing is written in your project, and the app starts nothing. While a
document cannot be read (locked, on a disk that is away, access refused), the next mission may not be recognised.

Good to know:

- A mission identifier can have several words and digits, such as `SHOP-APP-08` or `AB2-01`. Its project is the one its document names, else the
  one whose letters in your settings it carries, else the one called like its words (`SHOP-APP` for a project "Shop app"), and only when a
  single project fits. Letters the settings refuse are said under their field and stay there.
- When several projects of your settings share the letters of a mission identifier, the project is the one that the documents of the other
  missions with those letters name, if they all name the same one. Nothing is deduced when one of these projects is private.
- The app sends nothing to an AI and never closes a job on its own. It opens the app of an AI only when you press a button for it. A percentage counts finished tasks; without a clear count there is none.
- The messages and documents it prepares follow the language of the interface, English or French. You can edit them before copying.
  Documents written in either language are read. The file names stay the same in both (`REGLES.md`, `RETOUR-….md`, `BILAN.md`).
- Emergency stop: create an empty file `%LOCALAPPDATA%\AI-Interact\coordination.off`.

---

## Project health

Menu ⚙ → **Project health…** (application only) shows a diagnosis of your projects, written by **a script of yours**. AI-Interact does not come
with one: without a script or a report, the page stays empty.

- The report is a JSON file in the format `doctor.report/2`. The fields are those read by `crates/memcore-core/src/doctor.rs`, with
  examples in `crates/memcore-core/tests/doctor_tests.rs`.
- **Run a diagnosis** starts your PowerShell script with `-Wide -OutFile <file>`, plus `-Ci` and `-Audit` when ticked. It is stopped after
  10 minutes (30 with the audit), or by **Stop**.
- Suggestions are text to read: the app never runs them.

---

## Tools: gitleaks, ruff, cargo-audit and your own

Menu ⚙ → **Tools…**. One button per tool declared in the settings. Three presets are there from the start:

| Preset | Checks | Runs on |
|---|---|---|
| **gitleaks** | Secrets (keys, tokens, passwords) in files | the files of a session, one folder, all folders |
| **ruff** | Python lint | the files of a session, one folder, all folders |
| **cargo-audit** | Known vulnerabilities in Rust dependencies (`Cargo.lock`) | one folder, all folders |

Install the tools yourself and make sure they are on your `PATH` (`gitleaks version`, `ruff --version`,
`cargo audit --version`). A tool that is not installed ends its run with "run failed".

**Scopes** (what a run covers):

- **Files of the session**: the files a session touched (and, if the tool has "Run when the session ends",
  automatically when a session ends);
- **Folder**: one code folder;
- **All code folders**;
- **Run** (once, no folder): a single run, for tools that scan a whole tree by themselves.

**While it runs**, a console opens at the bottom of the Tools page: one card per run with a progress bar, the
number of files read, the file being read (gitleaks), the elapsed time and a **Stop** button. At the end it
prints the result and the **report path**, with a **Copy path** button: paste that path to Claude (or any
assistant) and ask it to go through the findings. The console folds away on its own about 20 seconds after
the last run ends.

**Reports** are saved in `%LOCALAPPDATA%\AI-Interact\reports\` as JSON. Click a finding to open the file at
its line (VS Code if `code` is on the `PATH`, else the default program). Files with findings glow red in the
brain, and the menu badge counts them. Delete one report with its **×**, or all of them with **Clear all**
(click twice to confirm).

**gitleaks** gets a built-in configuration that skips build and dependency folders (`node_modules`,
`target`, `.venv`, `dist`, `build`, `.git`…) and files over 5 MB, so a large tree scans in seconds or minutes
instead of timing out (time limit: 10 minutes). Its findings keep the file, the line and the rule only:
**the secret value is never stored or displayed** (it runs with `--redact`).

**Your own tools.** On the Tools page, **Add a tool**: name, command, arguments (one per line), report format,
scopes, time limit. Arguments may use `{target}` (one folder), `{targets}` (the list of files) and `{root}`
(the code folder). Commands are started directly, **never through a shell**, and killed at their time limit.

**Import tools from a JSON file…** (Tools page): a file holding a list of tools in the same shape as in
`settings.json`. Tools with the same id are replaced, the others are added; the list is shown for you to check
before anything is saved.

Tools come **only** from your settings: AI-Interact never runs anything found inside a scanned project.

---

## Every setting

Menu ⚙ → **Settings…**:

| Setting | Values | What it does |
|---|---|---|
| **Language** | English, Français | Interface language. |
| **Theme** | Neon, Soft | Colours of the whole interface. |
| **Brain style** | Neural, Strings, Atom, Tokamak | See [Brain styles](#brain-styles). |
| **Names on the map** | projects and folders, projects only, hidden | What is written on the brain. |
| **Reduced effects** | on / off | Fewer frames, a lighter glow, no automatic rotation, and nothing drawn when nothing happens. |
| **Context limit** | Auto, 200k, 1M | Size used for the context gauge of each session. Auto uses the session's model, or the size at which Claude Code last compacted it. |
| **Notify when a session waits** | on / off | Desktop notification when a session needs you. |
| **Notify when the context is nearly full** | on / off | Desktop notification at 80 %, then 90 %. |
| **Warn: …** | one switch per kind | The [Careful!](#checking-what-a-session-did) warnings. |
| **Code folders** | paths | Folders that grow the brain. |
| **Mascot** | None, robot, custom file | A small mascot at the base of the brain that hops on activity. A custom file is a png, gif, svg, webp or a JSON pixel sprite (see `ui/mascots/robot.json`), 2 MB at most. |
| **Memories shown** | types, projects | Anything unchecked disappears from the map and the results, and stays hidden at the next launch. **Show all** resets it. |

Tools are set on the Tools page (menu ⚙ → **Tools…**). Kept in `%LOCALAPPDATA%\AI-Interact\settings.json`
only (no screen for them): `shortcut`, `facesShortcut`.

To add your own mascot to the list for everyone who builds your copy, drop a JSON sprite in `ui/mascots/`:
its file name becomes its name in Settings.

---

## Command line

`ai-interact.exe` is a Windows (GUI) program. In PowerShell, use `Start-Process -Wait` so the output is
complete:

```powershell
$ai = "C:\Projects\AI-Interact\target\release\ai-interact.exe"   # your path
Start-Process $ai -ArgumentList 'roots','list' -Wait -NoNewWindow
Start-Process $ai -ArgumentList 'roots','add','"C:\Projects\my-app"' -Wait -NoNewWindow
Start-Process $ai -ArgumentList 'roots','remove','"C:\Projects\my-app"' -Wait -NoNewWindow
```

| Command | What it does |
|---|---|
| `ai-interact roots list` | Lists the code folders. |
| `ai-interact roots add <path>` | Adds a code folder (same rules as Settings). |
| `ai-interact roots remove <path>` | Removes one. |
| `ai-interact --browser [--port N] [--no-open]` | Browser mode. |
| `ai-interact --compact` | Starts in the corner window. |

A running app reloads the list at once. Exit codes: 0 done, 1 refused, 2 usage error.

---

## Coming from Memory Core

AI-Interact installs **next to** Memory Core, never over it: different program, data folder
(`%LOCALAPPDATA%\AI-Interact`), ports (3545 / 3646 instead of 3535 / 3636), shortcut and hook entries.

On its first launch, if Memory Core's data folder (`%LOCALAPPDATA%\MemoryCore`) exists, AI-Interact copies
these settings from it, once, read-only: code folders, hidden projects, nicknames, corner window position,
mascot. Memory Core's files and hooks are never touched.

When you are happy with AI-Interact, remove Memory Core's hooks from Memory Core itself, then uninstall it.

---

## Privacy and network

**100 % local.** No account, no telemetry, no update check, no download, no connection outside your machine.

| Port (loopback `127.0.0.1` only) | What | When |
|---|---|---|
| 3545 | Hook receiver: events from the relay, settings reload from the command line | While AI-Interact runs |
| 3646 (or `--port`) | Browser mode page | Only in browser mode |

Details and hardening: [SECURITY.md](SECURITY.md).

---

## Troubleshooting

| Symptom | Fix |
|---|---|
| No faces, no live activity | Install the hooks, then start a **new** Claude Code session. If the button says **Repair hooks**, press it. |
| "Really done?", "Careful!" or "My rules" know nothing | Press **Repair hooks**: the relay in use is older than the app. |
| No face for a Codex session | Check `hooks.json` ([Codex sessions](#codex-sessions-optional)), approve the hooks in Codex, then open a new session. |
| Hooks worked, then stopped after a rebuild | Press **Repair hooks** (refreshes the relay copy in `bin\`). |
| The brain is empty | Add a code folder (Settings → Code folders). |
| The browser page does not load | Another program may use port 3646: try `--browser --port 3747`. |
| A tool run ends with "run failed" | Install it and check it runs from a new PowerShell window (`gitleaks version`…). |
| A run ends with "timed out" | Scan one folder instead of all, or raise the tool's time limit on the Tools page. |
| The window vanished | It is hidden in the tray: click the tray icon, or press **Ctrl+Alt+I**. |
| Clicks go through the corner window | Click-through is on: press **Ctrl+Alt+I**, or untick it in the tray menu. |
| `cargo tauri build` fails on `ai-interact-hook.exe` | Run `cargo build --release -p memcore-hook` first. |
| SmartScreen blocks the installer | **More info → Run anyway** (the build is not signed), or run `target\release\ai-interact.exe` directly. |

---

## Uninstall

1. **Remove the hooks** first: **Remove hooks** button (press **Repair hooks** first if that is what it
   shows), or the tray menu. A backup of `settings.json` is made. If you added the Codex hooks, remove them
   from its `hooks.json` yourself.
2. Untick **Launch at startup** in the tray menu.
3. Quit AI-Interact (tray → **Quit**).
4. If you used the installer: Windows Settings → Apps → AI-Interact → Uninstall.
   Otherwise just delete your clone.
5. Optional: delete `%LOCALAPPDATA%\AI-Interact\` (on Linux, `~/.local/share/ai-interact/`: settings, event log, reports, backups, relay copy).

---

## Set it up with an AI assistant

[AI-SETUP.md](AI-SETUP.md) has one copy-paste prompt per step (build, run as an app, run in the browser,
hooks, code folders, faces, tools, reading a report, uninstall). Each prompt says exactly what to do and what
the assistant must not touch.

---

## Linux and macOS

**Linux** builds from this repository. It was tried on one PC so far: CachyOS (Arch family), KDE Plasma, Wayland. There, the
window, the tray icon, the corner window, the hooks with a real Claude Code session and the trash worked, and the automatic tests
pass. Other distributions and desktops have not been tried. What 2.3.0 added (continuing a project, opening a conversation, the next mission,
Reload) has not been tried on Linux yet.

Install [Rust](https://rustup.rs/), then the [Tauri prerequisites for your distribution](https://v2.tauri.app/start/prerequisites/)
(WebKitGTK 4.1, AppIndicator, build tools). Undo and tidying also need `gio`, which comes with GLib. Then:

```bash
git clone https://github.com/MrAurevo/AI-Interact.git
cd AI-Interact
cargo build --release -p memcore-hook
cargo build --release -p ai-interact --features tauri/custom-protocol
./target/release/ai-interact
```

Keep the two programs in the same folder: the app copies the relay from there when you install the hooks. `cargo tauri build` is set
up to make a `.deb` and an AppImage, but these packages have not been tried. To uninstall, follow [Uninstall](#uninstall); the data
folder is the one below.

**macOS** has not been ported: [AI-SETUP.md](AI-SETUP.md#linux-and-macos) (prompt 11) tells your AI assistant what to change and how
to build it. Nobody has tried it yet.

| Point | Windows | Linux | macOS (to port) |
|---|---|---|---|
| Data folder | `%LOCALAPPDATA%\AI-Interact` | `~/.local/share/ai-interact` (or `$XDG_DATA_HOME/ai-interact`) | `~/Library/Application Support/AI-Interact` |
| Hook relay | `ai-interact-hook.exe` | `ai-interact-hook` | same as Linux |
| Package | NSIS installer | the bare program; `.deb` / AppImage not tried | `.app` / `.dmg` |
| Stopping a tool run | ends the whole process tree | ends the process group | process group |
| Open a finding in VS Code | `code.cmd` | `code` | `code` |
| Folders the app accepts (code map, memory copy, Coordination view, Project health) | local drives only | local disks only, network mounts refused | absolute paths, network shares refused: to adapt |
| Trash (undo, tidying a mission) | Recycle Bin | desktop trash | Trash: to add |
| Notifications | through the tray icon | through the desktop's notification service | to add |
| Running a project diagnosis | your PowerShell script | not available | not available |
| Choosing a folder in "Start a coordination" | folder window | type the path | type the path |
| Choosing your own files in "Start a coordination" | ticked in the list, or added with a window, whole folders too | ticked in the list of what the folder holds | ticked in the list |
| Transparent corner window | yes | yes, needs a compositor | needs `macOSPrivateApi` |
| Tray icon | yes | AppIndicator (GNOME: extension) | menu bar |
| Global shortcuts | yes | yes on KDE; other Wayland desktops may block them | may need Accessibility access |

On Linux, upper and lower case count in folder names: `App` and `app` are two folders.

If you try it on another system, an issue or a pull request with what worked is welcome.

---

## Development

On a fresh clone, build the hook relay once before anything else: the app bundles
`target\release\ai-interact-hook.exe` (`target/release/ai-interact-hook` on Linux), and without it `cargo test` fails in the build script of `ai-interact`
before running a single test.

```powershell
cargo build --release -p memcore-hook
cargo test --workspace
node --test tests/js/*.test.mjs
cargo tauri dev
```

On Node 24, list the test files (`tests/js/*.test.mjs`) as above: the folder form fails.

Layout:

| Folder | What |
|---|---|
| `crates/memcore-core` | Pure logic: memory graph, health, code tree, events, tools and reports. |
| `crates/memcore-hook` | The hook relay (`ai-interact-hook.exe`). |
| `src-tauri` | The Tauri app: windows, tray, hooks install, live state, browser mode, tool runner, undo, coordination. |
| `ui/` | Vanilla JavaScript and three.js (vendored); the only folder bundled in the app. |
| `tests/js/` | JavaScript tests. |

It is yours to change: new faces (`ui/faces/`), new brain styles (`ui/engine/`), new tool formats
(`crates/memcore-core/src/tools.rs`).

---

## Support the project

AI-Interact is free and will stay free. If it is useful to you:

- **Crypto donations**: addresses on [my website](https://mraurevo.com/#support);
- **Discord**: [Mr-Aurevo-X](https://discord.com/users/406891052516114442) for questions and ideas;
- a ⭐ on the repository helps others find it.

---

## Disclaimer

> [!IMPORTANT]
> **Provided as is, without warranty of any kind.** You use it at your own risk. To the extent permitted by law, the author is not liable for any damage or loss of data.
>
> **The only official source is [this repository](https://github.com/MrAurevo/AI-Interact).** The author is not responsible for copies, modified versions or downloads offered anywhere else.

## License

[GPL-3.0-or-later](LICENSE). Copyright (C) 2026 Mr-Aurevo-X. Third-party components:
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Security reports: [SECURITY.md](SECURITY.md).
