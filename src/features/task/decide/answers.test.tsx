import { screen, waitFor } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, test } from 'vitest';
import {
  agent,
  claude,
  codex,
  message,
  program,
  programs,
  state,
  task,
} from '@lacrax/test/backend';
import { box, chat, decision, inMain, open as openWindow, side } from '@lacrax/test/window';
import type { Task } from '@lacrax/lib/api';
import { moveClock } from '@lacrax/test/clock';

moveClock();

// The two of them can work, and Codex has most of its plan used.
const accounts = [
  claude(),
  codex({}, [{ kind: 'weekly_all', used: 82, resets_at: 0, scope: '', days: 7 }]),
];
// With the two programs on this PC, and that task in front.
const open = async (own: Task, more: object = {}, answers: Record<string, unknown> = {}) => {
  const program_info = programs({ codex: program('0.180.0') });
  const all = await openWindow({ load_state: both(own, more), program_info, ...answers }, false);
  await all.person.click(side().getByText(own.title));
  await waitFor(() => expect(inMain().getByRole('textbox')).toBeTruthy());
  return all;
};
const both = (own: Task, more: object = {}) => state([own], { accounts, ...more });
const talk = (change: Partial<Task> = {}) =>
  task('idle', { id: 'talk', project: '', title: 'About dates', model: 'opus', ...change });
const answers = (name: string) => inMain().getByRole('button', { name: `Who answers: ${name}` });
const choose = (person: UserEvent, name: RegExp) =>
  person.click(inMain().getByRole('menuitemradio', { name }));
const will = (name: string) =>
  inMain().queryByText(`${name} will answer. First it reads the whole conversation.`);

test('another AI can answer in the middle of a chat, and what it will do is said before', async () => {
  const { rust, person } = await open(talk());
  expect(answers('Claude')).toBeTruthy();
  expect(will('Codex')).toBeNull();
  await choose(person, /^Codex.*82% used$/);
  expect(answers('Codex')).toBeTruthy();
  // Before anything is written too
  expect(will('Codex')).toBeTruthy();
  const { models } = accounts[1]!.account;
  expect(
    inMain().getByRole('button', { name: new RegExp(`^Model: ${models[0]!.name}`) }),
  ).toBeTruthy();
  await person.type(box(), 'And now?{Enter}');
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { text: 'And now?', ai: 'codex', model: models[0]!.id, effort: '' } },
  ]);
  // Sent, it is how the chat goes on
  rust.answer('load_state', both(talk({ ai: 'codex', model: models[0]!.id })));
  await rust.tell('tasks');
  await waitFor(() => expect(will('Codex')).toBeNull());
  expect(answers('Codex')).toBeTruthy();
});

test('back to the one that it had, it is as it had it', async () => {
  const own = talk({ id: 'back', model: 'haiku', effort: 'high' });
  const { rust, person } = await open(own);
  await choose(person, /^Codex/);
  await choose(person, /^Claude/);
  expect(will('Codex') ?? will('Claude')).toBeNull();
  await person.type(box(), 'Go on{Enter}');
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { ai: 'claude', model: 'haiku', effort: 'high' } },
  ]);
});

test('one that answered before comes back as it was then, and not as the settings say', async () => {
  const before = [{ ai: 'claude' as const, model: 'haiku', effort: 'low' }];
  const own = talk({ id: 'again', ai: 'codex', model: 'gpt-7', before });
  const { rust, person } = await open(own);
  await choose(person, /^Claude/);
  expect(inMain().getByRole('button', { name: /^Model: Haiku/ })).toBeTruthy();
  expect(will('Claude')).toBeTruthy();
  // And the one that has it now, as it has it
  await choose(person, /^Codex/);
  await choose(person, /^Claude/);
  await person.type(box(), 'Go on{Enter}');
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { ai: 'claude', model: 'haiku', effort: 'low' } },
  ]);
});

test('with no plan left, the other one goes on as it was when it answered before', async () => {
  const limit = { kind: 'session', used: 100, resets_at: 0, scope: '', days: 0 };
  const before = [{ ai: 'codex' as const, model: 'gpt-7', effort: 'high' }];
  const { rust, person } = await open(task('limit', { id: 'over', decision: { limit }, before }));
  await person.click(decision().getByRole('button', { name: 'Go on with Codex' }));
  expect(rust.asked('resume_task')).toMatchObject([
    { prompt: { ai: 'codex', model: 'gpt-7', effort: 'high' } },
  ]);
});

test('an agent goes on being itself, and what changes is the AI that it works with', async () => {
  const noa = agent({ id: 'noa', name: 'Noa' });
  const own = task('idle', { id: 'of-noa', agent: 'noa' });
  const { person } = await open(own, { agents: [noa] });
  expect(answers('Noa')).toBeTruthy();
  await choose(person, /^Codex/);
  expect(answers('Noa')).toBeTruthy();
  expect(
    inMain().getByText('Noa will go on with Codex. First it reads the whole conversation.'),
  ).toBeTruthy();
});

test('the conversation says from where another one answers, and what it read', async () => {
  const said = (is_cut: boolean) => [
    message({ kind: 'user', text: 'What is an index?', by: 'claude' }),
    message({ text: 'Like the one of a book.' }),
    message({ kind: 'user', text: 'And when not?', by: 'codex' }),
    message({ kind: 'switched', by: 'codex', is_cut, asked_at: Date.now() }),
    message({ text: 'When it is small.' }),
  ];
  const own = talk({ id: 'switched', ai: 'codex' });
  const { rust } = await open(own, {}, { conversation: said(false) });
  const line = await chat().findByText(/^From here on Codex answers\./);
  expect(line.textContent).toBe('From here on Codex answers. It read the whole conversation.');
  // Between what the person asked and what it answered, and it is no step of its work
  const words = screen.getByRole('region', { name: 'Conversation' }).textContent!;
  const at = ['And when not?', 'From here on', 'When it is small.'].map((x) => words.indexOf(x));
  expect([...at].sort((a, b) => a - b)).toEqual(at);
  expect(chat().queryByText(/step/)).toBeNull();
  // Each answer is of whoever gave it, for who cannot see the line
  const heads = chat().getAllByRole('heading', { level: 2 });
  expect(heads.map((x) => x.textContent)).toEqual(['You', 'Claude', 'You', 'Codex']);
  rust.answer('conversation', said(true));
  await rust.tell('conversation', 'switched');
  expect(await chat().findByText(/It was too long to read whole/)).toBeTruthy();
});

test('with no plan left, another AI that has some goes on with what was asked', async () => {
  const resets_at = Date.now() + 3600000;
  const limit = { kind: 'session', used: 100, resets_at, scope: '', days: 0 };
  const own = (id: string) => task('limit', { id, decision: { limit } });
  const { rust, person } = await open(own('spent'));
  expect(decision().getByText(/first it reads the whole conversation/)).toBeTruthy();
  await person.click(decision().getByRole('button', { name: 'Go on with Codex' }));
  expect(rust.asked('resume_task')).toMatchObject([{ prompt: { ai: 'codex' } }]);
  // And the box goes on with it: the next message is not for the one that ran out
  rust.answer('load_state', both(task('idle', { id: 'spent', ai: 'codex' })));
  await rust.tell('tasks');
  await waitFor(() => expect(answers('Codex')).toBeTruthy());
  expect(will('Claude')).toBeNull();
});

test('waiting for a plan is for the one that has it, whoever is chosen in the box', async () => {
  const resets_at = Date.now() + 3600000;
  const limit = { kind: 'session', used: 100, resets_at, scope: '', days: 0 };
  const own = task('limit', { id: 'waits', decision: { limit } });
  const { rust, person } = await open(own);
  await choose(person, /^Codex/);
  await person.click(decision().getByRole('button', { name: /^Wait until/ }));
  expect(rust.asked('wait_for_limit')).toMatchObject([{ prompt: { ai: 'claude', model: 'opus' } }]);
});

test('with no other one, a plan that ran out is waited for as before', async () => {
  const limit = { kind: 'session', used: 100, resets_at: Date.now() + 1e6, scope: '', days: 0 };
  const own = task('limit', { id: 'alone', decision: { limit } });
  await open(own, { accounts: [claude(), codex({ signed_in: false })] });
  expect(decision().queryByRole('button', { name: /^Go on with/ })).toBeNull();
  expect(inMain().queryByText(/^You can change halfway/)).toBeNull();
});
