import type { Aside, Message, Status, Verb } from '@lacrax/lib/api';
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
  work: Step[];
  answer?: Step;
  isLast: boolean;
}

// Until its turn ends, the last thing it said may not be the last.
const UNANSWERED: Status[] = ['queued', 'running', 'permission', 'stopped', 'limit'];

export function turnsOf(messages: Message[], status: Status): Turn[] {
  const turns: Turn[] = [];
  messages.forEach((message, at) => {
    const step = { ...message, at };
    if (message.aside) return void turns.push({ aside: message.aside, work: [], isLast: false });
    const isAsked = message.kind === 'user';
    if (isAsked || !turns.length)
      turns.push({ asked: isAsked ? step : undefined, work: [], isLast: false });
    if (!isAsked) turns.at(-1)!.work.push(step);
  });
  const last = turns.findLast((turn) => !turn.aside);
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

// The message that an answer goes back to: the last one that the person can go back to.
export const lastAsked = (messages: Message[] = []) => messages.findLast((m) => m.turn);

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
const hasSteps = (work: Step[]) => work.some((step) => step.kind !== 'text');

// What is told of a turn: what it did, what it is on now, and what it says beside its name.
export function partsOf({ work, answer }: Turn, isWorking: boolean) {
  if (!isWorking) {
    const isOnlySaid = !answer && !hasSteps(work);
    const [done, words] = isOnlySaid ? [[], work] : [work, answer ? [answer] : []];
    return { done, words, isBoxed: hasSteps(done) };
  }
  // Nothing came after those words: they may be its answer, and then they are in their place.
  const last = work.at(-1);
  const words = last?.kind === 'text' ? [last] : [];
  // Of several at once, one. The others are told where they will stay.
  const now = words.length ? undefined : work.findLast((x) => x.kind === 'action' && x.live);
  const done = work.filter((step) => step !== now && !words.includes(step));
  return { done, now, words, isBoxed: hasSteps(done) };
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
  if (!parts.length)
    return last
      ? [{ text: `${verbFor(t, last)} ` }, { text: shorten(last.text, LONGEST), isName: true }]
      : [];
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
  const marks: { text: string; isBad: boolean }[] = [];
  if (failed)
    marks.push({
      text: t`{${failed} | one: # command failed | other: # commands failed}`,
      isBad: true,
    });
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
