import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { failure, permission, project, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { decision, open, side, sidebar } from '@lacrax/test/window';

moveClock();

const corner = () => document.querySelector('[data-id="corner"]')!.textContent;

test('what is already seen where the person is, the corner does not say again', async () => {
  const running = task('running');
  const { rust, person } = await open({ load_state: state([running, permission()]) }, false);
  // A project that comes in is in the sidebar
  const blog = project({ id: 'blog', name: 'blog', path: 'C:/blog' });
  rust.answer('plugin:dialog|open', ['C:/blog']);
  rust.answer('add_project', () => {
    rust.answer('load_state', state([running, permission()], { projects: [project(), blog] }));
    return blog;
  });
  await person.click(side().getByRole('button', { name: 'Add project' }));
  expect(await sidebar().findByRole('button', { name: /^blog/ })).toBeTruthy();
  expect(corner()).toBe('');
  // One that stops says it in its chat
  await person.click(sidebar().getByText('A task in running'));
  await person.click(screen.getByRole('button', { name: 'Stop' }));
  await waitFor(() => expect(rust.asked('stop_task')).toHaveLength(1));
  expect(corner()).toBe('');
  // And one that is left alone, in the box where that is chosen
  await person.click(sidebar().getByText('A task in permission'));
  await person.click(decision().getByRole('button', { name: 'Always allow' }));
  expect(await screen.findByRole('button', { name: 'Permissions: Auto' })).toBeTruthy();
  expect(corner()).toBe('');
});

test('what a menu does and nowhere shows is said in the corner', async () => {
  const { rust, person } = await open({ load_state: state([task('review')]) });
  const press = async (line: string) => {
    await person.click(screen.getByRole('button', { name: 'More about this task' }));
    await person.click(screen.getByRole('menuitem', { name: line }));
  };
  await press('Copy the name of the branch');
  await waitFor(() => expect(corner()).toBe('Branch copiedlacrax/review'));
  await press('Save it to repeat it');
  await waitFor(() => expect(corner()).toBe('Saved to repeat itIt is at the start'));
  expect(rust.asked('save_task')).toHaveLength(1);
});

test('a button that copies says so itself, and only if it could', async () => {
  const says = { kind: 'text', text: 'Like this', turn: null };
  const { person } = await open({
    load_state: state([task('review')]),
    conversation: [{ ...says, kind: 'user', text: 'How?' }, says],
  });
  const answer = within(screen.getByRole('region', { name: 'Conversation' }));
  await person.click(await answer.findByRole('button', { name: 'Copy' }));
  expect(await answer.findByRole('button', { name: 'Copied' })).toBeTruthy();
  expect(corner()).toBe('');
  expect(await answer.findByRole('button', { name: 'Copy' }, { timeout: 4000 })).toBeTruthy();
  navigator.clipboard.writeText = failure('unknown') as never;
  await person.click(answer.getByRole('button', { name: 'Copy' }));
  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(answer.queryByRole('button', { name: 'Copied' })).toBeNull();
});
