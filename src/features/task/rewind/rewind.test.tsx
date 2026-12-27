import { cleanup, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { Aside, Message, RewindCheck, Status, Task } from '@lacrax/lib/api';
import { moveClock } from '@lacrax/test/clock';
import { agent, failure, message, state, task } from '@lacrax/test/backend';
import { box, decision, dialog, inMain, open as openAt, opened } from '@lacrax/test/window';

moveClock();

const you = (text: string, turn: string | null = text) =>
  message({ kind: 'user', text, turn, asked_at: Date.now() - 60000 });
const says = (text: string) => message({ text });
const ran = (text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb: 'run', text, ...change });

const FIRST = [you('Keep the dates'), ran('npm test'), says('They stay.')];
const SECOND = [
  you('Another day too'),
  ran('npm install idb-keyval'),
  ran('rm all', { denied: 'person', error: true }),
  ran('npm test'),
  says('It remembers them.'),
];
const check = (change: Partial<RewindCheck> = {}): RewindCheck => ({
  gone: ['src/storage.ts'],
  back: ['package.json', 'src/filter.ts'],
  own: [],
  ...change,
});
const aside = (change: Partial<Aside> = {}) =>
  message({
    kind: 'aside',
    aside: { id: 'back-1', at: Date.now(), files: 3, messages: SECOND, ...change },
  });

// Each one, a task of its own: what is written in a box stays from one test to the next
let many = 0;

async function open(
  conversation: Message[],
  {
    status = 'review',
    change = {},
    ...answers
  }: Record<string, unknown> & { status?: Status; change?: Partial<Task> } = {},
) {
  const id = `task-${(many += 1)}`;
  const one = task(status, { id, ...change });
  const all = await openAt({
    load_state: state([one], { agents: [agent({ id: 'noa', name: 'Noa' })] }),
    conversation,
    check_rewind: check(),
    rewind_task: { text: 'Another day too', images: [], attached: [] },
    ...answers,
  });
  await waitFor(() => expect(screen.queryByText('Loading the conversation…')).toBeNull());
  return { ...all, id };
}

const ARROW = 'Go back to before this message';
const ASKS = 'Go back to before this message?';
const press = (person: UserEvent, name: string | RegExp) =>
  person.click(dialog(ASKS).getByRole('button', { name }));
async function ask(person: UserEvent, n = -1) {
  await person.click(inMain().getAllByRole('button', { name: ARROW }).at(n)!);
  return within(await screen.findByRole('dialog', { name: ASKS }));
}

test('it says what goes back and what does not, and the message is in the box again', async () => {
  const { rust, person, id } = await open([...FIRST, ...SECOND], { change: { agent: 'noa' } });
  const asks = await ask(person);
  expect(await asks.findByText('3 files go back to how they were')).toBeTruthy();
  const told = screen.getByRole('dialog', { name: ASKS }).textContent;
  expect(told).toContain('Goes away: storage.ts. Come back: package.json, filter.ts.');
  expect(told).toContain('Noa forgets what came after');
  // Only what ran since then: neither what was denied nor what the first message ran
  expect(told).toContain('What 2 commands did outside of those files stays');
  expect(told).toContain('npm install idb-keyval, npm test.');
  expect(rust.asked('check_rewind')).toEqual([{ task: id, turn: 'Another day too' }]);
  expect(rust.asked('rewind_task')).toEqual([]);

  rust.answer('conversation', [...FIRST, aside()]);
  await press(person, 'Go back');
  expect(rust.asked('rewind_task')).toEqual([{ task: id, turn: 'Another day too' }]);
  await waitFor(() => expect(screen.queryByRole('dialog', { name: ASKS })).toBeNull());
  expect(box().value).toBe('Another day too');
  await waitFor(() => expect(document.activeElement).toBe(box()));
});

test('from the card it goes back to before the last message', async () => {
  const { person } = await open([...FIRST, ...SECOND]);
  await person.click(decision().getByRole('button', { name: 'Go back to how it was' }));
  const asks = within(await screen.findByRole('dialog', { name: ASKS }));
  expect(asks.getByText('Another day too')).toBeTruthy();
  await press(person, 'Cancel');
  expect(screen.queryByRole('dialog', { name: ASKS })).toBeNull();
});

test('what changes the answer is told before going back', async () => {
  const own = check({ own: ['src/filter.ts'] });
  const pull_request = 'https://github.com/ana/shop/pull/48';
  const merged: Partial<Task> = { merged_into: 'develop', pull_request, added: 3 };
  const cases: [Parameters<typeof open>[1], string[], string][] = [
    [{ check_rewind: own }, ['What you changed is put aside too', 'filter.ts'], 'Go back'],
    [{ status: 'running' }, ['Claude is at work, and stops'], 'Stop and go back'],
    [
      { status: 'done', change: merged },
      ['What you already merged into develop stays', 'ana/shop#48', 'The task opens again'],
      'Go back',
    ],
    [
      { check_rewind: check({ gone: [], back: [] }) },
      ['The files stay as they are', 'None has changed since this message.'],
      'Go back',
    ],
  ];
  for (const [options, words, button] of cases) {
    const { person } = await open([...FIRST, ...SECOND], options);
    const asks = await ask(person);
    await asks.findByText(/What 2 commands/);
    for (const text of words)
      expect(screen.getByRole('dialog', { name: ASKS }).textContent).toContain(text);
    expect(asks.getByRole('button', { name: button })).toBeTruthy();
    await press(person, 'Cancel');
    cleanup();
  }
});

test('if it cannot, nothing changed and it can be tried again', async () => {
  const { rust, person } = await open([...FIRST, ...SECOND], {
    rewind_task: failure('file_in_use', 'src/filter.ts'),
  });
  await ask(person);
  await waitFor(() => press(person, 'Go back'));
  const alert = await dialog(ASKS).findByRole('alert');
  expect(alert.textContent).toContain('src/filter.ts is open in another program. Nothing changed');
  expect(box().value).toBe('');
  rust.answer('rewind_task', { text: 'Another day too', images: [], attached: [] });
  await press(person, 'Try again');
  await waitFor(() => expect(box().value).toBe('Another day too'));
});

test('a message with nothing to go back to says why, and offers nothing else', async () => {
  const { person } = await open([...FIRST], { check_rewind: failure('point_missing') });
  const asks = await ask(person);
  expect((await asks.findByRole('alert')).textContent).toContain('there is nothing to go back to');
  expect(asks.queryByRole('button', { name: 'Go back' })).toBeNull();
  expect(asks.getByRole('button', { name: 'Close' })).toBeTruthy();
});

test('what was put aside is folded where it happened, and comes back when asked', async () => {
  const after = [you('Another day too, without installing'), says('Done without it.')];
  const { rust, person, id } = await open([...FIRST, aside(), ...after]);
  const main = screen.getByRole('main').textContent!;
  const line = 'You went back. 1 message and 3 files were put aside';
  expect(main.indexOf('They stay.')).toBeLessThan(main.indexOf(line));
  expect(main.indexOf(line)).toBeLessThan(main.indexOf('without installing'));
  expect(main).not.toContain('It remembers them.');
  await person.click(inMain().getByText(line, { exact: false, selector: 'summary *' }));
  expect(await inMain().findByText('It remembers them.')).toBeTruthy();
  // Neither the message in it nor what the first one did afterwards is taken for the last one
  expect(inMain().getAllByRole('button', { name: ARROW })).toHaveLength(2);
  await person.click(inMain().getByRole('button', { name: 'Recover' }));
  expect(rust.asked('recover_aside')).toEqual([{ task: id, aside: 'back-1' }]);
});

test('what was put aside says what nobody read, and that it goes away with the task', async () => {
  const unread = message({ kind: 'said', text: 'And hurry', waiting: '1' });
  const { person } = await open([...FIRST, aside({ messages: [...SECOND, unread] })], {
    status: 'done',
    change: { added: 3 },
    discard_loss: { files: 1, added: 0, kept_in: 'develop', aside: 1 },
  });
  await person.click(inMain().getByText(/^You went back\./));
  expect(await inMain().findByText('It did not read this message')).toBeTruthy();
  for (const [line, name] of [
    ['Discard the work…', /^Discard/],
    ['Delete…', /^Delete/],
  ] as const) {
    await person.click(inMain().getByRole('button', { name: /^More about this/ }));
    await person.click(screen.getByRole('menuitem', { name: line }));
    expect(await dialog(name).findByText(/^What you put aside .* is lost too/)).toBeTruthy();
    await person.click(dialog(name).getByRole('button', { name: 'Keep it' }));
  }
});

test('recovering takes out of the box the message that is in the conversation again', async () => {
  const { rust, person, id } = await open([...FIRST, ...SECOND]);
  const recover = async (written: string) => {
    rust.answer('conversation', [...FIRST, aside()]);
    await ask(person);
    await waitFor(() => press(person, 'Go back'));
    await rust.tell('conversation', id);
    await waitFor(() => expect(box().value).toContain('Another day too'));
    if (written) await person.type(box(), written);
    rust.answer('conversation', [...FIRST, ...SECOND]);
    await person.click(await inMain().findByRole('button', { name: 'Recover' }));
    await rust.tell('conversation', id);
    await waitFor(() => expect(inMain().queryByRole('button', { name: 'Recover' })).toBeNull());
  };
  await recover('');
  expect(box().value).toBe('');
  await recover(', please');
  expect(box().value).toBe('Another day too, please');
});

test('nothing is recovered while it works, nor from what was thrown away', async () => {
  await open([...FIRST, aside(), you('Go on')], { status: 'running' });
  const recover = inMain().getByRole<HTMLButtonElement>('button', { name: 'Recover' });
  expect([recover.disabled, recover.dataset.tip]).toEqual([true, 'Stop it first']);
  cleanup();
  const gone = { status: 'cancelled' as const, change: { discarded: true } };
  await open([you('Keep the dates', null), aside()], gone);
  expect(inMain().queryByRole('button', { name: 'Recover' })).toBeNull();
  expect(inMain().queryByRole('button', { name: ARROW })).toBeNull();
});

test('before the first message there is a task that has not started', async () => {
  const { rust, person } = await open([aside()], { status: 'idle' });
  expect(opened()).toBe('A task in idle');
  expect(inMain().getByText('Not started')).toBeTruthy();
  expect(box().placeholder).toBe('Write what you need');
  expect(screen.queryByRole('region', { name: 'Pending decision' })).toBeNull();
  // What it was asked for at the beginning is still what is saved to repeat it
  await person.click(inMain().getByRole('button', { name: /^More about this/ }));
  await person.click(screen.getByRole('menuitem', { name: 'Save it to repeat it' }));
  await waitFor(() => expect(rust.asked('save_task')).toHaveLength(1));
  expect(rust.asked('save_task')[0]!.prompt).toMatchObject({ text: 'Another day too' });
});
