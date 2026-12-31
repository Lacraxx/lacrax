import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { Context, Message, Status, Task } from '@lacrax/lib/api';
import { failure, message, settings, state, task } from '@lacrax/test/backend';
import { moveClock, stopClock } from '@lacrax/test/clock';
import { box, chat, inMain, open } from '@lacrax/test/window';

moveClock();

const context = (change: Partial<Context> = {}): Context => ({
  used: 58_000,
  limit: 400_000,
  most: 1_000_000,
  parts: [],
  ...change,
});
const PARTS: Context['parts'] = [
  { kind: 'talk', tokens: 40_000 },
  { kind: 'tools', tokens: 12_000 },
  { kind: 'rules', tokens: 6_000 },
];
const whole = ({ whole }: { whole: boolean }) => context(whole ? { parts: PARTS } : {});
const said = [
  message({ kind: 'user', text: 'Export it' }),
  message({ kind: 'action', verb: 'edit', text: 'a.ts' }),
  message({ text: 'All set' }),
];
// In that status since the same moment: being summed up does not change it
const SINCE = Date.now() - 120_000;
const one = (status: Status, change: Partial<Task> = {}) =>
  state([task(status, { id: 'one', since: SINCE, ...change })]);
const openIn = (
  status: Status,
  change: Partial<Task> = {},
  answers: Record<string, unknown> = {},
) => open({ load_state: one(status, change), conversation: said, context: whole, ...answers });

const ring = () => inMain().findByRole('button', { name: /^Context/ });
// It opens inside of the box where the person writes: nothing floats over what they read
const panel = () => within(screen.getByRole('region', { name: 'Write to the agent' }));
const isOpen = async () => (await ring()).getAttribute('aria-expanded') === 'true';
const line = (change: Partial<Message> = {}) =>
  message({ kind: 'compacted', between_turns: true, asked_at: Date.now(), ...change });

test('the ring says how full it is, and turns amber when it is about to be compacted', async () => {
  const { rust } = await openIn('idle');
  const button = await ring();
  expect(button.getAttribute('aria-label')).toBe('Context: 15% full');
  const look = () => button.querySelector('i')!;
  expect(look().style.getPropertyValue('--used')).toBe('14.499999999999998%');
  const before = look().className;
  rust.answer('context', context({ used: 330_000 }));
  await rust.tell('conversation', 'one');
  await waitFor(() => expect(button.getAttribute('aria-label')).toBe('Context: 83% full'));
  expect(look().className).not.toBe(before);
  // Over it for a moment, it does not go round again
  rust.answer('context', context({ used: 500_000 }));
  await rust.tell('conversation', 'one');
  await waitFor(() => expect(look().style.getPropertyValue('--used')).toBe('100%'));
});

test('there is no ring until its AI has said something', async () => {
  await openIn('idle', {}, { context: null });
  await chat().findByText('All set');
  expect(inMain().queryByRole('button', { name: /^Context/ })).toBeNull();
});

test('opened, it says what fills it, and only then is its AI asked', async () => {
  const { rust, person } = await openIn('idle');
  const button = await ring();
  expect(rust.asked('context').some(({ whole }) => whole)).toBe(false);
  await person.click(button);
  const parts = await panel().findAllByRole('listitem');
  expect(parts.map((x) => x.textContent)).toEqual([
    'What was said40k',
    'Tools12k',
    'Instructions6k',
    'Context15% full',
  ]);
  // In the place of what is chosen for the next message, which comes back on closing it
  expect(panel().queryByRole('button', { name: /^Model/ })).toBeNull();
  await person.click(button);
  expect(await isOpen()).toBe(false);
  expect(panel().getByRole('button', { name: /^Model/ })).toBeTruthy();
});

test('opened again it says at once what was known, and what was said since', async () => {
  const { rust, person } = await openIn('idle');
  await person.click(await ring());
  await panel().findByText('40k');
  await person.click(await ring());
  // Its AI takes a second to say it, and there is no need to wait for that
  rust.answer('context', ({ whole }: { whole: boolean }) =>
    whole ? new Promise(() => {}) : context({ used: 98_000 }),
  );
  rust.answer('load_state', one('idle', { since: Date.now() }));
  await rust.tell('tasks');
  await rust.tell('conversation', 'one');
  await waitFor(async () =>
    expect((await ring()).getAttribute('aria-label')).toBe('Context: 25% full'),
  );
  await person.click(await ring());
  expect(
    panel()
      .getAllByRole('listitem')
      .map((x) => x.textContent),
  ).toEqual(['What was said80k', 'Tools12k', 'Instructions6k', 'Context25% full']);
});

test('the first time its parts are already named, and only their size is missing', async () => {
  const { person } = await openIn(
    'idle',
    {},
    { context: ({ whole }: { whole: boolean }) => (whole ? new Promise(() => {}) : context()) },
  );
  await person.click(await ring());
  expect(panel().getByText('Tools')).toBeTruthy();
  expect(panel().queryByText('12k')).toBeNull();
  expect(panel().getByText('15% full')).toBeTruthy();
});

test('Codex does not say what fills it, and nobody waits for that', async () => {
  const codex = context({ limit: 258_400, most: 258_400 });
  const { person } = await openIn('idle', { ai: 'codex' }, { context: codex });
  await person.click(await ring());
  expect(panel().getByText('Codex does not say what fills it')).toBeTruthy();
  expect(panel().queryByText('Tools')).toBeNull();
  await person.click(panel().getByRole('button', { name: '258k' }));
  const near = panel().getByRole('group', { name: 'It compacts by itself near' });
  // Never more than what its model takes
  const all = within(near).getAllByRole('button');
  expect(all.map((x) => x.textContent)).toEqual(['100k', '200k', '258k']);
  expect(all.map((x) => x.getAttribute('aria-pressed'))).toEqual(['false', 'false', 'true']);
});

test('where it is compacted is chosen for that conversation, or for all of them', async () => {
  const { rust, person } = await openIn('running');
  await person.click(await ring());
  // They are only there for who presses the one that it has: it is hardly ever changed
  expect(panel().queryByRole('button', { name: '200k' })).toBeNull();
  await person.click(panel().getByRole('button', { name: '400k' }));
  expect(panel().getByText('From the next message on')).toBeTruthy();
  await person.click(panel().getByRole('button', { name: '200k' }));
  expect(rust.asked('set_compact_at')).toEqual([{ task: 'one', tokens: 200_000 }]);
  // Chosen, there is one again, and the keyboard is on it
  expect(panel().queryByRole('button', { name: '600k' })).toBeNull();
  await waitFor(() => expect(document.activeElement?.textContent).toBe('400k'));

  await person.click(screen.getByRole('button', { name: /Settings/ }));
  await person.click(screen.getByRole('button', { name: 'Model' }));
  const all = screen.getByRole<HTMLSelectElement>('combobox', {
    name: 'Compact long conversations',
  });
  expect(all.selectedOptions[0]!.textContent).toBe('Automatic');
  await person.selectOptions(all, 'Near 1 million');
  expect(rust.asked('save_settings')).toEqual([
    { settings: { ...settings, compact_at: 1_000_000 } },
  ]);
});

test('compacting it is asked first, right there, and not by a second click', async () => {
  const { rust, person } = await openIn('idle');
  await person.click(await ring());
  const clock = stopClock();
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  // The second click of two falls on what has just come
  await person.click(panel().getByRole('button', { name: 'Compact' }));
  expect(rust.asked('compact_task')).toEqual([]);
  clock.pass(600);
  await person.click(panel().getByRole('button', { name: 'Cancel' }));
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  expect(panel().getByText('Claude sums up what was said, and may forget details.')).toBeTruthy();
  clock.pass(600);
  await person.click(panel().getByRole('button', { name: 'Compact' }));
  expect(rust.asked('compact_task')).toEqual([{ task: 'one', wanted: true }]);
});

test('it says that it is compacting, and once it ends only the chat is left', async () => {
  const { rust, person } = await openIn('idle');
  await person.click(await ring());
  const clock = stopClock();
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  clock.pass(600);
  rust.answer('load_state', one('idle', { is_compacting: true }));
  await person.click(panel().getByRole('button', { name: 'Compact' }));
  await rust.tell('tasks');
  expect(await panel().findByText('Compacting the conversation…')).toBeTruthy();
  expect(await isOpen()).toBe(true);
  // What fills it is not asked meanwhile: it is about to be something else
  const asked = rust.asked('context').filter(({ whole }) => whole).length;
  rust.answer('load_state', one('idle'));
  await rust.tell('tasks');
  await waitFor(async () => expect(await isOpen()).toBe(false));
  expect(panel().queryByRole('button', { name: 'Compact now' })).toBeNull();
  expect(rust.asked('context').filter(({ whole }) => whole)).toHaveLength(asked);
  // What had the keyboard is gone, and the person goes on writing
  await waitFor(() => expect(document.activeElement).toBe(box()));
});

test('one so short that nobody saw it compacting closes too', async () => {
  const { person } = await openIn('idle');
  await person.click(await ring());
  const clock = stopClock();
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  clock.pass(600);
  await person.click(panel().getByRole('button', { name: 'Compact' }));
  await waitFor(async () => expect(await isOpen()).toBe(false));
});

test('Escape goes back one step, and then closes it where it was opened', async () => {
  const { person } = await openIn('idle');
  await person.click(await ring());
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Cancel'));
  await person.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Compact now'));
  expect(await isOpen()).toBe(true);
  await person.keyboard('{Escape}');
  expect(await isOpen()).toBe(false);
  await waitFor(async () => expect(document.activeElement).toBe(await ring()));
});

test('with the keyboard, the focus goes on in what came in its place', async () => {
  const { person } = await openIn('idle');
  await person.click(await ring());
  panel().getByRole('button', { name: 'Compact now' }).focus();
  await person.keyboard('{Enter}');
  // On the one that does nothing
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Cancel'));
  await person.keyboard('{Enter}');
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Compact now'));
});

test('at work it waits for its end, and that can be taken back', async () => {
  const { rust, person } = await openIn('running');
  await person.click(await ring());
  await person.click(panel().getByRole('button', { name: 'Compact when it ends' }));
  expect(rust.asked('compact_task')).toEqual([{ task: 'one', wanted: true }]);
  rust.answer('load_state', one('running', { compacts_next: true }));
  await rust.tell('tasks');
  expect(await panel().findByText('It compacts when it ends')).toBeTruthy();
  await person.click(panel().getByRole('button', { name: 'Remove' }));
  expect(rust.asked('compact_task').at(-1)).toEqual({ task: 'one', wanted: false });
});

test('while it is compacted the task is as it was, and what is sent waits for it', async () => {
  const live = [...said, line({ live: true, asked_at: 0 })];
  const { rust, person } = await openIn('idle', { is_compacting: true }, { conversation: live });
  expect(await chat().findByText('Claude is compacting the conversation…')).toBeTruthy();
  // Its answer is one, and it is not at work in it
  expect(chat().getByRole('button', { name: 'Copy' })).toBeTruthy();
  expect(chat().queryByText('Thinking…')).toBeNull();
  await person.click(inMain().getByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_task')).toEqual([{ task: 'one' }]);
  expect(screen.queryByText('Task stopped.')).toBeNull();

  rust.answer('conversation', [...live, message({ kind: 'user', text: 'And now in blue' })]);
  rust.answer('load_state', one('queued', { is_compacting: true }));
  await rust.tell('tasks');
  await rust.tell('conversation', 'one');
  expect(await chat().findByText('It starts once the conversation is compacted')).toBeTruthy();
});

test('its line stays where it happened, and says why when it could not', async () => {
  const { rust } = await openIn(
    'idle',
    {},
    { conversation: [...said, line(), message({ kind: 'user', text: 'Go on' })] },
  );
  const happened = await chat().findByText('Claude compacted the conversation');
  const next = chat().getByText('Go on');
  expect(happened.compareDocumentPosition(next)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  expect(happened.closest('p')!.querySelector('time')).toBeTruthy();

  const says = async (change: Partial<Message>, text: string) => {
    rust.answer('conversation', [...said, line(change)]);
    await rust.tell('conversation', 'one');
    expect(await chat().findByText(text)).toBeTruthy();
  };
  const could = 'Claude could not compact the conversation.';
  await says(
    { error: true, text: 'Not enough messages to compact.' },
    `${could} There is still too little to compact.`,
  );
  await says({ error: true, text: 'Overloaded' }, `${could} Overloaded`);
  await says({ unfinished: true }, 'Claude did not finish compacting the conversation');
});

test('by itself, it is one more step of its work, which is said when the box is folded', async () => {
  const work = [
    said[0]!,
    message({ kind: 'action', verb: 'edit', text: 'a.ts' }),
    message({ kind: 'compacted', live: true }),
  ];
  const { rust, person } = await openIn('running', {}, { conversation: work });
  expect(await chat().findByText('Compacting the conversation…')).toBeTruthy();
  expect(chat().queryByText('Claude is compacting the conversation…')).toBeNull();
  rust.answer('conversation', [
    ...work.slice(0, 2),
    message({ kind: 'compacted', asked_at: 5 }),
    message({ text: 'All set' }),
  ]);
  rust.answer('load_state', one('idle'));
  await rust.tell('tasks');
  await rust.tell('conversation', 'one');
  const inside = await chat().findByText('Claude compacted the conversation');
  // Said once: in its place or, with the box folded, over it
  expect(chat().queryByText('It compacted the conversation')).toBeNull();
  await person.click(inside.closest('details')!.querySelector('summary')!);
  expect(await chat().findByText('It compacted the conversation')).toBeTruthy();
  expect(chat().queryByText('Claude compacted the conversation')).toBeNull();
});

test('one that cannot be compacted now is said, and nothing else changes', async () => {
  const { person } = await openIn('idle', {}, { compact_task: failure('claude_missing') });
  await person.click(await ring());
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  await person.click(panel().getByRole('button', { name: 'Cancel' }));
  await person.click(panel().getByRole('button', { name: 'Compact now' }));
  await person.click(panel().getByRole('button', { name: 'Compact' }));
  expect(await screen.findByRole('alert')).toBeTruthy();
  // It is offered again, right where it was
  expect(await panel().findByRole('button', { name: 'Compact now' })).toBeTruthy();
  expect(box()).toBeTruthy();
});
