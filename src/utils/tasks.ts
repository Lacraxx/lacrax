import type {
  Chore,
  Decision,
  Message,
  Prompt,
  RequestKind,
  Status,
  Task,
  Verb,
} from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { aiNames } from './ais';
import { fileName, formatMoment } from './format';

// With nobody to ask. It is told in amber wherever it is chosen.
export const FREE = 'bypassPermissions';
// Alone, but for what cannot be undone.
export const AUTO = 'auto';

export const permissionModes = (t: T) =>
  [
    [
      AUTO,
      t`Auto`,
      t`It works alone. It asks you before uploading, publishing or anything dangerous`,
    ],
    ['default', t`Ask for permission`, t`It asks before changing or running something`],
    [
      FREE,
      t`Without asking`,
      t`It does everything without asking you, also deleting, uploading and publishing`,
    ],
    ['plan', t`Plan only`, t`It reads and proposes. It changes nothing`],
  ] as const;

// One that nobody knows is told as the one that asks: never as more than it is.
export const modeOf = (t: T, permissions: string) => {
  const modes = permissionModes(t);
  const [id, name, note] = modes.find(([id]) => id === permissions) ?? modes[1]!;
  return { id, name, note, isFree: id === FREE };
};

const statusLabels = (t: T): Record<Status, string> => ({
  queued: t`Queued`,
  running: t`In progress`,
  permission: t`Permission`,
  question: t`Question`,
  stopped: t`Stopped`,
  limit: t`Limit reached`,
  idle: t`Finished`,
});

// The person went back to before its first message, or it has not had one.
export const isEmpty = (t: Task) => t.status === 'idle' && !t.decision;

export const statusOf = (t: T, task: Task) => {
  if (task.status !== 'idle') return statusLabels(t)[task.status];
  return isChat(task) ? t`Chat` : isEmpty(task) ? t`Not started` : statusLabels(t).idle;
};

// With no project: it opens no folder of the person.
export const isChat = (t: Pick<Task, 'project'>) => !t.project;

// Its AI gives it a title once there is a subject: until then, nobody has to read "hello".
export const titleOf = (t: T, task: Task) =>
  task.is_named ? task.title : isChat(task) ? t`New chat` : t`New task`;

// Its agent does not go on until the person says something.
export const isBlocked = (t: Task) =>
  ['permission', 'question', 'stopped', 'limit'].includes(t.status);

// It ended, one way or another, and nobody has opened it since.
export const isNews = (t: Task) => !t.is_seen && ['idle', 'stopped', 'limit'].includes(t.status);

// A chat with an answer that nobody has read. It holds nobody up.
export const isUnread = (t: Task) => isChat(t) && t.status === 'idle' && !t.is_seen;

// Its agent waits, or it ended and that is news: with ten of them, what is urgent would be lost.
export const needsYou = (t: Task) =>
  t.status === 'permission' || t.status === 'question' || (isNews(t) && !isUnread(t));

// Something to begin with, over another one of them but never over what the person wrote.
export const beginWith = (written: string, given: string, all: string[]) =>
  !written.trim() || all.includes(written) ? given : `${written.trimEnd()}\n${given}`;

export const isActive = (t: Task) => ['queued', 'running', 'permission'].includes(t.status);

// Its AI let nothing through: signing in again is what it takes.
export const isSignedOut = (t: Task) =>
  t.status === 'stopped' &&
  ['claude_signed_out', 'codex_signed_out'].includes(t.decision?.reason ?? '');

// In the queue until its AI has plan left again.
export const waitsForLimit = (t: Task) => t.status === 'queued' && t.starts_at > 0;

// Its agent is alive: at work, or waiting for a permission.
export const hasAgent = (t: Task) => t.status === 'running' || t.status === 'permission';

// The one that has its folder, for a task that cannot work meanwhile in a copy of it.
export const aheadOf = (task: Task, all: Task[]) => all.find((x) => x.id === task.behind);

export const emptyPrompt = (
  o: Pick<Prompt, 'ai' | 'model' | 'effort' | 'permissions'>,
): Prompt => ({
  text: '',
  images: [],
  attached: [],
  comments: [],
  ai: o.ai,
  agent: '',
  model: o.model,
  effort: o.effort,
  permissions: o.permissions,
});

export const joinPrompts = (before: Prompt, after: Prompt): Prompt => ({
  ...before,
  text: [before.text, after.text].filter((text) => text.trim()).join('\n\n'),
  images: [...before.images, ...after.images],
  attached: [...before.attached, ...after.attached],
});

// "claude-haiku-4-5-20251001" becomes "Haiku 4.5", and "gpt-6-luna", "GPT-6-Luna".
export function modelLabel(model: string) {
  if (model.startsWith('gpt-'))
    return `GPT${model.slice(3).replace(/-[a-z]/g, (x) => x.toUpperCase())}`;
  const p = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?!\d)/.exec(model);
  return p ? `${p[1]![0]!.toUpperCase()}${p[1]!.slice(1)} ${p[2]}${p[3] ? '.' + p[3] : ''}` : model;
}

// What answered or, before it does, what it was asked for: "opus" becomes "Opus".
export function modelName(t: T, { model, actual_model }: Task) {
  const asked = modelLabel(model);
  return (
    modelLabel(actual_model) || `${asked.slice(0, 1).toUpperCase()}${asked.slice(1)}` || t`Default`
  );
}

const requests = (t: T, who: string): Record<RequestKind, string> => ({
  command: t`${who} wants to run a command`,
  edit: t`${who} wants to edit a file`,
  write: t`${who} wants to write a file`,
  delete: t`${who} wants to delete a file`,
  changes: t`${who} wants to change several files`,
  read: t`${who} wants to read a file`,
  web_page: t`${who} wants to open a web page`,
  web_search: t`${who} wants to search the web`,
  plan: t`${who} proposes a plan and asks to start`,
  tool: t`${who} wants to use a tool`,
});
// A command that the person knows by another name.
const wantsTo = (t: T, who: string): Record<Chore, string> => ({
  test: t`${who} wants to run the tests`,
  install: t`${who} wants to install packages`,
  commit: t`${who} wants to make a commit`,
  push: t`${who} wants to upload to GitHub`,
  pull_request: t`${who} wants to open a pull request`,
});
export const requestTitle = (t: T, d: Decision, who: string, wants?: Chore | null) =>
  wants ? wantsTo(t, who)[wants] : requests(t, who)[d.kind ?? 'tool'];

const EDITS: (RequestKind | undefined)[] = ['edit', 'write', 'delete', 'changes'];
export const isEdit = (d: Decision) => EDITS.includes(d.kind);

// Present tense while it runs, past once done.
export const verbs = (t: T): Record<Verb, [now: string, done: string]> => ({
  read: [t`Reads`, t`Read`],
  edit: [t`Edits`, t`Edited`],
  write: [t`Writes`, t`Wrote`],
  delete: [t`Deletes`, t`Deleted`],
  run: [t`Runs`, t`Ran`],
  search: [t`Searches`, t`Searched`],
  open: [t`Opens`, t`Opened`],
  delegate: [t`Delegates`, t`Delegated`],
  use: [t`Uses`, t`Used`],
  propose: [t`Proposes a plan`, t`Proposed a plan`],
});

// What a command is for says more than its letters.
export const chores = (t: T): Record<Chore, [now: string, done: string]> => ({
  test: [t`Runs the tests`, t`Ran the tests`],
  install: [t`Installs packages`, t`Installed packages`],
  commit: [t`Makes a commit`, t`Made a commit`],
  push: [t`Uploads to GitHub`, t`Uploaded to GitHub`],
  pull_request: [t`Opens a pull request`, t`Opened a pull request`],
});

// A denied action never happened: it was asked. And of one that was cut short nobody knows.
export const verbFor = (t: T, x: Message) =>
  x.denied ? t`Asked` : verbs(t)[x.verb ?? 'use'][x.live || x.unfinished ? 0 : 1];

export const OF_A_FILE: Verb[] = ['read', 'edit', 'write', 'delete'];

// On what, in one line: a file, by its name.
export const subjectOf = ({ verb, text }: { verb: Verb | null; text: string }) =>
  verb && OF_A_FILE.includes(verb) ? fileName(text) : text.split('\n', 1)[0]!;

const doingLine = (t: T, doing: NonNullable<Task['doing']>) =>
  `${verbs(t)[doing.verb][0]} ${subjectOf(doing)}`.trim();

// What is asked of git needs the folder itself, and there one goes after the other.
export function startsAfter(t: T, ahead: Task) {
  const title = titleOf(t, ahead);
  return t`It starts when “${title}” ends`;
}

// The second line of a task in the queue: what it needs and where, or what its agent is on.
export function taskLine(t: T, x: Task, project: string, ahead?: Task): string {
  switch (x.status) {
    case 'idle':
      if (isChat(x)) return t`Chat`;
      return isEmpty(x) ? t`Not started, in ${project}` : t`Finished in ${project}`;
    case 'permission':
      return isChat(x) ? t`Permission in a chat` : t`Permission in ${project}`;
    case 'question':
      return t`Question in ${project}`;
    case 'stopped':
      return isChat(x) ? t`Stopped in a chat` : t`Stopped in ${project}`;
    case 'limit': {
      const name = aiNames[x.ai];
      return t`Limit reached on ${name}`;
    }
    case 'running':
      return x.doing ? doingLine(t, x.doing) : t`Thinking…`;
    case 'queued': {
      const [name, moment] = [aiNames[x.ai], formatMoment(x.starts_at)];
      if (waitsForLimit(x)) return t`Waits for ${name} until ${moment}`;
      return ahead ? startsAfter(t, ahead) : t`Starting…`;
    }
  }
}
