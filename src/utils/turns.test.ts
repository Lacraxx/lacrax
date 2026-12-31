import { verbaly } from 'verbaly/app';
import { expect, test } from 'vitest';
import type { Message, Verb } from '@lacrax/lib/api';
import { applyLanguage } from '@lacrax/lib/i18n';
import { message } from '@lacrax/test/backend';
import { blocksOf, hasColumns, lastLine, marksOf, partsOf, summaryOf, turnsOf } from './turns';

const { t } = verbaly;
const you = (text: string) => message({ kind: 'user', text });
const says = (text: string) => message({ text });
const did = (verb: Verb, text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb, text, ...change });
const summary = (...work: Message[]) =>
  summaryOf(t, turnsOf(work, 'running')[0]!.work)
    .map(({ text }) => text)
    .join('');

test('where two changes met and nothing was done, that is what its work says', () => {
  const clash = message({ kind: 'clash', text: 'src/cart.ts' });
  const line = 'Another change touched the same part of cart.ts';
  expect(summary(you('Add dates'), says('Done'), clash, says('Both are there'))).toBe(line);
  const work = [you('Add dates'), clash, did('edit', 'src/cart.ts'), says('Both are there')];
  expect(summary(...work)).toBe('Edited cart.ts');
});

test('a turn goes from what was asked to what the agent says at the end', () => {
  const said = [
    you('Fix it'),
    says('Let me look'),
    did('read', 'a.ts'),
    says('Fixed'),
    you('And?'),
    says('Yes'),
  ];
  const turns = turnsOf(said, 'idle');
  expect(turns.map(({ asked }) => asked?.text)).toEqual(['Fix it', 'And?']);
  expect(turns.map(({ answer }) => answer?.text)).toEqual(['Fixed', 'Yes']);
  expect(turns.map(({ work }) => work.map(({ text }) => text))).toEqual([
    ['Let me look', 'a.ts'],
    [],
  ]);
});

test('while it works, or if it stopped, the last thing it said is not its answer', () => {
  const said = [you('Fix it'), says('One'), you('And?'), says('Half wa')];
  const answers = (status: Parameters<typeof turnsOf>[1]) =>
    turnsOf(said, status).map(({ answer }) => answer?.text);
  for (const status of ['queued', 'running', 'permission', 'stopped', 'limit'] as const)
    expect(answers(status)).toEqual(['One', undefined]);
  for (const status of ['idle', 'question'] as const)
    expect(answers(status)).toEqual(['One', 'Half wa']);
});

test('what it is on now is told once, and what may be its answer is in its place', () => {
  const parts = (status: Parameters<typeof turnsOf>[1], ...work: Message[]) => {
    const [turn] = turnsOf([you('Fix it'), ...work], status);
    const { done, now, words, isBoxed } = partsOf(turn!, status === 'running');
    return [done.map((x) => x.text), now?.text, words.map((x) => x.text), isBoxed];
  };
  const live = { live: true };
  const look = [says('Let me look'), did('read', 'a.ts')];
  expect(parts('running')).toEqual([[], undefined, [], false]);
  expect(parts('running', ...look)).toEqual([['Let me look', 'a.ts'], undefined, [], true]);
  expect(parts('running', ...look, did('run', 'npm test', live))).toEqual([
    ['Let me look', 'a.ts'],
    'npm test',
    [],
    true,
  ]);
  // Several at once: the last one, and the rest where they will stay
  const [one, two] = [did('read', 'b.ts', live), did('read', 'c.ts', live)];
  expect(parts('running', one, two)).toEqual([['b.ts'], 'c.ts', [], true]);
  // Nothing moves when it ends: its words were already where its answer goes
  const said = ['Let me look', 'a.ts'];
  expect(parts('running', ...look, says('Fixed'))).toEqual([said, undefined, ['Fixed'], true]);
  expect(parts('idle', ...look, says('Fixed'))).toEqual([said, undefined, ['Fixed'], true]);
  // It was stopped before doing anything: all it said is there
  expect(parts('stopped', says('Half wa'))).toEqual([[], undefined, ['Half wa'], false]);
});

test('what is summed up between two turns is in none of them, and in the middle of one it is', () => {
  const summed = (change: Partial<Message> = {}) => message({ kind: 'compacted', ...change });
  const said = [you('Fix it'), says('Fixed'), summed({ live: true, between_turns: true })];
  const [first, line, ...rest] = turnsOf(said, 'idle');
  expect([first!.isLast, first!.answer?.text, line!.compacted?.at]).toEqual([true, 'Fixed', 2]);
  expect(rest).toEqual([]);

  const work = [you('Fix it'), did('edit', 'a.ts'), summed({ live: true })];
  const [turn] = turnsOf(work, 'running');
  const { done, now, isBoxed } = partsOf(turn!, true);
  expect([now?.kind, done.length, isBoxed]).toEqual(['compacted', 1, true]);
  // With nothing else done there is no box to open: its line is enough.
  const only = turnsOf([you('Hi'), summed(), says('Hello')], 'idle')[0]!;
  expect([partsOf(only, false).isBoxed, partsOf(only, false).done.length]).toEqual([false, 1]);

  const marks = (change: Partial<Message>) =>
    marksOf(t, [did('edit', 'a.ts'), summed(change)]).map((x) => x.text);
  expect(marks({})).toEqual(['It compacted the conversation']);
  for (const change of [{ live: true }, { error: true }, { unfinished: true }])
    expect(marks(change)).toEqual([]);
});

test('only what it looks at goes together: a change, a command or a failure stands alone', () => {
  const [turn] = turnsOf(
    [
      did('read', 'a.ts'),
      did('search', 'cart'),
      did('edit', 'a.ts'),
      did('edit', 'b.ts'),
      did('read', 'secret', { denied: 'person', error: true }),
      did('read', 'gone.ts', { error: true }),
      did('read', 'c.ts'),
      did('use', 'browser click'),
    ],
    'running',
  );
  const blocks = blocksOf(turn!.work).map((block) => block.map(({ text }) => text));
  expect(blocks[0]).toEqual(['a.ts', 'cart']);
  expect(blocks.slice(1).every((block) => block.length === 1)).toBe(true);
  expect(blocks).toHaveLength(7);
});

test('the summary names the files it changed and the commands it ran', async () => {
  const work = [
    did('read', 'src/a.ts'),
    did('read', 'src/b.ts'),
    did('write', 'src/new.ts'),
    did('edit', 'src/new.ts'),
    did('edit', 'src/cart.ts'),
    did('delete', 'src/old.ts'),
    did('run', 'npm test'),
    did('run', 'npm test'),
  ];
  expect(summary(...work)).toBe(
    'Wrote new.ts, edited cart.ts, deleted old.ts, ran npm test, and read 2 files',
  );
  await applyLanguage('es');
  expect(summary(...work)).toBe(
    'Escribió new.ts, editó cart.ts, borró old.ts, ejecutó npm test y leyó 2 archivos',
  );
});

test('with many, it names the first ones and counts the rest', () => {
  const files = ['a.ts', 'b.ts', 'c.ts', 'd.ts', 'e.ts'].map((name) => did('edit', name));
  expect(summary(...files)).toBe('Edited a.ts, b.ts, c.ts, and 2 more');
  expect(summary(did('read', 'src/a.ts'))).toBe('Read a.ts');
  expect(summary(did('search', 'cart'), did('search', 'price'))).toBe('Searched 2 times');
});

test('what has not ended is not told as done, not even in the summary', () => {
  const live = did('run', 'npm test', { live: true });
  expect(summary(did('edit', 'a.ts'), live)).toBe('Edited a.ts');
  expect(summary(live)).toBe('Runs npm test');
  expect(summary(did('run', 'rm all', { denied: 'person', error: true }))).toBe('Asked rm all');
});

test('a change that failed did not happen, and a command that failed did run', () => {
  const failed = { error: true, result: 'String to replace not found' };
  expect(summary(did('edit', 'a.ts', failed), did('run', 'npm test', failed))).toBe('Ran npm test');
  expect(summary(did('edit', 'a.ts', failed), did('edit', 'a.ts'))).toBe('Edited a.ts');
});

test('a plan has no name to say', () => {
  expect(summary(did('read', 'a.ts'), did('propose', ''))).toBe('Proposed a plan and read a.ts');
});

test('a command that failed and then passed is no longer news', () => {
  const marks = (...work: Message[]) => marksOf(t, turnsOf(work, 'running')[0]!.work);
  const failed = did('run', 'npm test', { error: true });
  expect(marks(failed)).toEqual([{ text: '1 command failed', isBad: true }]);
  expect(marks(failed, did('run', 'npm test'))).toEqual([]);
  expect(marks(did('run', 'rm all', { denied: 'person', error: true }))).toEqual([
    { text: 'You denied 1', isBad: false },
  ]);
  expect(marks(did('run', 'npm test', { unfinished: true }))).toEqual([
    { text: 'It did not finish', isBad: false },
  ]);
});

test('the last line of a command is told only if its end is here', () => {
  const line = (result: string, change: Partial<Message> = {}) =>
    lastLine(did('run', 'npm test', { result, ...change }));
  expect(line('Files  3\n   Tests   87 passed (87)\n\n')).toBe('Tests 87 passed (87)');
  expect(line('')).toBe('');
  expect(line('x\n6 passed', { left_out: 214 })).toBe('6 passed');
  // Of what is only the start, the last line is one from the middle
  expect(line('first\nsecond', { is_cut: true })).toBe('');
});

test('a table that was pasted is told from a text', () => {
  expect(hasColumns('File      | Lines\ncart.ts   |    12')).toBe(true);
  expect(hasColumns('One thing.  Another one, with two spaces after a period.')).toBe(false);
});
