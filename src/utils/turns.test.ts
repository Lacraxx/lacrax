import { verbaly } from 'verbaly/app';
import { expect, test } from 'vitest';
import type { Message, Verb } from '@lacrax/lib/api';
import { applyLanguage } from '@lacrax/lib/i18n';
import { message } from '@lacrax/test/backend';
import {
  hasColumns,
  lastLine,
  marksOf,
  onlyLooked,
  outcomeOf,
  partsOf,
  resultsOf,
  summaryOf,
  toldOf,
  turnsOf,
} from './turns';

const { t } = verbaly;
const you = (text: string) => message({ kind: 'user', text });
const says = (text: string) => message({ text });
const did = (verb: Verb, text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb, text, ...change });
const summary = (...work: Message[]) => summaryOf(t, turnsOf(work, 'running')[0]!.work);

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

test('what it says once what it left running ends goes after its answer, and not in its place', () => {
  const again = message({ text: 'The server ended.', again: true });
  const all = [you('Start it'), did('run', 'npm run dev'), says('It is at localhost:5173.'), again];
  const turns = turnsOf(all, 'idle');
  expect(turns.map((turn) => turn.answer?.text)).toEqual([
    'It is at localhost:5173.',
    'The server ended.',
  ]);
  expect(turns.map((turn) => [!!turn.asked, turn.isLast])).toEqual([
    [true, false],
    [false, true],
  ]);
  // Also while it is still saying it
  expect(turnsOf(all, 'running')[0]!.answer?.text).toBe('It is at localhost:5173.');
  // With nothing said before, it is its answer like any other
  expect(turnsOf([you('Go on'), { ...again, text: 'Done' }], 'idle')).toHaveLength(1);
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

test('what it is on now is told once, and the last thing it said is in its place', () => {
  const parts = (status: 'works' | 'asks' | 'over', ...work: Message[]) => {
    const [turn] = turnsOf([you('Fix it'), ...work], status === 'over' ? 'idle' : 'running');
    const { done, now, words, isWriting } = partsOf(turn!, status);
    return [done.map((x) => x.text), now?.text, words?.text, isWriting];
  };
  const live = { live: true };
  const look = [says('Let me look'), did('read', 'a.ts')];
  const test = did('run', 'npm test', live);
  expect(parts('works')).toEqual([[], undefined, undefined, false]);
  // Its words stay while it goes on: they are not taken from who is reading them
  expect(parts('works', ...look)).toEqual([['a.ts'], undefined, 'Let me look', false]);
  expect(parts('works', ...look, test)).toEqual([['a.ts'], 'npm test', 'Let me look', false]);
  // Several at once: the last one, and the rest where they will stay
  const [one, two] = [did('read', 'b.ts', live), did('read', 'c.ts', live)];
  expect(parts('works', one, two)).toEqual([['b.ts'], 'c.ts', undefined, false]);
  // Nothing moves when it ends: its words were already where its answer goes
  const said = ['Let me look', 'a.ts'];
  expect(parts('works', ...look, says('Fixed'))).toEqual([said, undefined, 'Fixed', true]);
  expect(parts('over', ...look, says('Fixed'))).toEqual([said, undefined, 'Fixed', false]);
  // What it asks for is in its card, and nowhere else
  expect(parts('asks', ...look, test)).toEqual([['a.ts'], undefined, 'Let me look', false]);
});

test('what only looked is told from what left something different', () => {
  const looks = { looks: true };
  const hour = did('run', 'Get-Date', looks);
  expect(onlyLooked([says('Let me look'), did('read', 'a.ts'), hour])).toBe(true);
  // One that found nothing ends with an error, and it is still a look
  expect(onlyLooked([did('run', 'grep x .', { looks: true, error: true })])).toBe(true);
  for (const more of [
    did('run', 'npm test'),
    did('edit', 'a.ts'),
    did('run', 'ls', { looks: true, denied: 'person' }),
    message({ kind: 'said', text: 'In blue' }),
  ])
    expect(onlyLooked([hour, more])).toBe(false);
});

test('each thing is told with words: those of the window, or those of its AI', () => {
  const words = (step: Message) => Object.values(toldOf(t, step));
  const [live, about] = [{ live: true }, 'Shows the date.'];
  expect(words(did('read', 'src/a.ts', live))).toEqual(['Reads a.ts', 'src/a.ts', true]);
  expect(words(did('edit', 'a.ts'))).toEqual(['Edited a.ts', '', true]);
  const test = { chore: 'test', about: 'Run Vitest' } as const;
  expect(words(did('run', 'npm test', { ...test, ...live }))[0]).toBe('Runs the tests');
  expect(words(did('run', 'npm test', test))).toEqual(['Ran the tests', 'npm test', true]);
  expect(words(did('run', 'date', { about }))).toEqual(['Shows the date', 'date', true]);
  // With no words for it, its letters are needed
  expect(words(did('run', 'make\nall', live))).toEqual(['Runs', 'make', false]);
  // What the person decided is told as theirs, and only once it is over
  const allowed = { ...test, allowed: true };
  expect(words(did('run', 'npm test', allowed))[0]).toBe('You allowed');
  expect(words(did('run', 'npm test', { ...allowed, ...live }))[0]).toBe('Runs the tests');
  expect(words(did('run', 'npm test', { denied: 'person', error: true }))[0]).toBe('You denied');
});

test('what is summed up between two turns is in none of them, and in the middle of one it is', () => {
  const summed = (change: Partial<Message> = {}) => message({ kind: 'compacted', ...change });
  const said = [you('Fix it'), says('Fixed'), summed({ live: true, between_turns: true })];
  const [first, line, ...rest] = turnsOf(said, 'idle');
  expect([first!.isLast, first!.answer?.text, line!.compacted?.at]).toEqual([true, 'Fixed', 2]);
  expect(rest).toEqual([]);

  const work = [you('Fix it'), did('edit', 'a.ts'), summed({ live: true })];
  const { done, now } = partsOf(turnsOf(work, 'running')[0]!, 'works');
  expect([now?.kind, done.length]).toEqual(['compacted', 1]);

  const marks = (change: Partial<Message>) =>
    marksOf(t, [did('edit', 'a.ts'), summed(change)]).map((x) => x.text);
  expect(marks({})).toEqual(['It compacted the conversation']);
  for (const change of [{ live: true }, { error: true }, { unfinished: true }])
    expect(marks(change)).toEqual([]);
});

test('the summary names the files it changed and the commands it ran', async () => {
  const work = [
    did('read', 'src/a.ts'),
    did('read', 'src/b.ts'),
    did('write', 'src/new.ts'),
    did('edit', 'src/new.ts'),
    did('edit', 'src/cart.ts'),
    did('delete', 'src/old.ts'),
    did('run', 'npm test', { chore: 'test' }),
    did('run', 'node a.js'),
    did('run', 'npm test -- a', { chore: 'test' }),
    did('run', 'git status', { looks: true }),
  ];
  // What it only looked at is not what the person wants to know of it
  expect(summary(...work)).toBe(
    'Wrote new.ts, edited cart.ts, deleted old.ts, ran node a.js, and ran the tests',
  );
  await applyLanguage('es');
  expect(summary(...work)).toBe(
    'Escribió new.ts, cambió cart.ts, borró old.ts, ejecutó node a.js y ejecutó las pruebas',
  );
});

test('with many, it names the first ones and counts the rest', () => {
  const files = ['a.ts', 'b.ts', 'c.ts', 'd.ts', 'e.ts'].map((name) => did('edit', name));
  expect(summary(...files)).toBe('Edited a.ts, b.ts, c.ts, and 2 more');
  expect(summary(did('read', 'src/a.ts'))).toBe('Read a.ts');
  expect(summary(did('search', 'cart'), did('search', 'price'))).toBe('Searched 2 times');
  const [ls, pwd] = ['ls', 'pwd'].map((x) => did('run', x, { looks: true }));
  expect(summary(did('read', 'a.ts'), ls!)).toBe('Read a.ts and ran ls');
  expect(summary(ls!, pwd!)).toBe('Ran 2 commands');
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
  expect(summary(did('read', 'a.ts'), did('propose', ''))).toBe('Proposed a plan');
});

test('a command that failed and then passed is no longer news', () => {
  const marks = (...work: Message[]) => marksOf(t, turnsOf(work, 'running')[0]!.work);
  const failed = did('run', 'npm test', { error: true });
  expect(marks(failed)).toEqual([{ text: '1 command failed', isBad: true }]);
  expect(marks(failed, did('run', 'npm test'))).toEqual([]);
  // One that only looks and finds nothing says it with an error
  expect(marks(did('run', 'grep x .', { looks: true, error: true }))).toEqual([]);
  expect(marks(did('run', 'rm all', { denied: 'person', error: true }))).toEqual([
    { text: 'You denied 1', isBad: false },
  ]);
  expect(marks(did('run', 'npm test', { unfinished: true }))).toEqual([
    { text: 'It did not finish', isBad: false },
  ]);
});

test('what came of a part is what it changed and ran, each thing once', () => {
  const lines = { added: 2, removed: 1 };
  const test = did('run', 'npm test', { chore: 'test' });
  const look = did('run', 'ls', { looks: true });
  const edits = [did('edit', 'src/a.ts', { lines }), did('edit', 'src/a.ts', { lines })];
  expect(resultsOf(t, [look, ...edits, test, test])).toEqual([
    { name: 'Ran the tests' },
    { name: 'a.ts', lines: { added: 4, removed: 2 } },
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

test('what came of a turn is each file once, and how the tests came out the last time', () => {
  const lines = (added: number, removed: number) => ({ lines: { added, removed } });
  const of = (...work: Message[]) => outcomeOf(turnsOf(work, 'running')[0]!.work);
  const test = (result: string, change: Partial<Message> = {}) =>
    did('run', 'npm test', { chore: 'test', result, ...change });
  const edited = [did('edit', 'src/cart.ts', lines(4, 1)), did('edit', 'src/cart.ts', lines(2, 0))];
  expect(of(...edited, did('write', 'src/tax.ts', lines(9, 0)), did('read', 'a.ts'))).toEqual({
    files: ['cart.ts', 'tax.ts'],
    added: 15,
    removed: 1,
    tests: undefined,
  });
  const failed = test('Tests  1 failed | 5 passed (6)', { error: true });
  expect(of(failed).tests?.hasFailed).toBe(true);
  expect(of(failed, test('Files 3\n  Tests  87 passed (87)')).tests).toEqual({
    hasFailed: false,
    passed: 87,
  });
  for (const [result, passed] of [
    ['Test Suites: 3 passed, 3 total\nTests:       18 passed, 18 total', 18],
    ['===== 2 skipped, 7 passed in 0.52s =====', 7],
    ['ℹ tests 4\nℹ pass 4\nℹ fail 0', 4],
    // Several programs, each with its own: the sum of them is not said anywhere
    ['test result: ok. 12 passed; 0 failed\ntest result: ok. 3 passed; 0 failed', 0],
    ['All good', 0],
  ] as const)
    expect(of(test(result)).tests?.passed).toBe(passed);
  // Stopped halfway, or not allowed, nobody knows
  expect(of(test('', { unfinished: true })).tests).toBeUndefined();
  expect(of(test('', { denied: 'person' })).tests).toBeUndefined();
});
