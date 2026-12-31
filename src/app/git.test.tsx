import { act, waitFor, within, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { failure, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { inMain, open, sidebar, start } from '@lacrax/test/window';

moveClock();

const gone = { version: '', installs: 'winget install Git.Git' };
const here = { version: '2.56.1', installs: gone.installs };
const missing = () => screen.queryByRole('region', { name: 'Git is not on this PC' });

test('without Git a project says so and brings it, and nothing stops meanwhile', async () => {
  let arrived: () => void = () => {};
  const { rust, person } = await open({ load_state: state(), git_info: gone }, false);
  // A chat has no files: there is nothing to go back to
  expect(start().queryByText('Git is not on this PC')).toBeNull();
  await person.click(sidebar().getByRole('button', { name: /^shop/ }));
  await waitFor(() => expect(missing()).toBeTruthy());
  await person.type(inMain().getByRole('textbox'), 'fix it');
  expect(inMain().getByRole('button', { name: 'Create task' }).hasAttribute('disabled')).toBe(
    false,
  );
  rust.answer('install_git', () => new Promise<void>((done) => (arrived = done)));
  await person.click(within(missing()!).getByRole('button', { name: 'Install Git' }));
  const coming = within(screen.getByRole('region', { name: 'Installing Git' }));
  expect(coming.getByText('winget install Git.Git')).toBeTruthy();
  await person.click(coming.getByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_installing_git')).toHaveLength(1);
  rust.answer('git_info', here);
  await act(async () => arrived());
  await waitFor(() => expect(screen.queryByRole('region', { name: /Git/ })).toBeNull());
  expect(inMain().getByRole<HTMLTextAreaElement>('textbox').value).toBe('fix it');
});

test('one that could not be brought says why, and how to have it', async () => {
  const answers = { load_state: state([task('idle')]), git_info: gone };
  const { rust, person } = await open(answers);
  rust.answer('install_git', failure('not_installed', 'No connection'));
  await person.click(await inMain().findByRole('button', { name: 'Install Git' }));
  expect((await inMain().findByRole('alert')).textContent).toContain('No connection');
  await person.click(inMain().getByRole('button', { name: 'How to install Git' }));
  expect(rust.asked('open_link')).toEqual([{ url: 'https://git-scm.com/downloads' }]);
  expect(inMain().getByRole('button', { name: 'Try again' })).toBeTruthy();
  // The person did it on their own, and comes back
  rust.answer('git_info', here);
  await act(async () => void window.dispatchEvent(new Event('focus')));
  await waitFor(() => expect(missing()).toBeNull());
});

test('where Lacrax cannot bring it, it says how', async () => {
  await open({ load_state: state([task('idle')]), git_info: { version: '', installs: null } });
  expect(await inMain().findByRole('button', { name: 'How to install Git' })).toBeTruthy();
  expect(inMain().queryByRole('button', { name: 'Install Git' })).toBeNull();
});
