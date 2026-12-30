import { act, screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import { message, permission, state, task } from '@lacrax/test/backend';
import { moveClock, stopClock } from '@lacrax/test/clock';
import { box, choose, decision, done, inMain, list, open, sidebar } from '@lacrax/test/window';

moveClock();

test('what is sent under a permission denies it, and says so before', async () => {
  const { rust, person } = await open({ load_state: state([permission()]) });
  const warning = /^On sending it you deny this permission/;
  expect(screen.queryByText(warning)).toBeNull();
  await person.type(box(), 'use the test database');
  expect(screen.getByText(warning)).toBeTruthy();
  // Shift and Enter is one more line, as in every box
  await person.type(box(), '{Shift>}{Enter}{/Shift}');
  expect(rust.asked('answer_permission')).toEqual([]);
  await person.click(inMain().getByRole('button', { name: 'Deny and send' }));
  expect(rust.asked('answer_permission')).toEqual([
    {
      task: 'permission',
      request: 'request-1',
      allow: false,
      message: 'use the test database',
      always: false,
    },
  ]);
  await waitFor(() => expect(box().value).toBe(''));
});

test('what is written once the permission is in sight goes at once', async () => {
  const clock = stopClock();
  const { rust, person } = await open({ load_state: state([task('running', { id: 'fast' })]) });
  rust.answer('load_state', state([permission({ id: 'fast' })]));
  await rust.tell('tasks');
  await screen.findByRole('region', { name: 'Pending decision' });
  clock.pass(100);
  await person.type(box(), 'Not that one{Enter}');
  expect(rust.asked('answer_permission')).toMatchObject([{ message: 'Not that one' }]);
});

test('a permission that comes while the person sends something is not denied by it', async () => {
  const clock = stopClock();
  const { rust, person } = await open({ load_state: state([task('running', { id: 'one' })]) });
  await person.type(box(), 'And the tests');
  rust.answer('load_state', state([permission({ id: 'one' })]));
  await rust.tell('tasks');
  await screen.findByRole('region', { name: 'Pending decision' });
  clock.pass(300);
  await person.keyboard('{Enter}');
  expect(rust.asked('answer_permission')).toEqual([]);
  expect(box().value).toBe('And the tests');
  // Once there was time to read what it means now, it is what they want
  clock.pass(500);
  await person.keyboard('{Enter}');
  expect(rust.asked('answer_permission')).toMatchObject([{ allow: false }]);
});

test.each([
  ['Allow', 'running'],
  ['Stop', 'stopped'],
] as const)('what was written is not lost by pressing %s', async (name, status) => {
  const { rust, person } = await open({ load_state: state([permission({ id: name })]) });
  await person.type(box(), 'And then the tests');
  await person.click(inMain().getByRole('button', { name }));
  expect(rust.asked('answer_permission').map(({ message }) => message)).toEqual(
    name === 'Allow' ? [''] : [],
  );
  rust.answer('load_state', state([task(status, { id: name })]));
  await rust.tell('tasks');
  await waitFor(() => expect(box().value).toBe('And then the tests'));
});

test('what was being written is there again after looking at another task', async () => {
  const review = task('idle', { id: 'draft' });
  const { rust, person } = await open({ load_state: state([review, done()]) });
  await person.type(box(), 'Shorter names');
  await choose(person, 'A task that is done');
  expect(box().value).toBe('');
  await choose(person, 'A task in idle');
  expect(box().value).toBe('Shorter names');
  await person.click(inMain().getByRole('button', { name: 'Send' }));
  expect(rust.asked('send_message')[0]).toMatchObject({ prompt: { text: 'Shorter names' } });
});

test('a working agent is written to, and what it has not read can be taken back', async () => {
  const doing = { verb: 'edit', text: 'src/cart.ts' } as const;
  const load_state = state([task('running', { doing })]);
  const { rust, person } = await open({ load_state }, false);
  await person.click(sidebar().getByRole('button', { name: /^shop/ }));
  expect(list().getByText('Edits cart.ts')).toBeTruthy();
  await person.click(list().getByRole('button'));
  rust.answer('conversation', [message({ kind: 'said', text: 'And the tests', waiting: 'id-1' })]);
  await person.type(box(), 'And the tests{Enter}');
  expect(rust.asked('send_message')).toMatchObject([{ prompt: { text: 'And the tests' } }]);
  await waitFor(() => expect(box().value).toBe(''));
  await rust.tell('conversation', 'running');
  expect(await inMain().findByText('It reads it when this step ends')).toBeTruthy();
  // One more, without waiting for anything
  await person.type(box(), 'And the docs{Enter}');
  expect(rust.asked('send_message')).toHaveLength(2);
  await waitFor(() => expect(box().value).toBe(''));
  await person.type(box(), 'Also');
  rust.answer('take_back', { text: 'And the tests', images: [], attached: [] });
  await person.click(inMain().getByRole('button', { name: 'Remove' }));
  expect(rust.asked('take_back')).toEqual([{ task: 'running', said: 'id-1' }]);
  await waitFor(() => expect(box().value).toBe('And the tests\n\nAlso'));
  // When its agent was faster there is nothing to write again
  rust.answer('take_back', null);
  await person.click(inMain().getByRole('button', { name: 'Remove' }));
  expect(box().value).toBe('And the tests\n\nAlso');
});

test('what is chosen while it works is for the next message, and says so', async () => {
  const at = (status: 'running' | 'idle') => state([task(status, { id: 'later' })]);
  const { rust, person } = await open({ load_state: at('running') });
  // In both of its menus, and only while it works
  expect(inMain().getAllByText('From the next message on')).toHaveLength(2);
  await person.click(inMain().getByRole('button', { name: /^Permissions: Ask/ }));
  await person.click(inMain().getByRole('menuitemradio', { name: /^Plan only/ }));
  await person.type(box(), 'And the tests{Enter}');
  expect(rust.asked('send_message')).toMatchObject([
    { atWork: true, prompt: { text: 'And the tests', permissions: 'plan' } },
  ]);
  // It is still what was chosen once that one is on its way
  await waitFor(() => expect(box().value).toBe(''));
  expect(inMain().getByRole('button', { name: 'Permissions: Plan only' })).toBeTruthy();
  rust.answer('load_state', at('idle'));
  await rust.tell('tasks');
  await waitFor(() => expect(inMain().queryByText('From the next message on')).toBeNull());
});

test('what is written while it works is there to send when it finishes', async () => {
  const at = (status: 'running' | 'idle', since: number) =>
    state([task(status, { id: 'finishes', since, added: 3 })]);
  const { rust, person } = await open({ load_state: at('running', 1) });
  await person.type(box(), 'And the');
  rust.answer('load_state', at('idle', 2));
  await rust.tell('tasks');
  await waitFor(() => expect(inMain().queryByRole('button', { name: 'Stop' })).toBeNull());
  // Still writing: nothing moved from under the person
  await person.keyboard(' tests');
  expect(box().value).toBe('And the tests');
  await person.keyboard('{Enter}');
  expect(rust.asked('send_message')[0]).toMatchObject({ prompt: { text: 'And the tests' } });
});

test('what is sent just as it finishes goes at once: it is one more message', async () => {
  const clock = stopClock();
  const at = (status: 'running' | 'idle', since: number) =>
    state([task(status, { id: 'just-now', since })]);
  const { rust, person } = await open({ load_state: at('running', 1) });
  await person.type(box(), 'And the tests');
  rust.answer('load_state', at('idle', 2));
  await rust.tell('tasks');
  await waitFor(() => expect(inMain().queryByRole('button', { name: 'Stop' })).toBeNull());
  clock.pass(100);
  await person.click(inMain().getByRole('button', { name: 'Send' }));
  expect(rust.asked('send_message')).toMatchObject([{ prompt: { text: 'And the tests' } }]);
  await waitFor(() => expect(box().value).toBe(''));
});

test('what is written while a message is on its way stays in the box', async () => {
  const { rust, person } = await open({
    load_state: state([task('running', { id: 'on-its-way' })]),
  });
  let arrived: () => void = () => {};
  rust.answer('send_message', () => new Promise<void>((done) => (arrived = done)));
  await person.type(box(), 'And the tests{Enter}');
  await person.type(box(), ' Also the docs');
  await act(async () => arrived());
  await waitFor(() => expect(box().value).toBe('Also the docs'));
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { text: 'And the tests' }, atWork: true },
  ]);
});

test('a stopped task goes on with what was written, or with nothing', async () => {
  const stopped = (since: number) => state([task('stopped', { since })]);
  const { rust, person } = await open({ load_state: stopped(1) });
  await person.click(decision().getByRole('button', { name: 'Resume' }));
  rust.answer('load_state', stopped(2));
  await rust.tell('tasks');
  await person.type(box(), 'Skip the emails');
  await person.click(decision().getByRole('button', { name: 'Resume' }));
  const texts = rust.asked('resume_task').map(({ prompt }) => (prompt as { text: string }).text);
  expect(texts).toEqual(['', 'Skip the emails']);
  expect(rust.asked('resume_task')[0]!.otherwise).toBeTruthy();
});
