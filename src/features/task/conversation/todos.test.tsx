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
  did('run', 'npm install', { todo: '1' }),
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
const box = () => rows()[0]!.closest('ul')!.closest('details')!.querySelector('summary')!;

test('the work of an AI with a list is told by its parts, and the one it is on is open', async () => {
  await openWith('running', [
    asked,
    list('done', 'now', 'next'),
    ...WORK,
    did('run', 'npm test', { todo: '2', live: true }),
  ]);
  expect(box().textContent).toBe('1 of 3 tasks');
  // Done: folded, with what it ran and what it changed, each file once
  expect(isOpen(0)).toBe(false);
  expect(row(0).textContent).toContain('Done');
  expect(row(0).textContent).toContain('npm install');
  expect(row(0).textContent).toContain('orders.ts+5 −1');
  expect(isOpen(1)).toBe(true);
  expect(within(row(1)).getByText('export.ts')).toBeTruthy();
  // Nothing was done for it yet, and there is nothing to open
  expect(isOpen(2)).toBeUndefined();
  expect(row(2).textContent).toBe(`To do${NAMES[2]}`);
  // Before its list, over it. What it does now is only by its icon
  const over = chat().getByText('before.ts');
  expect(rows().some((x) => x.contains(over))).toBe(false);
  expect(chat().getAllByText('npm test')).toHaveLength(1);
  expect(row(1).textContent).not.toContain('npm test');
});

test('a part that ends folds, unless somebody went up to read', async () => {
  const { rust } = await openWith('running', [asked, list('now', 'next', 'next'), ...WORK]);
  expect(isOpen(0)).toBe(true);
  rust.answer('conversation', [asked, list('done', 'now', 'next'), ...WORK]);
  await rust.tell('conversation', 'one');
  expect([isOpen(0), isOpen(1)]).toEqual([false, true]);

  const scroll = row(0).closest<HTMLElement>('[data-scrolls]')!;
  Object.defineProperties(scroll, { scrollHeight: { value: 2000 }, clientHeight: { value: 500 } });
  fireEvent.scroll(scroll, { target: { scrollTop: 100 } });
  rust.answer('conversation', [asked, list('done', 'done', 'now'), ...WORK]);
  await rust.tell('conversation', 'one');
  expect(row(1).textContent).toContain('Done');
  expect(isOpen(1)).toBe(true);
});

test('once it ends, the box says how many were done and what it did', async () => {
  const { person } = await open({
    load_state: at('review'),
    conversation: [asked, list('done', 'done', 'done'), ...WORK, message({ text: 'All set' })],
  });
  const summary = (await chat().findByText('3 tasks done')).closest('summary')!;
  expect(summary.textContent).toBe(
    '3 tasks done. Wrote export.ts, edited orders.ts, ran npm install, and read before.ts',
  );
  expect(chat().getByText('All set')).toBeTruthy();
  await person.click(summary);
  // Open, each part says its own
  expect(summary.textContent).toBe('3 tasks done');
  expect(rows()).toHaveLength(3);
});

test('what was left halfway says so, with its words', async () => {
  await openWith('stopped', [asked, list('done', 'now', 'next'), ...WORK]);
  expect(box().textContent).toBe('1 of 3 tasks');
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
  // What it asks for is told where it was going to do it
  expect(within(row(1)).getByText('npm publish')).toBeTruthy();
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
  await openWith('running', [
    asked,
    list('done', 'now', 'next'),
    ...WORK,
    message({ kind: 'said', text: 'In blue' }),
  ]);
  expect(within(row(1)).getByText('In blue')).toBeTruthy();
});

test('a list with nothing done yet is already told', async () => {
  await openWith('running', [asked, list('next', 'next', 'next')]);
  expect(box().textContent).toBe('0 of 3 tasks');
  expect(screen.getByText('Thinking…')).toBeTruthy();
});
