import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { fromHeader, permission, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { choose, done, open, start } from '@lacrax/test/window';

moveClock();

test('a chat is deleted for good after asking, and the start takes its place', async () => {
  const chat = task('idle', { project: '', title: 'About dates' });
  const { rust, person } = await open({ load_state: state([chat]) }, false);
  await person.click(screen.getByRole('button', { name: /^About dates/ }));
  await fromHeader(person, 'Delete…');
  const ask = within(screen.getByRole('dialog', { name: 'Delete “About dates”?' }));
  expect(document.activeElement).toBe(ask.getByRole('button', { name: 'Keep it' }));
  rust.answer('delete_task', () => rust.answer('load_state', state([])));
  await person.click(ask.getByRole('button', { name: 'Delete' }));
  expect(rust.asked('delete_task')).toEqual([{ task: 'idle' }]);
  await waitFor(() => expect(start()).toBeTruthy());
  expect(screen.queryByRole('heading', { name: 'Chats' })).toBeNull();
});

test('what is at work cannot be deleted, and what was done in a project stays there', async () => {
  const { person } = await open({ load_state: state([permission(), done({ files: 1 })]) });
  await choose(person, 'A task in permission');
  await fromHeader(person, 'Delete… Stop it first');
  expect(screen.queryByRole('dialog', { name: /^Delete/ })).toBeNull();
  await choose(person, 'A task that is done');
  await fromHeader(person, 'Delete…');
  expect(screen.getByText(/Your project stays as it is\.$/)).toBeTruthy();
  expect(screen.queryByText(/is not in your project yet/)).toBeNull();
});

test('what never got to the project is lost with its task, and that is said first', async () => {
  const left = task('stopped', {
    is_apart: true,
    decision: { reason: 'clash_left', detail: 'cart.ts' },
  });
  const { person } = await open({ load_state: state([left]) });
  expect(await screen.findByText(/touched the same part of cart\.ts/)).toBeTruthy();
  await fromHeader(person, 'Delete…');
  expect(screen.getByText(/^What it did is not in your project yet/)).toBeTruthy();
});
