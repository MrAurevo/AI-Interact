// The only file of ui/ that talks to the coordination commands (a Rust test reads it).
// `get_coordination({ open })` doubles as the "view is open" signal: the backend counts the view as open for 25 s after the
// last `open: true` and stops reading at once on `open: false`. No command of this file exists in browser mode.
export function createCoordinationApi(invoke) {
  return {
    get: (open) => invoke('get_coordination', { open: !!open }),
    // Windows' own folder window: the path picked, null when the user gave up. Nothing is read there.
    chooseFolder: () => invoke('choose_project_folder'),
    // What the folder the user names already has to coordinate several AIs: one look, known names only. `denied`: forbidden folders typed
    // in the form and not saved yet.
    look: (path, denied = []) => invoke('look_for_coordination', { path, denied }),
    /** The AIs and the agents already there, `also` = `{ files, dirs, agentDirs }`: what the owner added to the folder of the project. */
    lookAgents: (path, also, denied = []) => invoke('look_for_agents', { path, also, denied }),
    // The projects that already have conversations with Claude or Codex, and the conversations of one of them: titles and dates only, never
    // what was said. Then one of them, or a new one with the message in it, opened in the app of that AI.
    projects: () => invoke('list_coordination_projects'),
    talks: (path, denied = []) => invoke('list_coordination_talks', { path, denied }),
    /** Yes or no: the Claude app has the conversation of this tile among its archived ones. */
    talkArchived: (key) => invoke('is_coordination_talk_archived', { key }),
    openTalk: (key, { ai, id = '', text = '' }) => invoke('open_coordination_talk', { key, ai, id, text }),
    // What to paste in a terminal when its app cannot take the conversation: `{ command }`, '' when the program was not found.
    talkCommand: (key, { ai, id }) => invoke('coordination_talk_command', { key, ai, id }),
    // The button "Create": adds the project when it is new, gives the identifier and keeps the tile. Nothing is written in the project.
    create: (ask) => invoke('create_coordination', { ask }),
    // A finished mission: `wait` for the next one with the same team, `close` it, or `ask` again. Kept by the app, never written in a document.
    settle: (key, choice) => invoke('settle_coordination', { key, choice }),
    // A team found at work: followed, no longer proposed, or no longer followed. Then how it is shown: a name of the owner's own ('' gives
    // the first one back), one more conversation of the project, one less, and who leads. Nothing is said to the AIs.
    followTeam: (key) => invoke('follow_team', { key }),
    ignoreTeam: (key) => invoke('ignore_team', { key }),
    leaveTeam: (key) => invoke('leave_team', { key }),
    nameTeammate: (team, member, name) => invoke('name_teammate', { team, member, name }),
    addTeammate: (team, other) => invoke('add_teammate', { team, other }),
    dropTeammate: (team, member) => invoke('drop_teammate', { team, member }),
    leadTeam: (team, member) => invoke('lead_team', { team, member }),
    // The conversation behind a card, opened in the app of its AI, and the one the owner picks for it (`null` forgets the choice). Keys of
    // the snapshot only: no link, no path, no identifier.
    showTalk: (key) => invoke('open_talk', { key }),
    pickTalk: (card, key) => invoke('choose_talk', { card, key }),
    forgetMade: (key) => invoke('forget_coordination', { key }),
    // Windows' own window to pick files: `[{ path, state }]`, empty when the user gave up.
    chooseFiles: (start) => invoke('choose_coordination_files', { start }),
    // The same for one whole folder: `{ path, state, files }`, null when the user gave up.
    chooseDir: (start) => invoke('choose_coordination_dir', { start }),
    // A document of a coordination folder, by the key of the snapshot and its name: the page never sends a path.
    readDoc: (key, name) => invoke('read_coordination_doc', { key, name }),
    showDoc: (key, name) => invoke('show_coordination_doc', { key, name }),
    // The three below act on a coordination folder, on the user's click only: a new takeover document (never over a file), the list of
    // what a closed mission leaves, and the ticked documents to the Recycle Bin. `ticked`: `[{ name, stamp }]` of that list.
    writeResume: (key, name, text) => invoke('write_coordination_resume', { key, name, text }),
    papers: (key) => invoke('list_coordination_papers', { key }),
    tidy: (key, ticked) => invoke('tidy_coordination_papers', { key, ticked }),
    set: (change) => invoke('set_coordination', { change }),
    // Ids of the snapshot only: what was looked at is kept by the app, never written in a document.
    markAlerts: (ids, seen) => invoke('mark_coordination_alerts', { ids, seen: !!seen }),
  };
}
