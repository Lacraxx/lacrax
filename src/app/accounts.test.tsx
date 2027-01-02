import { screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import { claude, limits, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { open, openAis, side } from '@lacrax/test/window';

moveClock();

test('the foot of the sidebar says what is used of Claude, and opens its page', async () => {
  const { person, rust } = await open({
    load_state: state([task('idle')], { accounts: [claude({}, limits)] }),
  });
  expect(rust.asked('refresh_account')).toHaveLength(1);
  // The window that ends first, and not the week.
  expect(side().getByRole('button', { name: /Claude.*62% used/ })).toBeTruthy();
  await openAis(person);
  expect(screen.getByRole('heading', { level: 1, name: 'Your AIs' })).toBeTruthy();
  expect(screen.getByText('ana@example.com')).toBeTruthy();
  expect(screen.getByRole('meter', { name: 'Week' }).getAttribute('aria-valuenow')).toBe('20');
  await person.click(screen.getByRole('button', { name: 'Check now' }));
  expect(rust.asked('refresh_account')).toHaveLength(2);
  // Whatever opens a task leaves this page.
  await rust.tell('open-task', 'idle');
  expect(screen.getByRole('heading', { level: 1, name: 'A task in idle' })).toBeTruthy();
});

test('without a session, Claude Code opens its own sign-in, and coming back checks it', async () => {
  const signedOut = claude({ signed_in: false, email: '', plan: '' });
  const { person, rust } = await open({
    load_state: state([task('idle')], { accounts: [signedOut] }),
  });
  expect(side().getByRole('button', { name: /Claude.*Sign in/ })).toBeTruthy();
  await openAis(person);
  await person.click(screen.getByRole('button', { name: 'Sign in' }));
  expect(rust.asked('sign_in')).toHaveLength(1);
  const before = rust.asked('refresh_account').length;
  dispatchEvent(new Event('focus'));
  await waitFor(() => expect(rust.asked('refresh_account')).toHaveLength(before + 1));
});
