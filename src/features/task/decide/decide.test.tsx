import { act, screen, waitFor, within } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { Decision, Message, Prompt } from '@lacrax/lib/api';
import { fileChange, message, permission, state, task } from '@lacrax/test/backend';
import { moveClock, stopClock } from '@lacrax/test/clock';
import {
  beside,
  box,
  chat,
  choose,
  decision,
  inMain,
  open,
  opened,
  projects,
  sidebar,
} from '@lacrax/test/window';

moveClock();

test('allowing sends the request that is on screen, and only that', async () => {
  const { rust, person } = await open({ load_state: state([permission()]) });
  await choose(person, 'A task in permission');
  expect(decision().getByText('npm run migrate')).toBeTruthy();
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  expect(rust.asked('answer_permission')).toEqual([
    { task: 'permission', request: 'request-1', allow: true, message: '', always: false },
  ]);
});

test('a double click does not approve the next request', async () => {
  const clock = stopClock();
  const { rust, person } = await open({ load_state: state([permission()]) });
  await choose(person, 'A task in permission');
  clock.pass(600);
  await person.dblClick(decision().getByRole('button', { name: 'Allow' }));
  expect(rust.asked('answer_permission')).toHaveLength(1);
});

test('a press that was for something else does not decide', async () => {
  // Only what the page does by itself: nobody is scrolling
  const told: ResizeObserverCallback[] = [];
  const size = { contentRect: { width: 1200 } } as ResizeObserverEntry;
  const grows = () => told.forEach((tell) => tell([size], {} as ResizeObserver));
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(tell: ResizeObserverCallback) {
        told.push(tell);
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  const clock = stopClock();
  const { rust, person } = await open({ load_state: state([permission()]) });
  const allow = () => person.click(decision().getByRole('button', { name: 'Allow' }));
  // The second click on the row that opened it lands here
  await allow();
  clock.pass(600);
  // Something above has just come, and the button is where another thing was
  grows();
  clock.pass(200);
  await allow();
  expect(rust.asked('answer_permission')).toEqual([]);
  clock.pass(400);
  await allow();
  expect(rust.asked('answer_permission')).toHaveLength(1);
  vi.unstubAllGlobals();
});

test('a click repeated while the answer is slow does not approve the next request', async () => {
  const clock = stopClock();
  let saved: () => void = () => {};
  const asks = (request: string, since: number) => {
    const { decision } = permission();
    return state([permission({ since, decision: { ...decision, id: request, code: request } })]);
  };
  const { rust, person } = await open({
    load_state: asks('first', 1),
    answer_permission: () => new Promise<void>((done) => (saved = done)),
  });
  clock.pass(600);
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  clock.pass(900);
  await act(async () => saved());
  // The same agent asks for something else, in the same place
  rust.answer('load_state', asks('second', 2));
  await rust.tell('tasks');
  await waitFor(() => expect(decision().getByText('second')).toBeTruthy());
  clock.pass(300);
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  expect(rust.asked('answer_permission')).toHaveLength(1);
  clock.pass(500);
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  expect(rust.asked('answer_permission')).toMatchObject([
    { request: 'first' },
    { request: 'second' },
  ]);
});

test('no single key approves anything', async () => {
  const { rust, person } = await open({ load_state: state([permission()]) });
  await choose(person, 'A task in permission');
  await person.keyboard('aAyYsSpP{Enter}');
  expect(rust.asked('answer_permission')).toEqual([]);
});

test('denying takes one click', async () => {
  const { rust, person } = await open({ load_state: state([permission()]) });
  await person.click(decision().getByRole('button', { name: 'Deny' }));
  expect(rust.asked('answer_permission')).toEqual([
    { task: 'permission', request: 'request-1', allow: false, message: '', always: false },
  ]);
});

test('"Always allow" leaves the task alone, also with what is sent to it next', async () => {
  const { rust, person } = await open({ load_state: state([permission()]) });
  await choose(person, 'A task in permission');
  await person.click(decision().getByRole('button', { name: 'Always allow' }));
  expect(rust.asked('answer_permission')[0]).toMatchObject({ allow: true, always: true });
  rust.answer('load_state', state([task('idle', { id: 'permission', permissions: 'auto' })]));
  await rust.tell('tasks');
  expect(await screen.findByRole('button', { name: 'Permissions: Auto' })).toBeTruthy();
  await person.type(box(), 'And now the tests{Enter}');
  const [{ prompt }] = rust.asked('send_message') as [{ prompt: Prompt }];
  expect(prompt.permissions).toBe('auto');
});

test('what leaves the computer says so, and is only for this time', async () => {
  const push: Decision = {
    id: 'p',
    kind: 'command',
    code: 'git push origin main',
    leaves: true,
    once: true,
  };
  const { person } = await open({ load_state: state([permission({ decision: push })]) });
  await choose(person, 'A task in permission');
  expect(decision().getByText('It leaves your PC, and Lacrax cannot undo it.')).toBeTruthy();
  const buttons = decision().getAllByRole('button');
  expect(buttons.map((x) => x.textContent)).toEqual(['Allow', 'Deny']);
});

test('the mode that asks for nothing is never the first, and says what it does', async () => {
  const free = task('idle', { permissions: 'bypassPermissions' });
  const { person } = await open({ load_state: state([free]) });
  await choose(person, 'A task in idle');
  const menu = within(screen.getAllByRole('menu', { name: 'Permissions' })[0]!);
  const all = menu.getAllByRole('menuitemradio');
  expect(all[0]!.textContent).toMatch(/^Auto/);
  expect(menu.getByRole('menuitemradio', { checked: true }).textContent).toMatch(
    /^Without asking.*also deleting, uploading and publishing/,
  );
});

test('an edit of every match says so before it is allowed', async () => {
  const edit: Decision = { id: 'e', kind: 'edit', code: '- a\n+ b', detail: 'src/a.ts' };
  const one = permission({
    id: 'one',
    title: 'One match',
    decision: { ...edit, everywhere: false },
  });
  const all = permission({
    id: 'all',
    title: 'Every one',
    decision: { ...edit, everywhere: true },
  });
  const { person } = await open({ load_state: state([one, all]) });
  await choose(person, 'One match');
  expect(decision().queryByText(/every match/)).toBeNull();
  await choose(person, 'Every one');
  expect(decision().getByText(/every match/)).toBeTruthy();
});

test('a question is answered with an option or with your own words', async () => {
  const asks = (since: number) =>
    state([
      task('question', {
        since,
        decision: { question: 'Blue or green?', options: ['Blue', 'Green'] },
      }),
    ]);
  const { rust, person } = await open({ load_state: asks(1) });
  await choose(person, 'A task in question');
  await person.click(decision().getByRole('button', { name: 'Green' }));
  // It asks the same again, so fast that the window never saw it work
  rust.answer('load_state', asks(2));
  await rust.tell('tasks');
  await person.type(box(), 'Neither{Enter}');
  const texts = rust.asked('send_message').map(({ prompt }) => (prompt as { text: string }).text);
  expect(texts).toEqual(['Green', 'Neither']);
});

test('an option goes with what the box says, and not with what its agent worked with', async () => {
  const question = { question: 'Blue or green?', options: ['Blue', 'Green'] };
  const asks = task('question', { id: 'chosen', permissions: 'auto', decision: question });
  const { rust, person } = await open({ load_state: state([asks]) });
  await person.click(inMain().getByRole('menuitemradio', { name: /^Plan only/ }));
  await person.click(decision().getByRole('button', { name: 'Green' }));
  expect(rust.asked('send_message')).toMatchObject([
    { prompt: { text: 'Green', permissions: 'plan', attached: [] } },
  ]);
});

test('the decision is there before the conversation is, and does not move when it comes', async () => {
  let answer: (messages: Message[]) => void = () => {};
  await open({
    load_state: state([permission()]),
    conversation: () => new Promise((done) => (answer = done)),
  });
  expect(await screen.findByText('Loading the conversation…')).toBeTruthy();
  const button = decision().getByRole('button', { name: 'Allow' });
  // It is the last thing of the chat, and the box is out of it
  const own = screen.getByRole('region', { name: 'Conversation' });
  expect(own.contains(button) && !own.contains(box())).toBe(true);
  await act(async () => answer([]));
  expect(button.isConnected).toBe(true);
});

test('on deciding, the piece goes into its place', async () => {
  const { person } = await open({ load_state: state([permission()]) });
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  const card = screen.getByRole('region', { name: 'Pending decision' });
  await waitFor(() => expect(card.dataset.settled).toBe('true'));
});

test('after deciding nobody is taken away, and the next one that waits is offered', async () => {
  const other = permission({ id: 'b', title: 'Of the blog', project: 'blog', since: 5 });
  const works = task('running', { id: 'works', title: 'At work' });
  const { rust, person } = await open(
    { load_state: state([permission({ since: 1 }), other, works], { projects }) },
    false,
  );
  // Whoever only reads is not told to leave
  await person.click(sidebar().getByRole('button', { name: /^At work/ }));
  expect(inMain().queryByRole('button', { name: /^Also waiting for you/ })).toBeNull();
  await person.click(sidebar().getByRole('button', { name: /^A task in permission/ }));
  await person.click(decision().getByRole('button', { name: 'Allow' }));
  rust.answer('load_state', state([task('running', { id: 'permission' }), other], { projects }));
  await rust.tell('tasks');
  const next = await screen.findByRole('button', { name: 'Also waiting for you: Of the blog' });
  expect(opened()).toBe('A task in running');
  // The button that was pressed is gone: whoever has a keyboard goes on in the box
  await waitFor(() => expect(document.activeElement).toBe(box()));
  await person.click(next);
  expect(opened()).toBe('Of the blog');
});

test('what ended asks for nothing, and its changes are one press away', async () => {
  const list_changes = [fileChange('src/cart.ts', { added: 2 })];
  const edited = message({ kind: 'action', verb: 'edit', text: 'src/cart.ts' });
  const { person } = await open({
    load_state: state([task('idle', { title: 'With code', files: 1, added: 2 })]),
    list_changes,
    conversation: [edited, message({ text: 'The dates stay.' })],
  });
  expect(await chat().findByText('The dates stay.')).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Pending decision' })).toBeNull();
  await person.click(await chat().findByRole('button', { name: 'See the changes' }));
  expect(beside().getByRole('region', { name: 'src/cart.ts' })).toBeTruthy();
  // With only the code there is nothing in the chat that somebody has to go back to
  await person.click(beside().getByRole('button', { name: 'Make it bigger' }));
  expect(screen.queryByRole('button', { name: 'An answer waits for you' })).toBeNull();
});

test('one that waits for another in the same folder says for which', async () => {
  const waits = task('queued', { title: 'The header', created_at: 9, behind: 'running' });
  const load_state = state([task('running', { title: 'The cart', created_at: 1 }), waits]);
  const { rust, person } = await open({ load_state, conversation: [message({ kind: 'user' })] });
  await choose(person, 'The header');
  const line = 'It starts when “The cart” ends';
  expect(await chat().findByText(line)).toBeTruthy();
  // With a copy to work in, it waits for nobody, and the other one goes on
  const begins = { ...waits, behind: '' };
  rust.answer('load_state', state([task('running', { title: 'The cart', created_at: 1 }), begins]));
  await rust.tell('tasks');
  await waitFor(() => expect(chat().queryByText(line)).toBeNull());
});

test('an action that was cut short is not told as done', async () => {
  const cut = message({ kind: 'action', text: 'rm all', verb: 'run', unfinished: true });
  const { person } = await open({ load_state: state([task('stopped')]), conversation: [cut] });
  // In the line that sums the turn up, and on its own row
  const line = await chat().findByRole('button', { name: /^Runs rm all/ });
  expect(line.textContent).toBe('Runs rm allIt did not finish');
  await person.click(line);
  const row = chat().getByText('rm all').closest('summary')!;
  expect(row.textContent).toBe('Runsrm allIt did not finish');
});
