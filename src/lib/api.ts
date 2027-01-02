import { invoke } from '@tauri-apps/api/core';
import type {
  Agent,
  AgentPage,
  NewAgent,
  Ai,
  AiKind,
  AllowedCommand,
  AppState,
  Check,
  Context,
  DiffLine,
  FileChange,
  GitInfo,
  Github,
  ImageAttachment,
  Looked,
  Message,
  Pinnable,
  ProgramInfo,
  Project,
  ProjectChecks,
  ProjectPage,
  ProjectRepo,
  Prompt,
  RewindCheck,
  Said,
  Settings,
  Task,
  VoiceInfo,
  TaskChecks,
  TaskReview,
  ToAvoid,
  TrayLine,
  TrayWords,
} from './backend';

export type * from './backend';

export const api = {
  loadState: () => invoke<AppState>('load_state'),
  voiceInfo: () => invoke<VoiceInfo>('voice_info'),
  prepareVoice: () => invoke<void>('prepare_voice'),
  // `names`: how those of what the person works with are written.
  listen: (language: string, names: string[]) => invoke<void>('listen', { language, names }),
  // As they are, with nothing around them: there are many each second.
  hear: (samples: Float32Array) =>
    invoke<void>('hear', new Uint8Array(samples.buffer, samples.byteOffset, samples.byteLength)),
  // All that was said. It waits for the last words.
  stopListening: () => invoke<string>('stop_listening'),
  forgetListening: () => invoke<void>('forget_listening'),
  openMicrophoneSettings: () => invoke<void>('open_microphone_settings'),
  program: (ai: Ai) => invoke<ProgramInfo>('program_info', { ai }),
  refreshAccount: (ai: Ai) => invoke<void>('refresh_account', { ai }),
  updateProgram: (ai: Ai) => invoke<void>('update_program', { ai }),
  // Whether it already has a session. It lasts as long as its installer.
  installProgram: (ai: Ai) => invoke<boolean>('install_program', { ai }),
  stopInstalling: (ai: Ai) => invoke<void>('stop_installing', { ai }),
  // Whether the window where the person signs in has closed. If not, nobody can tell when it does.
  signIn: (ai: Ai) => invoke<boolean>('sign_in', { ai }),
  // Another one of Claude. `first`: how the one that was alone is called from now on.
  addAccount: (kind: AiKind) => invoke<Ai>('add_account', { kind }),
  renameAccount: (ai: Ai, name: string) => invoke<void>('rename_account', { ai, name }),
  // Its session and what its program keeps of it on this PC. Its conversations stay.
  removeAccount: (ai: Ai) => invoke<void>('remove_account', { ai }),
  git: () => invoke<GitInfo>('git_info'),
  // It lasts as long as its installer.
  installGit: () => invoke<void>('install_git'),
  stopInstallingGit: () => invoke<void>('stop_installing_git'),
  addProject: (path: string) => invoke<Project>('add_project', { path }),
  removeProject: (project: string) => invoke<void>('remove_project', { project }),
  renameProject: (project: string, name: string) =>
    invoke<void>('rename_project', { project, name }),
  pin: (what: Pinnable, id: string, on: boolean) => invoke<void>('pin', { what, id, on }),
  projectPage: (project: string) => invoke<ProjectPage>('project_page', { project }),
  // As they are now in its folder, which is what a new task finds.
  projectFiles: (project: string) => invoke<string[]>('project_files', { project }),
  projectChecks: (project: string) => invoke<ProjectChecks>('project_checks', { project }),
  // With nothing in `asked`, from the start. Otherwise, what the person wants to be different.
  proposeChecks: (project: string, ai: Ai, model: string, asked: string, language: string) =>
    invoke<void>('propose_checks', { project, ai, model, asked, language }),
  stopProposing: (project: string) => invoke<void>('stop_proposing', { project }),
  // The whole list, as the person has it in front.
  saveChecks: (project: string, checks: Check[]) =>
    invoke<void>('save_checks', { project, checks }),
  discardChecks: (project: string) => invoke<void>('discard_checks', { project }),
  checkAlone: (project: string, on: boolean) => invoke<void>('check_alone', { project, on }),
  taskChecks: (task: string) => invoke<TaskChecks>('task_checks', { task }),
  checkTask: (task: string, commands: string[]) => invoke<void>('check_task', { task, commands }),
  // Nothing: it was stopped before it ended.
  proposeToAvoid: (task: string, ai: Ai, model: string, language: string) =>
    invoke<ToAvoid[] | null>('propose_to_avoid', { task, ai, model, language }),
  stopToAvoid: (task: string) => invoke<void>('stop_to_avoid', { task }),
  stopChecks: (task: string) => invoke<void>('stop_checks', { task }),
  checkOutput: (task: string, command: string) => invoke<string>('check_output', { task, command }),
  openProjectFile: (project: string, file: string) =>
    invoke<void>('open_project_file', { project, file }),
  buildAgent: (prompt: Prompt, own: NewAgent) => invoke<string>('build_agent', { prompt, own }),
  bringAgent: (path: string) => invoke<string>('bring_agent', { path }),
  agentPage: (agent: string) => invoke<AgentPage>('agent_page', { agent }),
  tellAgent: (agent: string, prompt: Prompt) => invoke<void>('tell_agent', { agent, prompt }),
  // What got no answer, with all that went with it.
  askAgentAgain: (agent: string, prompt: Prompt) =>
    invoke<void>('ask_agent_again', { agent, prompt }),
  stopAgent: (agent: string) => invoke<void>('stop_agent', { agent }),
  approveAgent: (agent: string, proposal: string, seen: string) =>
    invoke<void>('approve_agent', { agent, proposal, seen }),
  discardProposal: (agent: string) => invoke<void>('discard_proposal', { agent }),
  deleteAgent: (agent: string) => invoke<void>('delete_agent', { agent }),
  // The id of the new one.
  duplicateAgent: (agent: string) => invoke<string>('duplicate_agent', { agent }),
  setAgentOptions: (agent: string, ai: Ai, model: string, effort: string, permissions: string) =>
    invoke<void>('set_agent_options', { agent, ai, model, effort, permissions }),
  // Only what the person changed: the rest may be on its way, and the window not know it yet.
  setAgentLook: (agent: string, change: Partial<Pick<Agent, 'name' | 'job' | 'face'>>) =>
    invoke<void>('set_agent_look', { agent, ...change }),
  turnHook: (agent: string, hook: string, on: boolean) =>
    invoke<void>('turn_hook', { agent, hook, on }),
  openAgentFile: (agent: string, file: string) => invoke<void>('open_agent_file', { agent, file }),
  saveTask: (project: string, prompt: Prompt) => invoke<void>('save_task', { project, prompt }),
  forgetSaved: (saved: string) => invoke<void>('forget_saved', { saved }),
  lookAt: (paths: string[]) => invoke<Looked>('look_at', { paths }),
  create: (project: string, prompt: Prompt) => invoke<Task>('create_task', { project, prompt }),
  rename: (task: string, title: string) => invoke<void>('rename_task', { task, title }),
  deleteTask: (task: string) => invoke<void>('delete_task', { task }),
  openFolder: (task: string) => invoke<void>('open_folder', { task }),
  // At work, as the person saw it: what it asked for since then is not answered with this.
  send: (task: string, prompt: Prompt, atWork = false) =>
    invoke<void>('send_message', { task, prompt, atWork }),
  // Nothing: its agent had already read it.
  takeBack: (task: string, said: string) => invoke<Said | null>('take_back', { task, said }),
  checkRewind: (task: string, turn: string) => invoke<RewindCheck>('check_rewind', { task, turn }),
  // The message that it went back to.
  rewind: (task: string, turn: string) => invoke<Said>('rewind_task', { task, turn }),
  recover: (task: string, aside: string) => invoke<void>('recover_aside', { task, aside }),
  see: (task: string) => invoke<void>('see_task', { task }),
  answer: (task: string, request: string, allow: boolean, message = '', always = false) =>
    invoke<void>('answer_permission', { task, request, allow, message, always }),
  stop: (task: string) => invoke<void>('stop_task', { task }),
  stopRunning: (task: string, id: string) => invoke<void>('stop_running', { task, id }),
  resume: (task: string, prompt: Prompt, otherwise: string) =>
    invoke<void>('resume_task', { task, prompt, otherwise }),
  waitForLimit: (task: string, prompt: Prompt, otherwise: string) =>
    invoke<void>('wait_for_limit', { task, prompt, otherwise }),
  github: () => invoke<Github>('github_info'),
  signInGithub: () => invoke<void>('sign_in_github'),
  projectRepos: () => invoke<ProjectRepo[]>('project_repos'),
  conversation: (task: string) => invoke<Message[]>('conversation', { task }),
  // How full it is. Asked for whole, its AI also says what fills it, which takes a second.
  context: (task: string, whole: boolean) => invoke<Context | null>('context', { task, whole }),
  // Now, or once its agent ends. Not wanted: it no longer waits for that.
  compact: (task: string, wanted: boolean) => invoke<void>('compact_task', { task, wanted }),
  setCompactAt: (task: string, tokens: number) => invoke<void>('set_compact_at', { task, tokens }),
  // Of a message, by the turn that keeps them. `waiting`: which one, if nobody has read it yet.
  pictures: (turn: string, waiting: string | null) =>
    invoke<ImageAttachment[]>('pictures', { turn, waiting }),
  changes: (task: string) => invoke<FileChange[]>('list_changes', { task }),
  diff: (task: string, path: string) => invoke<DiffLine[]>('file_diff', { task, path }),
  review: (task: string) => invoke<TaskReview>('task_review', { task }),
  // As it was when the person had it in front.
  seeFile: (task: string, path: string, version: string, on: boolean) =>
    invoke<void>('see_file', { task, path, version, on }),
  comment: (task: string, path: string, line: number, code: string, words: string) =>
    invoke<void>('add_comment', { task, path, line, code, words }),
  rewriteComment: (task: string, comment: string, words: string) =>
    invoke<void>('rewrite_comment', { task, comment, words }),
  forgetComments: (task: string, comments: string[]) =>
    invoke<void>('forget_comments', { task, comments }),
  files: (task: string) => invoke<string[]>('list_files', { task }),
  read: (task: string, path: string) => invoke<string>('read_file', { task, path }),
  openEditor: (task: string) => invoke<void>('open_editor', { task }),
  openProject: (project: string) => invoke<void>('open_project', { project }),
  openProjectFolder: (project: string) => invoke<void>('open_project_folder', { project }),
  openLink: (url: string) => invoke<void>('open_link', { url }),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  revokeCommand: (p: AllowedCommand) => invoke<void>('revoke_command', { ...p }),
  checkUpdate: () => invoke<string | null>('check_update'),
  notify: (words: { task: string; project: string; title: string; body: string }) =>
    invoke<void>('notify', words),
  downloadUpdate: () => invoke<void>('download_update'),
  installUpdate: (task: string) => invoke<void>('install_update', { task }),
  dismissNews: () => invoke<void>('dismiss_news'),
  updateTray: (words: TrayWords) => invoke<void>('update_tray', { words }),
  trayWords: () => invoke<TrayWords | null>('tray_words'),
  fitTrayMenu: (height: number) => invoke<void>('fit_tray_menu', { height }),
  closeTrayMenu: () => invoke<void>('close_tray_menu'),
  pressTray: (line: TrayLine) => invoke<void>('press_tray', { line }),
  stayOpen: () => invoke<void>('stay_open'),
  quit: () => invoke<void>('quit'),
  diagnosis: () => invoke<string>('diagnosis'),
};
