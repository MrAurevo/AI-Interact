# Changelog

## 2.4.0

Follow a job that is already under way: nothing to create, nothing to send, and the AI does not stop.

- **Team found at work**: when Claude or Codex conversations work together, the Coordination view offers to **Follow** them or **Ignore** them.
  Ignoring a team ignores that one: a new group is offered again.
  The card shows each role, what it is doing and its steps, such as 3/5. The bar is the steps of the one who leads, for the current request.
- **Follow** also adds the team's folder to your projects, so the tracking file written there is read. Private and forbidden folders are never
  added, and **Stop following** removes no project.
- **Your way**: choose who leads, rename a role, add or remove a conversation of the project, or stop following.
- **Three optional prompts** beside the card, to copy while the AI works: a bar for the whole mission, bring another AI in, where it stands.
- **One card for what follows**: a newer mission of the same project, with the same letters, a higher number and the same team, is shown on the
  same card, even while the older one is not finished, once both have started.
- **Open the conversation from a card**: one button opens the conversation of the orchestrator in Claude or Codex. When the app is not sure
  which it is, you choose it once from a short list.
- **Identifiers of several words**: `SHOP-APP-08` or `AB2-01` are now understood, and their lines are no longer listed as not understood.
  The project is also found from its name, and a project letter the settings refuse is now said under its field instead of disappearing.
- Fixed: "The project of this mission is not recognised" when two projects share the same letters: the project is now taken from what the other
  missions with those letters declare, when they agree.
- **What is read**: names of sessions, numbers of steps, states and dates. Never the text of a step, a message or a prompt.
- **Limits**: a conversation without a list of steps has no bar. The Codex bar comes from its list of steps and could not be tried on a real
  conversation. Gemini and Antigravity are not detected by themselves in this version: they are followed through a tracking file you add with
  "Start a coordination".

## 2.3.1

- **Archived conversations**: one that is archived in the Claude app is now marked "archived" in the list and on the card. Claude opens it with no
  place to write in, so the card tells you to click "Unarchive" there, then to paste the message. It can still be picked and suggested.
- Fixed: the date of a conversation is now the one of what was last said in it. The app used the date of the file, which also changes when
  nothing was said: an old conversation could come first and be suggested in place of the latest one. The list of projects is corrected too.
- Fixed: a task written "To do" in the table of a coordination was not understood, and its card then showed no progress bar.

## 2.3.0

Go on with a project where you left it, instead of starting again from nothing, and keep the same team for the mission that follows.

- **New project or existing one**: "Start a coordination" opens on these two choices. A new project works as before; if the folder you give
  already has a setup or conversations, the form says so and offers to continue it.
- **Continue an existing project**: pick one of the projects that already have conversations, the latest first, or another folder. The team, the
  agents, the rules and the follow-up files that are found are filled in. "What you want to do now" is optional: left empty, the message asks the
  orchestrator to read the files, say where the project stands and propose what comes next. The less used fields are under "More options".
- **Your conversations**: the Claude and Codex conversations of the project are listed by title and date. The latest one is suggested; you can
  pick another or a new chat. One where an AI is at work is marked and never suggested. A conversation that goes on gets a shorter message.
- **Open from the tile**: one button opens the conversation. A new chat opens in the project folder with the message already written: you only
  have to send it. For a conversation that goes on, you paste the message. When the app of the AI cannot take it, you get a command to paste in
  a terminal: it goes to the right folder and starts the program by its full path.
- **Agents named in files only**: when the task table of a follow-up file names the same AI with several names in parentheses, such as
  `Claude (backend)` and `Claude (tests)`, the tile shows one AI with these agents and the tasks each has finished.
- **The next mission**: when a mission finishes, its card asks: **Wait for the next mission** or **Close**. A card that waits keeps its team
  and gives a message that asks the orchestrator to prepare the next one; it takes its place once the orchestrator has written it. Only missions
  that finish from now on ask, and nothing is written in your project.
- **Reload**: a button next to ⚙ (or F5 / Ctrl+R) reads memories, code folders, settings and coordinations again without closing the app, and
  brings you back to the same view. It installs nothing: a new version of the app still has to be started again.
- Fixed: on a tile not started yet, the name of a private project typed in a role is now masked, as it is once the job runs.
- Fixed: on a busy computer, the page could open before the program was ready and stay empty. The windows are now created once everything is
  ready.
- **Limits**: only the title and the date of a conversation are shown, never what was said. Nothing is listed for forbidden folders, and the
  conversations of a private project are neither listed nor opened. Chats of the claude.ai and ChatGPT websites do not appear. Opening a
  conversation relies on the Claude and Codex apps and may stop working after one of their updates. These new features have not been tried on
  Linux yet.

## 2.2.0

- **The team you already have**: "Start a coordination" reads how your project is set up and fills in the team by itself. One AI that gives work
  to its own agents (`dev`, `designer`, `tester`...) is one row with its agents under it, not one row for each. They are found in the folders of
  the tools (`.claude/agents`, `.codex/agents`, `.cursor/agents`, `.github/agents`...), in folders of your own (`agents`, `docs/roles`...), and in
  the files that say who does what (`CLAUDE.md`, `AGENTS.md`...). Your personal agents are listed too, unticked. Untick what you do not want, or
  add a folder of agents kept somewhere else.
- **Already there, or to be created**: the form says first whether your project has a way of working with several AIs: the team, the rules and
  the follow-up of the work, each found or missing. What exists is used as it is, and the message asks the orchestrator to create only what is
  missing, after checking that it does not exist under another name.
- **One AI is enough**: an AI with agents can run a job alone. There is then a single message to copy, and it asks the AI to use the agents it
  has, as they are described, without writing new ones.
- **The lead is called the orchestrator** in the whole Coordination view. When your files name one, it is chosen by itself.
- **Agents on the tile**: under each AI, its agents with the tasks each has finished. A table of tasks is read with other words too, such as
  `Tâche | Qui | État`.

## 2.1.0

The Coordination view takes your project as it is: one click creates the job, and the files your AIs already share are used as they are.

- **"Create" button**: "Start a coordination" now adds the project by itself and puts the tile of the job on the screen at once, numbered after
  the project (`my-project-004`). Click the tile to copy the message for the lead AI, to change it or to remove it. Two projects with the same
  name are no longer mixed up.
- **Your own files, whatever their names**: tick the files your AIs already share, even a single one for everything. The tile, its progress bar
  and its messages come from them, and no other file is created unless you want it. They may be outside the project.
- **A whole folder**: give a folder instead of its files. Its texts are followed, those of the folders in it too, and a file added later
  counts by itself.
- **Fewer files**: a simple job uses one document, a standard one adds a report per partner.
- **Take over what you already have**: when a project already has files to make several AIs work together, the Coordination view offers to go
  on with them. "Start a coordination" lists the open missions, the follow-up documents and the rule files it found, and lets you go on with a
  mission, use these files or have new ones created. The first screen and the settings can be filled in from an existing folder. Read-only.
- The first screen of the Coordination view keeps what you typed when the window changes size.
- The whole app is now in English and in French. The messages and documents prepared by the Coordination view follow the
  language of the interface, and it reads documents written in either language.
- Translated too: the context gauge, scan results and project groups on the map, the face names, the compact window, the
  window buttons, the tooltips and the names read by screen readers.
- File and project labels overlap less on the brain.
- **Linux**: the app now builds and runs from this source. Tried on one PC (CachyOS, KDE Plasma, Wayland). Data goes to
  `~/.local/share/ai-interact`, undo uses the desktop trash, notifications go through the desktop, and network mounts are refused like
  network drives on Windows. Not available there: running a project diagnosis, and the windows to choose a folder or files. See the README.
  The new parts of the Coordination view were written for Linux too, but not tried there yet.
- The prompt for macOS was checked again against the 2.0.0 code.
- New demo video and picture in the README: they show the current brain styles and what 2.0.0 added.

## 2.0.0

The biggest update so far. AI-Interact no longer only shows what your AI sessions do: it helps you check their work, take it back,
pass it on, and run a job shared by several AIs. The number goes to 2 because three brain styles are gone, the hook relay
changed, and the app can now write in a project folder, only when you click (see "Before you update").

### Added

**Checking what an AI says**

- **Really done?** When a session says it has finished, its card tells whether tests, builds and checks were seen, whether they
  passed, and whether files changed after them.
- **Going in circles**: a session that repeats the same command, fails the same way or rewrites the same file is pointed out.
- **Careful!** A warning when a session runs a command that can delete many things, sends something online, writes outside its
  project or changes the settings of an AI. One switch per kind. It never blocks the AI.
- **Are my rules followed?** Pick rules (send nothing online, run the tests, never touch this folder...) and see for each open
  session: followed so far, not followed, or cannot tell.
- **Same file**: a badge when two sessions edited the same file less than 30 minutes apart.

**Taking back and picking up again**

- **Undo what the AI did**: put back one file, or all the files of a session, as they were before the AI. Off until you turn it on.
- **Where was I?** Project by project, what the sessions changed last and what is left to check.
- **Hand over**: a message ready to copy, to carry the work of a session to another AI.
- **Go to session**: opens a Claude session in the Claude app. A session that waits says what it wants.

**Several AIs on one job: the Coordination view** (off until you turn it on)

- **Start a coordination**: describe the job once, choose the AIs, their roles and the level, copy the first message.
- **Cards**: who does what, how many tasks are finished, what waits for your decision, and the short message to pass on.
- **What needs a look**: a report with no follow-up recorded, two AIs on the same files, a mission without news. Optional notifications.
- **Go on or hand over**: a takeover document, shown and corrected before it is created. An existing one is never replaced.
- **Closing and clean-up**: what still stands in the way, then the documents you tick go to the Recycle Bin.
- **Detailed view**: agents, missions, reserved files, and the reserved files that changed.
- It starts no AI, sends nothing and never says who changed a file unless that AI announced it.

**Memory**

- **Map**: the same memories without 3D, one bubble per project, or a list to sort. It takes over when 3D cannot be drawn.
- Act on a memory from its card: correct it, merge it, or say that it is out of date. The app writes the message, not the memory.
- **Sort the memory**: memories never read again, five at a time.
- **Take the memory to another PC**: a checked copy of the memories and `CLAUDE.md` files in a new folder.
- What each project loads before your first message, in estimated tokens.
- One message that lists what to clean up in the memory, for the AI of your choice.

**The rest**

- **Any AI** that can run a command on its events may connect: `--agent <name>`, with its own face, badge and color.
- **Project health**: shows the diagnosis written by a script of yours, and can start that script.
- A warning when the context of a session is nearly full: on the face from 80 %, and as an optional notification.
- **Reduced effects**: fewer frames and a lighter glow, for a quieter PC.
- **Names on the map**: projects and folders, projects only, or hidden.
- The version in the title bar, and a new icon.

### Changed

- **Strings**, **Atom** and **Tokamak** replace Circuit, Helix and Swarm. Each kind of action has its own side and color. A saved
  old style moves to its replacement. Neural stays the default.
- French is complete: settings, messages, notifications, corner window and tray menu.
- The brain style is chosen in Settings; its buttons left the top bar. Long lists of the Memory tab are folded.
- The relay now says what a shell command was for (test, build, delete, send...) and gives it an opaque key. The text of the command
  still never leaves the relay. See [SECURITY.md](SECURITY.md).

### Fixed

- Notifications could stay refused for good, and now carry the name of the app.
- The brain comes back after the graphics driver restarts.

### Known limits

- The messages and documents prepared by the Coordination view are written in French, whatever the language of the interface.
- **Undo** covers the files an AI changes with its file tools, not those changed by a command.

### Before you update

1. Quit the app, build it again (README, "Build it"), start it.
2. Press **Repair hooks**: the relay changed. Without it, "Really done?", "Going in circles", "Careful!", "My rules" and "Undo" do
   not see what they need.
3. **Undo**, **Coordination** and **Project health** do nothing until you turn them on or set them up.

## 1.1.0

Added

- Codex sessions: faces, badges, satellites and activity, through the same relay (`--agent codex`). See
  "Codex sessions" in the README.
- An optional diagnostic trace, off by default, that holds technical names only. See SECURITY.md.

Changed

- The relay sends the kind of a notification instead of its text.
- The relay sends an event again when the app is too busy to take it, within its time limit.
- The app reads hooks in a limited number of slots and handles them one at a time, in order.

Fixed

- After a rebuild, the hooks button says **Repair hooks** when the relay in use is not the new one. Before, it
  stayed on **Remove hooks** and the old relay kept running.
- Two sessions opened within a minute could be taken for the same one.
- A late event no longer brings back the face of a session that ended.
- Every visible face has its satellite on the map, and both leave together.
- A folder outside the known projects shows its whole name.
- Recaps count each tool call once.
- Faces board: a click with a small move opens the card, and a tile that goes away while pressed no longer
  blocks the next clicks.

After updating, press **Repair hooks**: the relay changed.

## 1.0.0

First public release.
