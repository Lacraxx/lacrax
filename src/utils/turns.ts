import type { Aside, Chore, Lines, Message, Status, Todo, Verb } from '@lacrax/lib/api';
import { currentLocale, type T } from '@lacrax/lib/i18n';
import { fileName, shorten } from './format';
import { chores, OF_A_FILE, subjectOf, verbFor, verbs } from './tasks';

// A message, and its place in the whole conversation.
export type Step = Message & { at: number };

// From what the person asks to what the agent says at the end.
export interface Turn {
  asked?: Step;
  // In its place, and with nothing else: what was put aside there.
  aside?: Aside;
  // The same: its AI summed up all that came before.
  compacted?: Step;
  // Another AI answers from here on.
  switched?: Step;
  work: Step[];
  // The list that its AI made of that work, if it made one.
  todos: Todo[];
  answer?: Step;
  isLast: boolean;
}

// Until its turn ends, the last thing it said may not be the last.
const UNANSWERED: Status[] = ['queued', 'running', 'permission', 'stopped', 'limit'];

export function turnsOf(messages: Message[], status: Status): Turn[] {
  const turns: Turn[] = [];
  messages.forEach((message, at) => {
    const step = { ...message, at };
    const empty = { work: [], todos: [], isLast: false };
    if (message.aside) return void turns.push({ ...empty, aside: message.aside });
    if (message.between_turns) return void turns.push({ ...empty, compacted: step });
    const isAsked = message.kind === 'user';
    // What it said before is its answer, and this does not take its place.
    const isAgain = message.again && !!turns.at(-1)?.work.length;
    if (isAsked || isAgain || !turns.length)
      turns.push({ ...empty, work: [], asked: isAsked ? step : undefined });
    const turn = turns.at(-1)!;
    if (message.kind === 'todos') turn.todos = message.todos;
    else if (message.kind === 'switched') turn.switched = step;
    else if (!isAsked) turn.work.push(step);
  });
  const last = turns.findLast((turn) => !turn.aside && !turn.compacted);
  turns.forEach((turn) => {
    turn.isLast = turn === last;
    const isOver = !turn.isLast || !UNANSWERED.includes(status);
    if (isOver && turn.work.at(-1)?.kind === 'text') turn.answer = turn.work.pop();
  });
  return turns;
}

// It happened. A command that failed did run; a file that could not be edited is as it was.
const isDone = (m: Message) => m.kind === 'action' && !m.denied && (!m.error || m.verb === 'run');
const LOOKS: (Verb | null)[] = ['read', 'search', 'open'];
// After it all is as it was, also if it found nothing.
const isLook = (m: Message) =>
  m.kind === 'action' && !m.denied && (m.looks || LOOKS.includes(m.verb));
const CHANGES: (Verb | null)[] = ['edit', 'write', 'delete'];
export const isChange = (m: Message) => isDone(m) && CHANGES.includes(m.verb);

// The attempt that the person has just gone back from: they have asked for nothing since.
export function lastAttempt(messages: Message[] = []) {
  const aside = messages.at(-1)?.aside;
  return aside?.messages.some((m) => m.kind === 'action' && isDone(m)) ? aside : undefined;
}

// What a message says of the changes, when that is what it says.
export const commentsOn = (t: T, many: number) =>
  t`{${many} | one: # comment on the changes | other: # comments on the changes}`;

// What it ran since that message. Nobody can say what each one did out of the files.
export function commandsSince(messages: Message[], message: Message) {
  const since = messages.slice(messages.findIndex((m) => m.turn === message.turn));
  const ran = since.filter((m) => m.kind === 'action' && m.verb === 'run' && !m.denied);
  return [...new Set(ran.map((m) => m.text))];
}

// It only looked, and said what it was doing: none of that is worth a line of its own.
export const onlyLooked = (work: Message[]) => work.every((m) => m.kind === 'text' || isLook(m));

// What is told of a turn: what it did, what it is on now, and the last thing that it said.
export function partsOf({ work, answer }: Turn, status: 'works' | 'asks' | 'over') {
  const words = answer ?? work.findLast((m) => m.kind === 'text');
  const isNow = (x: Step) => x.live && (x.kind === 'action' || x.kind === 'compacted');
  const isWriting = status === 'works' && !!words && words === work.at(-1);
  // Of several at once, one. The others are told where they will stay.
  const now = status === 'works' && !isWriting ? work.findLast(isNow) : undefined;
  // What it asks for is in its card, and only there.
  const isAsked = (step: Step) => status === 'asks' && isNow(step);
  const done = work.filter((step) => step !== now && step !== words && !isAsked(step));
  return { done, now, words, isWriting };
}

// What was done before the list was made, and what for each part of it.
export function listedOf(work: Step[], todos: Todo[]) {
  const before: Step[] = [];
  const parts = todos.map((todo) => ({ todo, steps: [] as Step[] }));
  let now: string | null = null;
  for (const step of work) {
    // What the person wrote meanwhile goes where it was read.
    now = step.todo ?? now;
    (parts.find(({ todo }) => todo.id === now)?.steps ?? before).push(step);
  }
  return { before, parts };
}

// What is left of a part once it is done: what it ran, and each file that it changed, once.
export function resultsOf(t: T, steps: Message[]) {
  const done = steps.filter((m) => isDone(m) && !m.live && !m.unfinished && !isLook(m));
  const ran = new Set(done.filter((m) => m.verb === 'run').map((m) => shortOf(t, m)));
  const files = new Map<string, Lines>();
  for (const { text, lines } of done.filter(isChange)) {
    const { added, removed } = files.get(text) ?? { added: 0, removed: 0 };
    files.set(text, {
      added: added + (lines?.added ?? 0),
      removed: removed + (lines?.removed ?? 0),
    });
  }
  const results: { name: string; lines?: Lines }[] = [];
  ran.forEach((name) => results.push({ name }));
  files.forEach((lines, path) => results.push({ name: fileName(path), lines }));
  return results;
}

// How many passed, in the words of Vitest and Jest, of pytest and of Node. Of others, nobody says.
const PASSED = [
  /^\s*Tests:?\s.*?(\d+) passed/m,
  /^=*\s*(?:.*, )?(\d+) passed.* in [\d.]+s/m,
  /^(?:#|ℹ) pass (\d+)$/m,
];

// What came of a turn: each file once, by its name, and the last time that the tests were run.
export function outcomeOf(steps: Message[]) {
  const changed = steps.filter((m) => isChange(m) && !m.live && !m.unfinished);
  const files = [...new Set(changed.map((m) => m.text))].map(fileName);
  const sum = (key: keyof Lines) => changed.reduce((n, m) => n + (m.lines?.[key] ?? 0), 0);
  const ran = steps.findLast((m) => isDone(m) && m.chore === 'test' && !m.live && !m.unfinished);
  const passed = PASSED.map((words) => words.exec(ran?.result ?? '')?.[1]).find(Boolean);
  const tests = ran && { hasFailed: ran.error, passed: Number(passed ?? 0) };
  return { files, added: sum('added'), removed: sum('removed'), tests };
}

// A command in its place: by what it is for, or by its first letters.
const shortOf = (t: T, { chore, text }: Message) =>
  chore ? chores(t)[chore][1] : shorten(text, LONGEST);

// What it does, in words, and the letters of it. Of what nobody has words for, both are needed.
export function toldOf(t: T, step: Message): { words: string; code: string; isWhole: boolean } {
  const { verb, about, chore, text } = step;
  const code = text.split('\n', 1)[0]!;
  // What the person decided is told as theirs, once it is over: here they look for it later.
  if (step.denied)
    return {
      words: step.denied === 'person' ? t`You denied` : verbFor(t, step),
      code,
      isWhole: false,
    };
  const isOver = !step.live && !step.unfinished;
  if (step.allowed && isOver) return { words: t`You allowed`, code, isWhole: false };
  if (chore) return { words: chores(t)[chore][isOver ? 1 : 0], code, isWhole: true };
  if (about) return { words: about.replace(/[.…]+$/, ''), code, isWhole: true };
  const name = subjectOf(step);
  if (verb && OF_A_FILE.includes(verb))
    return { words: `${verbFor(t, step)} ${name}`, code: name === code ? '' : code, isWhole: true };
  return { words: verbFor(t, step), code, isWhole: !code };
}

const inOrder = () => new Intl.ListFormat(currentLocale());
const CHORES: Chore[] = ['install', 'test', 'commit', 'push', 'pull_request'];
const AFTER: Verb[] = ['delegate', 'use', 'propose'];
const NAMED = 3;
const LONGEST = 40;

function named(t: T, all: string[]) {
  const names = [...new Set(all)];
  const more = names.length - NAMED;
  return inOrder().format(more > 0 ? [...names.slice(0, NAMED), t`${more} more`] : names);
}

// "Edited cart.ts and ran the tests": what is different now or, with nothing, what it looked at.
export function summaryOf(t: T, work: Message[]): string {
  const done = work.filter((m) => isDone(m) && !m.live && !m.unfinished);
  const own = done.filter((m) => !isLook(m));
  const of = (verb: Verb, all: Message[]) => all.filter((m) => m.verb === verb).map((m) => m.text);
  const parts: string[] = [];
  const add = (verb: Verb, what: string) => parts.push(`${verbs(t)[verb][1]} ${what}`.trim());

  const written = new Set(of('write', own));
  for (const verb of ['write', 'edit', 'delete'] as const) {
    const all = of(verb, own).filter((path) => verb !== 'edit' || !written.has(path));
    if (all.length) add(verb, named(t, all.map(fileName)));
  }
  const ran = own.filter((m) => m.verb === 'run');
  const unknown = ran.filter((m) => !m.chore).map((m) => shorten(m.text, LONGEST));
  if (unknown.length) add('run', named(t, unknown));
  for (const chore of CHORES)
    if (ran.some((m) => m.chore === chore)) parts.push(chores(t)[chore][1]);
  for (const verb of AFTER) {
    const all = of(verb, own);
    if (all.length)
      add(
        verb,
        named(
          t,
          all.map((x) => shorten(x, LONGEST)),
        ),
      );
  }

  if (!parts.length) {
    const [read, looked] = [new Set(of('read', done)), of('run', done)];
    const [files, commands] = [read.size, looked.length];
    const times = of('search', done).length;
    const opened = of('open', done).map((x) => shorten(x, LONGEST));
    if (files > 1) add('read', t`{${files} | one: # file | other: # files}`);
    else if (files) add('read', fileName([...read][0]!));
    if (times) add('search', t`{${times} | one: once | other: # times}`);
    if (opened.length) add('open', named(t, opened));
    if (commands > 1) add('run', t`{${commands} | one: # command | other: # commands}`);
    else if (commands) add('run', shorten(looked[0]!, LONGEST));
  }
  if (!parts.length) {
    // Nothing has ended yet: it says what it is on, or what it was not allowed.
    const last = work.findLast((m) => m.kind === 'action');
    if (last) return `${verbFor(t, last)} ${shorten(last.text, LONGEST)}`;
    const clash = work.findLast((m) => m.kind === 'clash');
    if (clash) return clashLine(t, clash);
    const said = work.findLast((m) => m.kind === 'said');
    if (said) return said.waiting ? t`It did not read this message` : t`It read your message`;
    return '';
  }
  // Only the first one begins the sentence.
  const begun = ([first = '', ...rest]: string) => first.toLocaleLowerCase() + rest.join('');
  return inOrder().format(parts.map((part, i) => (i ? begun(part) : part)));
}

// Two agents, or one and the person, changed the same: its AI puts both together from there on.
export const clashLine = (t: T, { text }: Message) => {
  const files = named(t, text.split('\n').map(fileName));
  return t`Another change touched the same part of ${files}`;
};

// What the person has to know of a turn that is folded.
export function marksOf(t: T, work: Message[]) {
  const actions = work.filter((m) => m.kind === 'action');
  const isSame = (a: Message, b: Message) => a.verb === b.verb && a.text === b.text;
  // One that failed and then passed is no longer news.
  const failed = new Set(
    actions
      .filter((m) => m.verb === 'run' && !isLook(m))
      .filter((m) => actions.findLast((x) => isDone(x) && isSame(x, m))?.error)
      .map((m) => m.text),
  ).size;
  const denied = actions.filter((m) => m.denied).length;
  const marks: { text: string; isBad: boolean; isInside?: boolean }[] = [];
  if (failed)
    marks.push({
      text: t`{${failed} | one: # command failed | other: # commands failed}`,
      isBad: true,
    });
  // From there on it may have forgotten something of what it was told.
  if (work.some((m) => m.kind === 'compacted' && !m.live && !m.error && !m.unfinished))
    marks.push({ text: t`It compacted the conversation`, isBad: false, isInside: true });
  if (denied) marks.push({ text: t`You denied ${denied}`, isBad: false });
  if (actions.at(-1)?.unfinished) marks.push({ text: t`It did not finish`, isBad: false });
  return marks;
}

// How a command ended: its last line, which is where most of them say it.
export function lastLine({ result, is_cut }: Message) {
  // What is here is its start, and nobody knows how it ended.
  if (is_cut) return '';
  const lines = result.split('\n').map((line) => line.trim());
  return lines.findLast(Boolean)?.replace(/\s+/g, ' ') ?? '';
}

// A table or a log that was pasted: its columns are only read if they stay aligned.
export const hasColumns = (text: string) =>
  text.split('\n').filter((line) => /\S {2,}\S/.test(line)).length > 1;
