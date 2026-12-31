import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { App } from '@lacrax/app/App';
import type { Message, Status, Task } from '@lacrax/lib/api';
import { backend, fileChange, goToTasks, message, state, task } from '@lacrax/test/backend';
import { beside, openBeside } from '@lacrax/test/window';

const you = (text: string, images = 0) => message({ kind: 'user', text, images });
const says = (text: string) => message({ text });
const did = (verb: Message['verb'], text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb, text, ...change });

async function open(
  status: Status,
  conversation: Message[],
  { change = {}, ...answers }: Record<string, unknown> & { change?: Partial<Task> } = {},
) {
  const load_state = state([task(status, { id: 'one', ...change })]);
  const rust = backend({ load_state, conversation, ...answers });
  render(<App />);
  await screen.findByRole('heading', { name: 'Projects' });
  goToTasks();
  await screen.findByRole('region', { name: 'Conversation' });
  const person = userEvent.setup();
  await waitFor(() => expect(screen.queryByText('Loading the conversation…')).toBeNull());
  return { rust, person };
}
const whole = () => screen.getByRole('region', { name: 'Conversation' });
const thread = () => within(whole());
const work = () => thread().getByText(/^(Edited|Ran|Runs|Read|Asked) /, { selector: 'summary *' });

const FIXED = [
  you('The filter is lost'),
  says('Let me look'),
  did('read', 'src/list.ts'),
  did('edit', 'src/pages.ts'),
  did('run', 'npm test', { result: 'Files 3\n  Tests  87 passed (87)' }),
  says('It is kept now.'),
];

test('the work of a turn that ended is one line, with its files and commands in it', async () => {
  const { person } = await open('idle', FIXED);
  const panel = whole();
  expect(panel.textContent).toContain('Edited pages.ts, ran npm test, and read list.ts');
  expect(thread().getByText('It is kept now.')).toBeTruthy();
  expect(thread().queryByText('Let me look')).toBeNull();
  await person.click(panel.querySelector('summary')!);
  expect(await thread().findByText('Let me look')).toBeTruthy();
  // How a command ended is read without opening it
  expect(thread().getByText('Tests 87 passed (87)')).toBeTruthy();
});

test('what it does is in sight while it works, and does not fold when it ends', async () => {
  const { rust } = await open('running', FIXED.slice(0, -1));
  expect(thread().getByText('Let me look')).toBeTruthy();
  expect(thread().getByText('Thinking…')).toBeTruthy();
  rust.answer('conversation', FIXED);
  rust.answer('load_state', state([task('idle', { id: 'one' })]));
  await rust.tell('conversation', 'one');
  await rust.tell('tasks');
  expect(await thread().findByText('It is kept now.')).toBeTruthy();
  expect(thread().queryByText('Thinking…')).toBeNull();
  expect(thread().getByText('Let me look')).toBeTruthy();
});

test('what was denied is told with the words of the person', async () => {
  const denied = (change: Partial<Message>) =>
    did('run', 'rm all', { denied: 'person', error: true, ...change });
  await open('running', [
    you('Clean it'),
    denied({ result: 'Leave the backups alone' }),
    denied({ denied: 'time' }),
  ]);
  // By the person, or because nobody answered
  expect(thread().getByText('You denied')).toBeTruthy();
  expect(thread().getByText('Denied')).toBeTruthy();
  expect(thread().getByText('You denied 2')).toBeTruthy();
  expect(thread().getByText('Leave the backups alone')).toBeTruthy();
  expect(thread().getByText('Nobody answered in time, so it was denied.')).toBeTruthy();
});

test('several files denied at once are told with one answer', async () => {
  const denied = { denied: 'person', error: true, result: 'Only the first one' } as const;
  const files = ['a.ts', 'b.ts'].map((name) => did('edit', name, denied));
  await open('running', [you('Change them'), ...files], { change: { ai: 'codex' } });
  expect(thread().getAllByText('You denied')).toHaveLength(2);
  expect(thread().getAllByText('Only the first one')).toHaveLength(1);
});

test('what the person let through is told as theirs, once it ran', async () => {
  const allowed = did('run', 'npm run migrate', { allowed: true, result: 'Done' });
  const { rust } = await open('running', [you('Do it'), { ...allowed, live: true }]);
  expect(thread().queryByText('You allowed')).toBeNull();
  rust.answer('conversation', [you('Do it'), allowed, did('run', 'npm test')]);
  await rust.tell('conversation', 'one');
  const row = (await thread().findByText('You allowed')).closest('summary')!;
  expect(row.textContent).toContain('npm run migrate');
  // What nobody was asked for is told as always
  const rows = thread()
    .getAllByText('Ran')
    .map((x) => x.closest('summary'));
  expect(rows.length > 0 && !rows.includes(row)).toBe(true);
});

test('what the agent read halfway is one more step, and what it has not read is apart', async () => {
  const said = (text: string, change: Partial<Message> = {}) =>
    message({ kind: 'said', text, ...change });
  const file = { name: 'a.pdf', path: '', is_folder: false };
  await open('running', [
    you('Do it'),
    did('edit', 'a.ts'),
    said('In blue'),
    did('edit', 'b.ts'),
    said('In green', { waiting: '1' }),
    said('As in here', { waiting: '2', attached: [file], goes_next: true }),
  ]);
  const steps = within(whole().querySelector('details')!);
  expect(steps.getByText('It read your message')).toBeTruthy();
  expect(steps.getByText('In blue')).toBeTruthy();
  expect(steps.queryByText('In green')).toBeNull();
  expect(thread().getByText('It reads it when this step ends')).toBeTruthy();
  expect(thread().getByText('It reads it when it finishes')).toBeTruthy();
  // One message of the person begins a turn: these do not
  expect(thread().getAllByRole('heading', { name: 'Claude' })).toHaveLength(1);
});

test('what waited when it stopped to ask goes with the answer', async () => {
  const waits = message({ kind: 'said', text: 'In blue', waiting: '1' });
  await open('question', [you('Do it'), waits], { change: { decision: { question: 'Which?' } } });
  expect(thread().getByText('It goes with the next thing you send')).toBeTruthy();
});

test('reading above, what waits for an answer says so and leads to it', async () => {
  const decision = { id: 'r', kind: 'command' as const, code: 'npm test' };
  const { person } = await open('permission', FIXED, { change: { decision } });
  const card = screen.getByRole('region', { name: 'Pending decision' });
  const scroll = card.closest<HTMLElement>('[tabindex="-1"]:not(section)')!;
  Object.defineProperties(scroll, { scrollHeight: { value: 2000 }, clientHeight: { value: 500 } });
  fireEvent.scroll(scroll, { target: { scrollTop: 100 } });
  await person.click(screen.getByRole('button', { name: 'An answer waits for you' }));
  expect(scroll.scrollTop).toBeGreaterThanOrEqual(1500);
});

test('a command that failed says why under it, and gives the whole output', async () => {
  const result = 'expected 1 to be 2\nTests 1 failed | 86 passed';
  const { person } = await open('running', [
    you('Test it'),
    did('run', 'npm test', { error: true, result }),
  ]);
  expect(thread().getByText('Failed')).toBeTruthy();
  expect(thread().getByText('Tests 1 failed | 86 passed')).toBeTruthy();
  const output = thread()
    .getByText(/expected 1 to be 2/)
    .closest('details')!;
  expect(output.open).toBe(false);
  await person.click(output.querySelector('summary')!);
  expect(output.open).toBe(true);
});

test('what it read goes together, and opens to say which', async () => {
  const { person } = await open('running', [
    you('Look'),
    did('read', 'src/a.ts'),
    did('read', 'src/b.ts'),
    did('search', 'cart'),
    did('run', 'npm test', { live: true }),
  ]);
  const panel = whole();
  const [, group] = panel.querySelectorAll('summary');
  expect(group!.textContent).toBe('Read 2 files and searched once');
  await person.click(group!);
  expect(await thread().findByText('b.ts')).toBeTruthy();
});

test('a file it changed leads to its changes', async () => {
  const diff = (path: unknown) => [{ sign: '+', n: 1, text: `inside ${path as string}` }];
  const { person } = await open('running', [you('Do it'), did('edit', 'src/b.txt')], {
    list_changes: ['src/a.txt', 'src/b.txt'].map((path) => fileChange(path)),
    file_diff: (args: { path: string }) => diff(args.path),
  });
  await person.click(await thread().findByRole('button', { name: /^Edited.*b\.txt/ }));
  const file = beside().getByRole('region', { name: 'src/b.txt' });
  // The keyboard goes on from that file
  expect(file.contains(document.activeElement)).toBe(true);
  expect(await screen.findByText('inside src/b.txt')).toBeTruthy();
});

test('on its own, what changed starts in the first file', async () => {
  const { person } = await open('idle', [you('Do it'), did('edit', 'b.txt'), says('Done')], {
    list_changes: ['a.txt', 'b.txt'].map((path) => fileChange(path)),
    file_diff: ({ path }: { path: string }) => [{ sign: '+', n: 1, text: `inside ${path}` }],
    list_files: ['a.txt'],
  });
  const go = (name: string) => person.click(beside().getByRole('tab', { name }));
  const names = () => within(beside().getByRole('navigation', { name: 'Changed files' }));
  const read = () => names().getByRole('button', { current: true }).textContent;
  await openBeside(person, 'Changes', true);
  expect(read()).toMatch(/^a\.txt/);
  await person.click(names().getByRole('button', { name: /^b\.txt/ }));
  expect(read()).toMatch(/^b\.txt/);
  // Pressing the tab that is open moves nothing
  await go('Changes');
  expect(read()).toMatch(/^b\.txt/);
  await go('Files');
  await go('Changes');
  expect(read()).toMatch(/^a\.txt/);
});

test('a very long message is cut, and read whole when asked for', async () => {
  const long = Array.from({ length: 14 }, (_, i) => `line ${i}`).join('\n');
  const { person } = await open('idle', [you(long), says('Done'), you('Thanks'), says('Sure')]);
  await person.click(thread().getByRole('button', { name: 'See the whole message' }));
  expect(thread().getByRole('button', { name: 'See less', expanded: true })).toBeTruthy();
  expect(thread().getAllByRole('button', { name: /See / })).toHaveLength(1);
});

test('an answer and its code are copied as they were written', async () => {
  const code = 'const go = 1;\nstart();';
  const { person } = await open('idle', [
    you('How?'),
    says(`Like **this**:\n\n\`\`\`ts\n${code}\n\`\`\``),
  ]);
  await person.click(thread().getByRole('button', { name: 'Copy the code' }));
  expect(await navigator.clipboard.readText()).toBe(code);
  await person.click(thread().getByRole('button', { name: 'Copy' }));
  expect(await navigator.clipboard.readText()).toContain('Like **this**');
});

test('code in a language nobody knows is shown as it is', async () => {
  const block = (language: string) => `\`\`\`${language}\n<b>in ${language}</b>\n\`\`\``;
  await open('idle', [you('How?'), says(['constructor', 'klingon'].map(block).join('\n\n'))]);
  expect(thread().getByText('<b>in constructor</b>')).toBeTruthy();
  expect(thread().getByText('<b>in klingon</b>')).toBeTruthy();
});

test('from above, a button goes back to the end', async () => {
  const { person } = await open('idle', FIXED);
  expect(screen.queryByRole('button', { name: 'Go to the end' })).toBeNull();
  const scroll = screen.getByText('It is kept now.').closest<HTMLElement>('[tabindex="-1"]')!;
  Object.defineProperties(scroll, { scrollHeight: { value: 2000 }, clientHeight: { value: 500 } });
  fireEvent.scroll(scroll, { target: { scrollTop: 100 } });
  await person.click(screen.getByRole('button', { name: 'Go to the end' }));
  expect(scroll.scrollTop).toBeGreaterThanOrEqual(1500);
  // The button leaves, and the keyboard stays where it was reading
  expect(document.activeElement).toBe(scroll);
});

test('the header says where it is, what it is called and what it changed', async () => {
  const list_changes = [
    fileChange('a.ts', { added: 80, removed: 2 }),
    fileChange('b.ts', { added: 9 }),
  ];
  const { person } = await open('running', FIXED, { list_changes });
  const header = within(screen.getByRole('main').querySelector('header')!);
  expect(header.getByRole('heading', { name: /^A task in running/ })).toBeTruthy();
  // How it goes, who does it and with what are where its agent is, and in the box
  expect(header.queryByText(/In progress|Claude|Opus/)).toBeNull();
  const box = within(screen.getByRole('region', { name: 'Write to the agent' }));
  expect(box.getByRole('button', { name: /^Model: Opus/ })).toBeTruthy();
  await person.click(await header.findByRole('button', { name: 'Changes 2 +89 −2' }));
  expect(beside().getByRole('tab', { name: 'Changes', selected: true })).toBeTruthy();
  await person.click(header.getByRole('button', { name: 'Project: shop' }));
  expect(await screen.findByRole('main', { name: 'shop' })).toBeTruthy();
});

test('what it is on now is by its icon, and goes to the box once it is done', async () => {
  const test = did('run', 'npm test export', { live: true });
  const { rust } = await open('running', [you('Do it'), did('edit', 'a.ts'), test]);
  const steps = () => whole().querySelector('details')!.textContent;
  expect(thread().getAllByText('npm test export')).toHaveLength(1);
  expect(steps()).not.toContain('npm test');
  rust.answer('conversation', [
    you('Do it'),
    did('edit', 'a.ts', { lines: { added: 46, removed: 0 } }),
    did('run', 'npm test export', { took: 112_400, result: '6 passed' }),
    did('run', 'ls', { took: 300 }),
  ]);
  await rust.tell('conversation', 'one');
  expect(await thread().findByText('Thinking…')).toBeTruthy();
  expect(steps()).toContain('npm test export6 passed1 min 52 s');
  // What added nothing, or took nothing, is not said
  expect(steps()).toContain('a.ts+46');
  expect(steps()).not.toContain('−');
  expect(steps()).not.toContain('0 s');
});

test('what is not here of a long output is said', async () => {
  const { person } = await open('running', [
    you('Test it'),
    did('run', 'npm test', { result: '6 passed', left_out: 214 }),
    did('run', 'npm run build', { result: 'first', is_cut: true }),
  ]);
  const output = async (name: string) => {
    const summary = thread().getByText(name, { selector: 'summary summary *, details details *' });
    await person.click(summary.closest('summary')!);
    return summary.closest('details')!.textContent;
  };
  expect(await output('npm test')).toContain('There were 214 more lines before');
  expect(await output('npm run build')).toContain('It was too long, and only its start is here.');
});

test('the images of the person are seen, also those that nobody has read yet', async () => {
  const kept_in = 'a-turn';
  const { rust } = await open(
    'running',
    [
      { ...you('As here', 2), kept_in },
      message({ kind: 'said', text: 'And here', images: 1, kept_in, waiting: '1' }),
    ],
    {
      pictures: ({ waiting }: { waiting: string | null }) =>
        waiting ? [] : ['AA', 'BB'].map((data) => ({ mime: 'image/png', data })),
    },
  );
  const seen = await thread().findAllByRole<HTMLImageElement>('img');
  expect(seen.map((img) => img.src)).toEqual(['AA', 'BB'].map((x) => `data:image/png;base64,${x}`));
  // They are gone: at least it is said that there was one
  expect(await thread().findByText('1 image attached')).toBeTruthy();
  expect(rust.asked('pictures')).toEqual([
    { turn: 'a-turn', waiting: null },
    { turn: 'a-turn', waiting: '1' },
  ]);
});

test('a conversation is told apart without seeing it', async () => {
  await open('idle', FIXED);
  const headings = thread()
    .getAllByRole('heading')
    .map((h) => h.textContent);
  expect(headings).toEqual(['You', 'Claude']);
  expect(work()).toBeTruthy();
});

test('where two changes met is one more step of its work, and its answer is one', async () => {
  const { person } = await open('idle', [
    you('Add dates'),
    did('edit', 'src/cart.ts'),
    says('Dates are there'),
    message({ kind: 'clash', text: 'src/cart.ts\nsrc/a/header.ts' }),
    did('edit', 'src/cart.ts'),
    says('Dates are there, with the new prices'),
  ]);
  const answer = await thread().findByText('Dates are there, with the new prices');
  expect(answer.closest('details')).toBeNull();
  await person.click(whole().querySelector('summary')!);
  const line = 'Another change touched the same part of cart.ts and header.ts';
  const box = (await thread().findByText(line)).closest('details')!;
  expect(box.contains(thread().getByText('Dates are there'))).toBe(true);
});
