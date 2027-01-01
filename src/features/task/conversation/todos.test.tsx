import { fireEvent, screen, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { Message, Status, Todo } from '@lacrax/lib/api';
import { message, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { chat, open } from '@lacrax/test/window';

moveClock();

const NAMES = ['Look at the orders', 'Make the file', 'Try it'];
const list = (...states: Todo['state'][]) =>
  message({
    kind: 'todos',
    todos: states.map((state, i) => ({ id: `${i + 1}`, text: NAMES[i]!, state })),
  });
const did = (verb: Message['verb'], text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb, text, ...change });
const asked = message({ kind: 'user', text: 'Export it' });
const WORK = [
  did('read', 'src/before.ts'),
  did('edit', 'src/orders.ts', { todo: '1', lines: { added: 3, removed: 1 } }),
  did('edit', 'src/orders.ts', { todo: '1', lines: { added: 2, removed: 0 } }),
  did('run', 'npm install', { todo: '1', chore: 'install' }),
  did('write', 'src/export.ts', { todo: '2', lines: { added: 46, removed: 0 } }),
];

const at = (status: Status) => state([task(status, { id: 'one' })]);
async function openWith(status: Status, conversation: Message[]) {
  const all = await open({ load_state: at(status), conversation });
  await chat().findByRole('list', { name: 'Its tasks' });
  return all;
}
const rows = () => within(chat().getByRole('list', { name: 'Its tasks' })).getAllByRole('listitem');
const row = (i: number) => rows()[i]!;
const isOpen = (i: number) => row(i).querySelector('details')?.open;
const done = (name: RegExp) => chat().findByRole('button', { name });

test('the work of an AI with a list is that list, under the line of what it does now', async () => {
  const { person } = await openWith('running', [
    asked,
    list('done', 'now', 'next'),
    ...WORK,
    did('run', 'npm test', { todo: '2', live: true, chore: 'test' }),
  ]);
  // What it does now is said once, and no part opens by itself to say it again
  expect(chat().getAllByText(/^Runs the tests/)).toHaveLength(1);
  expect([isOpen(0), isOpen(1)]).toEqual([false, false]);
  // Done, with what came of it: each file once
  expect(row(0).textContent).toContain('Done');
  expect(row(0).textContent).toContain('Installed packages');
  expect(row(0).textContent).toContain('orders.ts+5 −1');
  await person.click(row(1).querySelector('summary')!);
  expect(within(row(1)).getByText('Wrote export.ts')).toBeTruthy();
  // Nothing was done for it yet, and there is nothing to open
  expect(isOpen(2)).toBeUndefined();
  expect(row(2).textContent).toBe(`To do${NAMES[2]}`);
  // What it did before its list is in the line over it
  expect(chat().queryByText('Read before.ts')).toBeNull();
  await person.click(await done(/^What it has done$/));
  const over = chat().getByText('Read before.ts');
  expect(rows().some((x) => x.contains(over))).toBe(false);
});

test.each([
  ['folds into its line', 1500, false],
  ['stays for who went up to read it', 100, true],
])('once it ends, its list %s', async (_, scrollTop, isThere) => {
  const { rust } = await openWith('running', [asked, list('done', 'done', 'now'), ...WORK]);
  const scroll = row(0).closest<HTMLElement>('[data-scrolls]')!;
  Object.defineProperties(scroll, { scrollHeight: { value: 2000 }, clientHeight: { value: 500 } });
  fireEvent.scroll(scroll, { target: { scrollTop } });
  const over = [asked, list('done', 'done', 'done'), ...WORK, message({ text: 'All set' })];
  rust.answer('conversation', over);
  rust.answer('load_state', at('idle'));
  await rust.tell('conversation', 'one');
  await rust.tell('tasks');
  expect((await done(/^3 tasks done/)).getAttribute('aria-expanded')).toBe(String(isThere));
  expect(!!chat().queryByRole('list', { name: 'Its tasks' })).toBe(isThere);
});

test('once it ends, its line says how many were done and what is different now', async () => {
  const { person } = await open({
    load_state: at('idle'),
    conversation: [asked, list('done', 'done', 'done'), ...WORK, message({ text: 'All set' })],
  });
  const line = await done(/^3 tasks done/);
  expect(line.textContent).toBe(
    '3 tasks done. Wrote export.ts, edited orders.ts, and installed packages',
  );
  expect(chat().getByText('All set')).toBeTruthy();
  await person.click(line);
  expect(rows()).toHaveLength(3);
});

test('what was left halfway says so, with its words', async () => {
  const { person } = await open({
    load_state: at('stopped'),
    conversation: [asked, list('done', 'now', 'next'), ...WORK],
  });
  await person.click(await done(/^1 of 3 tasks\. /));
  expect(row(1).textContent).toContain('It did not finish');
  expect(row(2).textContent).not.toContain('It did not finish');
  expect(row(0).textContent).not.toContain('It did not finish');
});

test('while it waits for the person, the one it is on is not left halfway', async () => {
  await openWith('permission', [
    asked,
    list('done', 'now', 'next'),
    ...WORK,
    did('run', 'npm publish', { todo: '2', live: true }),
  ]);
  expect(row(1).textContent).not.toContain('It did not finish');
  // What it asks for is in its card
  expect(row(1).textContent).not.toContain('npm publish');
});

test('what failed in a part that is folded is not hidden', async () => {
  await openWith('running', [
    asked,
    list('done', 'now', 'next'),
    did('run', 'npm test', { todo: '1', error: true, result: '1 failed' }),
  ]);
  expect(within(row(0)).getByText('1 command failed')).toBeTruthy();
});

test('what the person wrote goes in the part where it was read', async () => {
  const { person } = await openWith('running', [
    asked,
    list('done', 'now', 'next'),
    ...WORK,
    message({ kind: 'said', text: 'In blue' }),
  ]);
  await person.click(row(1).querySelector('summary')!);
  expect(within(row(1)).getByText('In blue')).toBeTruthy();
});

test('a list with nothing done yet is already told', async () => {
  await openWith('running', [asked, list('next', 'next', 'next')]);
  expect(rows()).toHaveLength(3);
  expect(screen.getByText('Thinking…')).toBeTruthy();
});
