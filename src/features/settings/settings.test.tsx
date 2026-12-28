import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { AppState, Settings } from '@lacrax/lib/api';
import {
  claude,
  codex,
  failure,
  program,
  programs,
  settings,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { open } from '@lacrax/test/window';

moveClock();

const dialog = () => within(screen.getByRole('dialog', { name: 'Settings' }));
const press = (person: UserEvent, name: string) =>
  person.click(dialog().getByRole('button', { name }));
const pick = (person: UserEvent, name: string, option: string) =>
  person.selectOptions(dialog().getByRole('combobox', { name }), option);

// In one of its sections, with the two AIs signed in and a backend that keeps what is saved
async function openIn(
  section: string,
  change: Partial<AppState> = {},
  answers: Record<string, unknown> = {},
) {
  const load = (now: Partial<AppState> = {}) =>
    state([task('running')], { accounts: [claude(), codex()], ...change, ...now });
  const program_info = programs({ codex: program('0.180.0') });
  const { rust, person } = await open({ load_state: load(), program_info, ...answers }, false);
  if (!answers.save_settings)
    rust.answer('save_settings', (now: { settings: Settings }) =>
      rust.answer('load_state', load(now)),
    );
  await person.keyboard('{Control>},{/Control}');
  await press(person, section);
  const saved = () => rust.asked('save_settings').at(-1)?.settings;
  return { rust, person, saved };
}

test('what is chosen is kept at once, and nothing else changes with it', async () => {
  const { rust, person, saved } = await openIn('Appearance');
  await person.click(dialog().getByRole('radio', { name: 'Light' }));
  expect(saved()).toEqual({ ...settings, theme: 'light' });
  await pick(person, 'List density', 'Compact');
  await press(person, 'Notifications');
  await person.click(dialog().getByRole('switch', { name: 'A task finishes' }));
  await press(person, 'General');
  await pick(person, 'External editor', 'Cursor');
  const all = { theme: 'light', density: 'compact', notify_done: false, editor: 'cursor' };
  expect(saved()).toEqual({ ...settings, ...all });
  expect(rust.asked('save_settings')).toHaveLength(4);
});

test('another model keeps how hard it tries only if it can', async () => {
  const { person, saved } = await openIn('Model', { settings: { ...settings, effort: 'high' } });
  await person.click(dialog().getByRole('radio', { name: /^GPT-6-Luna/ }));
  const luna = { ai: 'codex', model: 'gpt-6-luna', effort: 'high' };
  expect(saved()).toMatchObject(luna);
  await person.click(dialog().getByRole('radio', { name: /^Haiku/ }));
  expect(saved()).toMatchObject({ ai: 'claude', model: 'haiku', effort: '' });
});

test('only an AI that can work is offered, and the one that is chosen stays', async () => {
  const accounts = [claude(), codex({ signed_in: false })];
  const chosen = { ...settings, ai: 'codex' as const, model: 'gpt-7' };
  const { person } = await openIn('Model', { accounts, settings: chosen });
  const names = () => dialog().queryAllByRole('group', { name: /^(Claude|Codex)$/ });
  expect(names()).toHaveLength(2);
  await person.click(dialog().getByRole('radio', { name: /^Haiku/ }));
  expect(names()).toHaveLength(1);
});

test('how long a permission waits is chosen, and a command stops being allowed', async () => {
  const allowed = [{ project: 'shop', command: 'npm test' }];
  const { rust, person, saved } = await openIn('Permissions', { allowed });
  const hours = dialog().getByRole('option', { name: '8 hours' });
  await person.selectOptions(hours.closest('select')!, hours);
  // A number, as the backend counts them
  expect(saved()).toEqual({ ...settings, permission_hours: 8 });
  expect(dialog().getByText(/Only the exact command is allowed/)).toBeTruthy();
  rust.answer('revoke_command', () => rust.answer('load_state', state([task('running')])));
  await press(person, 'Remove npm test');
  expect(rust.asked('revoke_command')).toHaveLength(1);
  // They are of before a task could go on alone: with none, there is nothing to say of them
  await waitFor(() => expect(dialog().queryByText(/Only the exact command/)).toBeNull());
});

test('how new tasks begin is chosen by what it means', async () => {
  const { person, saved } = await openIn('Permissions');
  const mode = dialog().getByRole('combobox', { name: 'Permissions of new tasks' });
  expect(dialog().getByText('It asks before changing or running something')).toBeTruthy();
  await person.selectOptions(mode, 'Without asking');
  expect(saved()).toEqual({ ...settings, permissions: 'bypassPermissions' });
  expect(dialog().getByText(/^It does everything without asking you/)).toBeTruthy();
});

test('where a program is can be said, and it is looked for again only once it is kept', async () => {
  const { rust, person, saved } = await openIn('General');
  const looked = () => rust.asked('program_info').filter(({ ai }) => ai === 'claude').length;
  const before = looked();
  // Nobody chose any: it stays as it was
  rust.answer('plugin:dialog|open', null);
  await press(person, 'Change the location of Claude Code');
  expect([saved(), looked()]).toEqual([undefined, before]);
  rust.answer('plugin:dialog|open', 'D:/claude.exe');
  await press(person, 'Change the location of Claude Code');
  await waitFor(() => expect(looked()).toBe(before + 1));
  expect(saved()).toEqual({ ...settings, claude: 'D:/claude.exe' });
  await person.click(
    await dialog().findByRole('button', { name: 'Find Claude Code automatically' }),
  );
  await waitFor(() => expect(looked()).toBe(before + 2));
  expect(saved()).toEqual(settings);
  expect(dialog().queryByRole('button', { name: 'Find Claude Code automatically' })).toBeNull();
});

test('a place that could not be kept is said, and nothing is looked for', async () => {
  const save_settings = failure('history_error', 'it is locked');
  const { rust, person } = await openIn('General', {}, { save_settings });
  const before = rust.asked('program_info').length;
  rust.answer('plugin:dialog|open', 'D:/claude.exe');
  await press(person, 'Change the location of Claude Code');
  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(rust.asked('program_info')).toHaveLength(before);
});

test('from its connections one goes to the page of the AIs', async () => {
  const { person } = await openIn('Connections');
  await press(person, 'See Codex in Your AIs');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(screen.getByRole('heading', { level: 1, name: 'Your AIs' })).toBeTruthy();
});
