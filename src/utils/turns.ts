import type { Aside, Lines, Message, Status, Todo, Verb } from '@lacrax/lib/api';
import { currentLocale, type T } from '@lacrax/lib/i18n';
import { fileName, shorten } from './format';
import { verbFor, verbs } from './tasks';

// A message, and its place in the whole conversation.
export type Step = Message & { at: number };

// From what the person asks to what the agent says at the end.
export interface Turn {
  asked?: Step;
  // In its place, and with nothing else: what was put aside there.
  aside?: Aside;
  // The same: its AI summed up all that came before.
  compacted?: Step;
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
    if (isAsked || !turns.length)
      turns.push({ ...empty, work: [], asked: isAsked ? step : undefined });
    const turn = turns.at(-1)!;
    if (message.kind === 'todos') turn.todos = message.todos;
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
const isLook = (m: Message) => isDone(m) && (m.verb === 'read' || m.verb === 'search');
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

// Something was done, and not only said: that goes in a box.
const hasSteps = (work: Step[]) =>
  work.some((step) => step.kind !== 'text' && step.kind !== 'compacted');

// What is told of a turn: what it did, what it is on now, and what it says beside its name.
export function partsOf({ work, todos, answer }: Turn, isWorking: boolean) {
  const isListed = todos.length > 0;
  if (!isWorking) {
    const isOnlySaid = !answer && !isListed && !hasSteps(work);
    const [done, words] = isOnlySaid ? [[], work] : [work, answer ? [answer] : []];
    return { done, words, isBoxed: isListed || hasSteps(done) };
  }
  // Nothing came after those words: they may be its answer, and then they are in their place.
  const last = work.at(-1);
  const words = last?.kind === 'text' ? [last] : [];
  // Of several at once, one. The others are told where they will stay.
  const isNow = (x: Step) => x.live && (x.kind === 'action' || x.kind === 'compacted');
  const now = words.length ? undefined : work.findLast(isNow);
  const done = work.filter((step) => step !== now && !words.includes(step));
  return { done, now, words, isBoxed: isListed || hasSteps(done) };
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
export function resultsOf(steps: Message[]) {
  const done = steps.filter((m) => isDone(m) && !m.live && !m.unfinished);
  const ran = new Set(done.filter((m) => m.verb === 'run').map((m) => m.text));
  const files = new Map<string, Lines>();
  for (const { text, lines } of done.filter(isChange)) {
    const { added, removed } = files.get(text) ?? { added: 0, removed: 0 };
    files.set(text, {
      added: added + (lines?.added ?? 0),
      removed: removed + (lines?.removed ?? 0),
    });
  }
  const results: { name: string; lines?: Lines }[] = [];
  ran.forEach((text) => results.push({ name: shorten(text, LONGEST) }));
  files.forEach((lines, path) => results.push({ name: fileName(path), lines }));
  return results;
}

// What it looks at in a row goes together. What it changes or runs is never put away.
export function blocksOf(work: Step[]): Step[][] {
  const blocks: Step[][] = [];
  for (const step of work) {
    const last = blocks.at(-1);
    if (last && isLook(step) && isLook(last[0]!)) last.push(step);
    else blocks.push([step]);
  }
  return blocks;
}

// A piece of a sentence, and whether it is the name of something.
export interface Words {
  text: string;
  isName?: boolean;
}

const inOrder = () => new Intl.ListFormat(currentLocale());
const ORDER: Verb[] = ['write', 'edit', 'delete', 'run', 'delegate', 'use', 'open', 'propose'];
const NAMED = 3;
const LONGEST = 40;

function named(t: T, all: string[]) {
  const names = [...new Set(all)];
  const more = names.length - NAMED;
  return inOrder().format(more > 0 ? [...names.slice(0, NAMED), t`${more} more`] : names);
}

// "Edited cart.ts, ran npm test, and read 2 files": all it did, without opening it.
export function summaryOf(t: T, work: Message[]): Words[] {
  const done = work.filter((m) => isDone(m) && !m.live && !m.unfinished);
  const of = (verb: Verb) => done.filter((m) => m.verb === verb).map((m) => m.text);
  const written = new Set(of('write'));
  const parts: { verb: Verb; what: string; isName: boolean }[] = [];
  for (const verb of ORDER) {
    const all = verb === 'edit' ? of(verb).filter((path) => !written.has(path)) : of(verb);
    const names = all.map((x) => (CHANGES.includes(verb) ? fileName(x) : shorten(x, LONGEST)));
    if (all.length) parts.push({ verb, what: named(t, names), isName: true });
  }
  const read = new Set(of('read'));
  if (read.size === 1) parts.push({ verb: 'read', what: fileName([...read][0]!), isName: true });
  else if (read.size)
    parts.push({
      verb: 'read',
      what: t`{${read.size} | one: # file | other: # files}`,
      isName: false,
    });
  const searches = of('search').length;
  if (searches)
    parts.push({
      verb: 'search',
      what: t`{${searches} | one: once | other: # times}`,
      isName: false,
    });

  // Nothing has ended yet: it says what it is on, or what it was not allowed.
  const last = work.findLast((m) => m.kind === 'action');
  if (!parts.length) {
    if (last)
      return [
        { text: `${verbFor(t, last)} ` },
        { text: shorten(last.text, LONGEST), isName: true },
      ];
    const clash = work.findLast((m) => m.kind === 'clash');
    return clash ? [{ text: clashLine(t, clash) }] : [];
  }
  return inOrder()
    .formatToParts(parts.map((_, i) => String(i)))
    .flatMap(({ type, value }): Words[] => {
      if (type === 'literal') return [{ text: value }];
      const { verb, what, isName } = parts[Number(value)]!;
      const [, said] = verbs(t)[verb];
      return [
        { text: `${value === '0' ? said : said.toLocaleLowerCase()}${what && ' '}` },
        { text: what, isName },
      ];
    });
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
      .filter((m) => m.verb === 'run' && actions.findLast((x) => isDone(x) && isSame(x, m))?.error)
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
