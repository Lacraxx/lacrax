import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { AiAccount, AppState, Task } from '@lacrax/lib/api';
import {
  claude,
  codex,
  program,
  programs,
  project,
  settings,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { dialog, inMain, open as openWindow, openAis, side } from '@lacrax/test/window';

moveClock();

const week = (used: number) => [
  { kind: 'weekly_all', scope: '', used, resets_at: Date.now() + 3600000, days: 0 },
];
const personal = (used = 62): AiAccount => ({ ...claude({}, week(used)), name: 'Personal' });
const work = (change = {}): AiAccount => ({
  ...claude({ email: 'ana@work.example', plan: 'Pro', ...change }, week(8)),
  ai: 'claude-2',
  name: 'Work',
});
const all = () => [personal(), work(), codex({}, week(82))];
const program_info = programs({ codex: program('0.180.0') });
const talk = (change: Partial<Task> = {}) =>
  task('idle', { id: 'talk', project: '', title: 'About dates', model: 'haiku', ...change });

async function open(tasks: Task[], change: Partial<AppState> = {}, answers = {}) {
  const load_state = state(tasks, { accounts: all(), ...change });
  const window = await openWindow({ load_state, program_info, ...answers }, false);
  if (tasks[0]) {
    await window.person.click(side().getByText(tasks[0].title));
    await waitFor(() => expect(inMain().getByRole('textbox')).toBeTruthy());
  }
  return window;
}
const box = () => inMain().getByRole('textbox');
const ais = () => within(side().getByRole('region', { name: 'Your AIs' }));
const card = (name: string) => within(screen.getByRole('article', { name }));
const decision = () => within(screen.getByRole('region', { name: 'Pending decision' }));

test('each account is asked for its own, and its program only once', async () => {
  const { person, rust } = await open([]);
  expect(ais().getByRole('button').textContent).toBe('Claude Personal62% used');
  await waitFor(() => expect(rust.asked('refresh_account')).toHaveLength(3));
  const asked = rust.asked('refresh_account').map((x) => x.ai);
  expect(asked.sort()).toEqual(['claude', 'claude-2', 'codex']);
  expect(rust.asked('program_info').map((x) => x.ai)).toEqual(['claude', 'codex']);
  await openAis(person);
  expect(card('Claude, Work').getByText('ana@work.example')).toBeTruthy();
  await person.click(card('Claude, Work').getByRole('button', { name: 'Check now' }));
  expect(rust.asked('refresh_account').at(-1)).toEqual({ ai: 'claude-2' });
});

test('a chat goes on with the other account, with the same model', async () => {
  const { rust, person } = await open([talk()]);
  expect(inMain().getByRole('button', { name: 'Who answers: Claude, Personal' })).toBeTruthy();
  await person.click(inMain().getByRole('menuitemradio', { name: /^Claude ?Work.*8% used$/ }));
  expect(inMain().getByRole('button', { name: 'Who answers: Claude, Work' })).toBeTruthy();
  const will = 'Claude, Work will answer. First it reads the whole conversation.';
  expect(inMain().getByText(will)).toBeTruthy();
  await person.type(box(), 'And now?{Enter}');
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { ai: 'claude-2', model: 'haiku', effort: '' } },
  ]);
});

test('with no plan left in one of them, the other one is the first that is offered', async () => {
  const limit = { kind: 'session', used: 100, resets_at: 0, scope: '', days: 0 };
  const over = task('limit', { id: 'over', decision: { limit }, model: 'haiku' });
  const { rust, person } = await open([over], {
    accounts: [personal(100), work(), codex({}, week(10))],
  });
  expect(decision().getByText('Claude, Personal reached its 5-hour limit')).toBeTruthy();
  const offered = decision().getAllByRole('button', { name: /^Go on with/ });
  const names = offered.map((x) => x.textContent);
  expect(names).toEqual(['Go on with Claude, Work', 'Go on with Codex']);
  await person.click(offered[0]!);
  expect(rust.asked('resume_task')).toMatchObject([{ prompt: { ai: 'claude-2', model: 'haiku' } }]);
});

const without = { signed_in: false, email: '', plan: '' };
const press = (person: UserEvent, asks: string, name: RegExp | string) =>
  person.click(dialog(asks).getByRole('button', { name }));
// Signing in is in a window of its own, which closes when the test says so
const signing = () => {
  let close: (hasClosed: boolean) => void = () => {};
  return { answer: () => new Promise((done) => (close = done)), close: () => close(true) };
};

test.for([
  ['Claude', 'claude-2', 'Claude Code', /connectors of that account/],
  ['Codex', 'codex-2', 'Codex', /It starts clean/],
] as const)('another account of %s is added by signing in, and then it has a name', async (one) => {
  const [name, id, programIs, stays] = one;
  const kind = name.toLowerCase();
  const { rust, person } = await openWindow(
    { load_state: state([talk()], { accounts: [claude(), codex()] }), program_info },
    false,
  );
  await person.click(side().getByText('About dates'));
  await person.click(inMain().getByRole('menuitem', { name: 'Add account' }));
  expect(dialog('Add account').getAllByText('You have 1')).toHaveLength(2);
  await press(person, 'Add account', new RegExp(`^${name}`));
  const ready = `Add another ${name} account`;
  // What stays with the first one is said before, and not found out later
  expect(dialog(ready).getByText(stays)).toBeTruthy();
  const window = signing();
  rust.answer('sign_in', window.answer);
  const now = (change = {}) => {
    const first = kind === 'codex' ? codex() : claude();
    const added = { ...first, ai: id, name: '2', ...change } as AiAccount;
    const both = [{ ...first, name: 'Example' }, added];
    return kind === 'codex' ? [claude(), ...both] : [...both, codex()];
  };
  rust.answer('add_account', () => {
    const accounts = now({ account: { ...claude(without).account! }, limits: [] });
    rust.answer('load_state', state([talk()], { accounts }));
    return id;
  });
  await press(person, ready, 'Open its window');
  expect(rust.asked('add_account')).toEqual([{ kind }]);
  await rust.tell('account');
  const waits = 'Sign in, in its window';
  expect(dialog(waits).getByText(new RegExp(`in the window of ${programIs}`))).toBeTruthy();
  expect(rust.asked('sign_in')).toEqual([{ ai: id }]);
  // Nobody has to say that it is over
  const account = { ...claude().account!, email: 'ana@work.example' };
  rust.answer('load_state', state([talk()], { accounts: now({ name: 'Work', account }) }));
  window.close();
  await rust.tell('account');
  const done = `You have 2 accounts of ${name}`;
  await waitFor(() => expect(dialog(done).getByText(/ana@work\.example/)).toBeTruthy());
  await press(person, done, `Change the name of ${name}, Work`);
  const field = dialog(done).getByRole('textbox', { name: 'Name' });
  await person.clear(field);
  await person.type(field, 'Office{Enter}');
  expect(rust.asked('rename_account')).toEqual([{ ai: id, name: 'Office' }]);
  await press(person, done, 'Done');
  expect(screen.queryByRole('dialog', { name: done })).toBeNull();
});

test('signing in again to the one they already had is said, and another one can be tried', async () => {
  const { rust, person } = await open([], { accounts: [personal(), codex()] });
  const added = (change = {}): AiAccount => ({
    ...personal(),
    ai: 'claude-2',
    name: '2',
    ...change,
  });
  const now = (one: AiAccount) =>
    rust.answer('load_state', state([], { accounts: [personal(), one, codex()] }));
  rust.answer('add_account', () => {
    now(added({ account: { ...claude(without).account!, signed_in: false } }));
    return 'claude-2';
  });
  let window = signing();
  rust.answer('sign_in', () => window.answer());
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  await press(person, 'Add account', /^Claude/);
  await press(person, 'Add another Claude account', 'Open its window');
  await rust.tell('account');
  // The browser had the first one open, and signed in with it
  now(added());
  window.close();
  await rust.tell('account');
  const twin = 'It is the one you already had';
  const { email } = personal().account!;
  await waitFor(() => expect(dialog(twin).getByText(new RegExp(email))).toBeTruthy());
  expect(dialog(twin).getByText(/already in Lacrax as Claude, Personal/)).toBeTruthy();
  window = signing();
  await press(person, twin, 'Sign in with another one');
  expect(rust.asked('sign_in')).toEqual([{ ai: 'claude-2' }, { ai: 'claude-2' }]);
  // Meanwhile it waits for them again, and then it is somebody else
  expect(dialog('Sign in, in its window')).toBeTruthy();
  now(added({ name: 'Work', account: work().account }));
  window.close();
  await rust.tell('account');
  await waitFor(() => expect(dialog('You have 2 accounts of Claude')).toBeTruthy());
});

test('with no plan left, the same account twice is no way out', async () => {
  const limit = { kind: 'session', used: 100, resets_at: 0, scope: '', days: 0 };
  const over = task('limit', { id: 'over', decision: { limit }, model: 'haiku' });
  const twin = { ...personal(8), ai: 'claude-2' as const, name: 'ana' };
  await open([over], { accounts: [personal(100), twin, codex({}, week(10))] });
  const offered = decision().getAllByRole('button', { name: /^Go on with/ });
  expect(offered.map((x) => x.textContent)).toEqual(['Go on with Codex']);
});

test('whoever changes their mind leaves nothing behind, and one without a session is not repeated', async () => {
  const { rust, person } = await open([]);
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  await press(person, 'Add account', /^Claude/);
  await press(person, 'Add another Claude account', 'Back');
  await press(person, 'Add account', /^Claude/);
  rust.answer('sign_in', signing().answer);
  const added = { ...work(without), ai: 'claude-3' as const, name: '3' };
  rust.answer('add_account', () => {
    rust.answer('load_state', state([], { accounts: [personal(), work(), added, codex()] }));
    return 'claude-3';
  });
  await press(person, 'Add another Claude account', 'Open its window');
  await rust.tell('account');
  await press(person, 'Sign in, in its window', 'Cancel');
  await waitFor(() => expect(rust.asked('remove_account')).toEqual([{ ai: 'claude-3' }]));
  await waitFor(() => expect(screen.queryByRole('dialog', { name: /^Sign in/ })).toBeNull());
  // It could not be taken out: that same one is used, and it stays if they leave it
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  await press(person, 'Add account', /^Claude/);
  await press(person, 'Add another Claude account', 'Open its window');
  expect(rust.asked('add_account')).toHaveLength(1);
  expect(rust.asked('sign_in').at(-1)).toEqual({ ai: 'claude-3' });
  await press(person, 'Sign in, in its window', 'Cancel');
  expect(rust.asked('remove_account')).toHaveLength(1);
});

test('where nobody knows when its window closes, it is not taken as done', async () => {
  const { rust, person } = await open([], {}, { sign_in: false });
  const added = { ...work(), ai: 'claude-3' as const, name: '3', account: null, limits: [] };
  rust.answer('refresh_account', () => new Promise(() => {}));
  rust.answer('add_account', () => {
    rust.answer('load_state', state([], { accounts: [personal(), work(), added, codex()] }));
    return 'claude-3';
  });
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  await press(person, 'Add account', /^Claude/);
  await press(person, 'Add another Claude account', 'Open its window');
  await rust.tell('account');
  expect(dialog('Sign in, in its window').getByRole('button', { name: 'Cancel' })).toBeTruthy();
});

test('one that is not on this PC leads to its card, which says how to bring it', async () => {
  const accounts = [claude()];
  const { person } = await open([], { accounts }, { program_info: programs() });
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  expect(dialog('Add account').getByText('Not installed')).toBeTruthy();
  await press(person, 'Add account', /^Codex/);
  expect(screen.queryByRole('dialog', { name: 'Add account' })).toBeNull();
  expect(card('Codex').getByRole('button', { name: 'Install' })).toBeTruthy();
});

// The first of them: what one leaves written is there in the next
test.for([[''], ['Half a question']])(
  'the box in sight changes with the foot of the sidebar, with "%s" in it',
  async ([text]) => {
    const made = { create_task: task('queued', { id: 'made' }) };
    const { rust, person } = await open([], { settings: { ...settings, model: 'haiku' } }, made);
    rust.answer('save_settings', (args: { settings: typeof settings }) =>
      rust.answer('load_state', state([], { accounts: all(), settings: args.settings })),
    );
    const start = () => within(screen.getByRole('main', { name: 'Start' }));
    if (text) await person.type(start().getByRole('textbox'), text);
    await person.click(ais().getByRole('menuitemradio', { name: /^Claude ?Work/ }));
    expect(start().getByRole('button', { name: 'Who does it: Claude, Work' })).toBeTruthy();
    await person.type(start().getByRole('textbox'), '!{Enter}');
    const prompt = { ai: 'claude-2', model: 'haiku', text: `${text}!` };
    await waitFor(() => expect(rust.asked('create_task')).toMatchObject([{ prompt }]));
  },
);

test('new work starts with the account that is chosen, also what was being written', async () => {
  const { rust, person } = await open([], { settings: { ...settings, model: 'haiku' } });
  const start = () => within(screen.getByRole('main', { name: 'Start' }));
  await person.type(start().getByRole('textbox'), 'Half a question');
  expect(start().getByRole('button', { name: 'Who does it: Claude, Personal' })).toBeTruthy();
  await openAis(person);
  expect(card('Claude, Personal').getByText('New work starts here')).toBeTruthy();
  const use = { name: 'Use for new work: Claude, Work' };
  await person.click(card('Claude, Work').getByRole('button', use));
  expect(rust.asked('save_settings').at(-1)).toMatchObject({
    settings: { ai: 'claude-2', model: 'haiku' },
  });
  await person.click(side().getByRole('button', { name: /New chat/ }));
  expect(start().getByRole('button', { name: 'Who does it: Claude, Work' })).toBeTruthy();
  expect(start().getByRole('textbox')).toHaveProperty('value', 'Half a question');
});

test('and with the settings, also in the page of a project with something written', async () => {
  const projects = [project()];
  const { person } = await open([], { projects, settings: { ...settings, model: 'haiku' } });
  await person.click(side().getByRole('button', { name: /^shop/ }));
  const page = () => within(screen.getByRole('main', { name: 'shop', hidden: true }));
  const who = (name: string) => ({ name: `Who does it: ${name}`, hidden: true });
  await person.type(page().getByRole('textbox'), 'Half a task');
  expect(page().getByRole('button', who('Claude, Personal'))).toBeTruthy();
  await person.click(side().getByRole('button', { name: /Settings/ }));
  await person.click(dialog('Settings').getByRole('button', { name: 'Model' }));
  const group = within(dialog('Settings').getByRole('group', { name: 'Claude, Work' }));
  await person.click(group.getByRole('radio', { name: /Opus/ }));
  expect(page().getByRole('button', who('Claude, Work'))).toBeTruthy();
  expect(page().getByRole('button', { name: /^Model: Opus/, hidden: true })).toBeTruthy();
  expect(page().getByRole('textbox', { hidden: true })).toHaveProperty('value', 'Half a task');
});

test('with only one account there is nothing to choose for new work', async () => {
  const signedOut = codex({ signed_in: false });
  const { person } = await open([], { accounts: [claude(), signedOut] });
  await openAis(person);
  expect(screen.queryByText('New work starts here')).toBeNull();
  expect(screen.queryByRole('button', { name: /^Use for new work/ })).toBeNull();
});

test('its name can be changed, and only those added in Lacrax can be taken out', async () => {
  const { rust, person } = await open([]);
  await openAis(person);
  const first = card('Claude, Personal');
  expect(first.queryByRole('button', { name: 'Remove Claude, Personal' })).toBeNull();
  await person.click(first.getByRole('button', { name: 'Change the name of Claude, Personal' }));
  const field = first.getByRole('textbox', { name: 'Name' });
  await person.clear(field);
  await person.type(field, 'Home{Enter}');
  expect(rust.asked('rename_account')).toEqual([{ ai: 'claude', name: 'Home' }]);
  const second = card('Claude, Work');
  await person.click(second.getByRole('button', { name: 'Remove Claude, Work' }));
  const asks = dialog('Remove Claude, Work from Lacrax?');
  await person.click(asks.getByRole('button', { name: 'Remove' }));
  expect(rust.asked('remove_account')).toEqual([{ ai: 'claude-2' }]);
});

test('a chat of an account that was taken out goes on with the first one', async () => {
  const own = talk({ ai: 'claude-2' });
  const { rust, person } = await open([own], { accounts: [claude(), codex()] });
  expect(inMain().getByRole('button', { name: 'Who answers: Claude' })).toBeTruthy();
  await person.type(box(), 'Go on{Enter}');
  expect(rust.asked('send_message')).toMatchObject([{ prompt: { ai: 'claude', model: 'haiku' } }]);
});

test('each account can be the one of the new tasks', async () => {
  const { rust, person } = await open([], { settings: { ...settings, model: 'haiku' } });
  await person.click(side().getByRole('button', { name: /Settings/ }));
  await person.click(dialog('Settings').getByRole('button', { name: 'Model' }));
  const group = within(dialog('Settings').getByRole('group', { name: 'Claude, Work' }));
  await person.click(group.getByRole('radio', { name: /Haiku/ }));
  expect(rust.asked('save_settings').at(-1)).toMatchObject({
    settings: { ai: 'claude-2', model: 'haiku' },
  });
});
