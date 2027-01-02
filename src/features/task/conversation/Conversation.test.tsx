import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { App } from '@lacrax/app/App';
import type { Message, Status, Task } from '@lacrax/lib/api';
import { backend, fileChange, goToTasks, message, state, task } from '@lacrax/test/backend';
import { beside, details, openBeside } from '@lacrax/test/window';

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
// What is told of what it did: in one line above its words, or beside Copy if it only looked
const opens = (name: RegExp | string) => thread().findByRole('button', { name, expanded: false });
const live = () => opens('What it has done');

const FIXED = [
  you('The filter is lost'),
  says('Let me look'),
  did('read', 'src/list.ts'),
  did('edit', 'src/pages.ts'),
  did('run', 'npm test', { chore: 'test', result: 'Files 3\n  Tests  87 passed (87)' }),
  says('It is kept now.'),
];

test('the work of a turn that ended is one line, with what is different now', async () => {
  const { person } = await open('idle', FIXED);
  expect(thread().getByText('It is kept now.')).toBeTruthy();
  expect(thread().queryByText('Let me look')).toBeNull();
  // Nobody's name is over it: who answers is in the box
  expect(thread().getByText('Claude').tagName).toBe('H2');
  await person.click(await opens('Edited pages.ts and ran the tests'));
  // Each step with its words, its letters beside, and how it ended without opening it
  expect(thread().getByText('Let me look')).toBeTruthy();
  const row = thread().getByText('Ran the tests').closest('summary')!;
  expect(row.textContent).toBe('Ran the testsnpm testTests 87 passed (87)');
  expect(thread().getByText('Read list.ts')).toBeTruthy();
});

test('of what it only looked at nothing is told, but how many steps it took', async () => {
  const { person } = await open('idle', [
    you('What time is it?'),
    did('run', 'Get-Date', { looks: true, about: 'Show the date and the hour', result: '17:49' }),
    says('It is 5:49.'),
  ]);
  const panel = whole();
  expect(panel.textContent).not.toMatch(/Get-Date|hour/);
  await person.click(await opens('1 step'));
  expect(thread().getByText('Show the date and the hour')).toBeTruthy();
  expect(thread().getByText('Get-Date')).toBeTruthy();
});

test('while it works it is one line that changes in its place, and what it did is in it', async () => {
  const { rust, person } = await open('running', [you('Fix it')]);
  expect(thread().getByText('Thinking…')).toBeTruthy();
  // With nothing done there is nothing to open
  expect(thread().queryByRole('button', { name: 'What it has done' })).toBeNull();
  const now = did('run', 'npm test', { chore: 'test', live: true });
  rust.answer('conversation', [...FIXED.slice(0, 4), now]);
  await rust.tell('conversation', 'one');
  expect((await thread().findByText(/^Runs the tests/)).textContent).toBe('Runs the tests…');
  // The last thing it said stays there, and the rest is inside
  expect(thread().getByText('Let me look')).toBeTruthy();
  expect(thread().queryByText('Edited pages.ts')).toBeNull();
  await person.click(await live());
  expect(thread().getByText('Edited pages.ts')).toBeTruthy();
  // Open, it stays so when it goes on and when it ends
  rust.answer('conversation', FIXED);
  await rust.tell('conversation', 'one');
  expect(await thread().findByText('Writing…')).toBeTruthy();
  expect(thread().getByText('Ran the tests')).toBeTruthy();
  rust.answer('load_state', state([task('idle', { id: 'one' })]));
  await rust.tell('tasks');
  const name = 'Edited pages.ts and ran the tests';
  expect(await thread().findByRole('button', { name, expanded: true })).toBeTruthy();
  expect(thread().queryByText('Writing…')).toBeNull();
  expect(thread().getByText('Edited pages.ts')).toBeTruthy();
});

test('how long it takes is said once somebody is waiting for it', async () => {
  const since = Date.now() - 3000;
  const { rust } = await open('running', [you('Fix it')], { change: { since } });
  expect(thread().queryByText(/^\d+ s$/)).toBeNull();
  rust.answer('load_state', state([task('running', { id: 'one', since: since - 20_000 })]));
  await rust.tell('tasks');
  expect(await thread().findByText(/^2\d s$/)).toBeTruthy();
});

test('what it asks for is only in its card, with what it already did above', async () => {
  const push = did('run', 'git push origin main', { chore: 'push', live: true });
  const decision = {
    id: 'r',
    kind: 'command' as const,
    code: 'git push origin main',
  };
  const look = did('run', 'git status', { looks: true });
  const { rust } = await open('permission', [you('Upload it'), look, push], {
    change: { decision, wants: 'push' },
  });
  expect(screen.getByText('Claude wants to upload to GitHub')).toBeTruthy();
  expect(thread().getAllByText(/git push/)).toHaveLength(1);
  // It only looked: nothing is different yet
  expect(thread().queryByRole('button', { expanded: false })).toBeNull();
  const commit = did('run', 'git commit -m One', { chore: 'commit' });
  rust.answer('conversation', [you('Upload it'), look, commit, push]);
  await rust.tell('conversation', 'one');
  expect(await opens('Made a commit')).toBeTruthy();
});

test('what was denied is told with the words of the person', async () => {
  const denied = (change: Partial<Message>) =>
    did('run', 'rm all', { denied: 'person', error: true, ...change });
  const { person } = await open('idle', [
    you('Clean it'),
    denied({ result: 'Leave the backups alone' }),
    denied({ denied: 'time' }),
    says('I left them'),
  ]);
  // It is told without opening it
  expect(thread().getByText('You denied 2')).toBeTruthy();
  await person.click(await opens(/^Asked rm all/));
  // By the person, or because nobody answered
  expect(thread().getByText('You denied')).toBeTruthy();
  expect(thread().getByText('Denied')).toBeTruthy();
  expect(thread().getByText('Leave the backups alone')).toBeTruthy();
  expect(thread().getByText('Nobody answered in time, so it was denied.')).toBeTruthy();
});

test('several files denied at once are told with one answer', async () => {
  const denied = { denied: 'person', error: true, result: 'Only the first one' } as const;
  const files = ['a.ts', 'b.ts'].map((name) => did('edit', name, denied));
  const { person } = await open('running', [you('Change them'), ...files], {
    change: { ai: 'codex' },
  });
  await person.click(await live());
  expect(thread().getAllByText('You denied')).toHaveLength(2);
  expect(thread().getAllByText('Only the first one')).toHaveLength(1);
});

test('what the person let through is told as theirs, once it ran', async () => {
  const allowed = did('run', 'npm run migrate', { allowed: true, result: 'Done' });
  const { rust, person } = await open('running', [you('Do it'), { ...allowed, live: true }]);
  expect(thread().queryByText('You allowed')).toBeNull();
  rust.answer('conversation', [you('Do it'), allowed, did('run', 'npm run build')]);
  await rust.tell('conversation', 'one');
  await person.click(await live());
  const row = (words: string) => thread().getByText(words).closest('summary')!;
  expect(row('You allowed').textContent).toContain('npm run migrate');
  // What nobody was asked for is told as always
  expect(row('Ran').textContent).toContain('npm run build');
});

test('what the agent read halfway is one more step, and what it has not read is apart', async () => {
  const said = (text: string, change: Partial<Message> = {}) =>
    message({ kind: 'said', text, ...change });
  const file = { name: 'a.pdf', path: '', is_folder: false };
  const { person } = await open('running', [
    you('Do it'),
    did('edit', 'a.ts'),
    said('In blue'),
    did('edit', 'b.ts'),
    said('In green', { waiting: '1' }),
    said('As in here', { waiting: '2', attached: [file], goes_next: true }),
  ]);
  expect(thread().queryByText('In blue')).toBeNull();
  await person.click(await live());
  expect(thread().getByText('It read your message')).toBeTruthy();
  expect(thread().getByText('In blue')).toBeTruthy();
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
  await person.click(await live());
  expect(thread().getByText('Failed')).toBeTruthy();
  expect(thread().getByText('Tests 1 failed | 86 passed')).toBeTruthy();
  const output = thread()
    .getByText(/expected 1 to be 2/)
    .closest('details')!;
  expect(output.open).toBe(false);
  await person.click(output.querySelector('summary')!);
  expect(output.open).toBe(true);
});

test('a file it changed leads to its changes', async () => {
  const diff = (path: unknown) => [{ sign: '+', n: 1, text: `inside ${path as string}` }];
  const { person } = await open('running', [you('Do it'), did('edit', 'src/b.txt')], {
    list_changes: ['src/a.txt', 'src/b.txt'].map((path) => fileChange(path)),
    file_diff: (args: { path: string }) => diff(args.path),
  });
  await person.click(await live());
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
  await person.click(await header.findByRole('button', { name: 'Details +89 −2' }));
  expect(details().getByRole('button', { name: /^a\.ts/ })).toBeTruthy();
  await person.click(header.getByRole('button', { name: 'Project: shop' }));
  expect(await screen.findByRole('main', { name: 'shop' })).toBeTruthy();
});

test('what it is on now is in its line, and goes inside once it is done', async () => {
  const test = did('run', 'npm run export', { live: true });
  const { rust, person } = await open('running', [you('Do it'), did('edit', 'a.ts'), test]);
  await person.click(await live());
  // Once, and with its letters, since nobody has words for it
  expect(thread().getAllByText('npm run export')).toHaveLength(1);
  rust.answer('conversation', [
    you('Do it'),
    did('edit', 'a.ts', { lines: { added: 46, removed: 0 } }),
    did('run', 'npm run export', { took: 112_400, result: '6 passed' }),
    did('run', 'make', { took: 300 }),
  ]);
  await rust.tell('conversation', 'one');
  expect(await thread().findByText('Thinking…')).toBeTruthy();
  const row = (letters: string) => thread().getByText(letters).closest('summary')!.textContent;
  expect(row('npm run export')).toBe('Rannpm run export6 passed1 min 52 s');
  // What added nothing, or took nothing, is not said
  expect(row('Edited a.ts')).toBe('Edited a.ts+46');
  expect(row('make')).toBe('Ranmake');
});

test('what is not here of a long output is said', async () => {
  const { person } = await open('running', [
    you('Test it'),
    did('run', 'npm test', { result: '6 passed', left_out: 214 }),
    did('run', 'npm run build', { result: 'first', is_cut: true }),
  ]);
  await person.click(await live());
  const output = async (name: string) => {
    const summary = thread().getByText(name);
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
  expect(answer).toBeTruthy();
  const line = 'Another change touched the same part of cart.ts and header.ts';
  expect(thread().queryByText(line)).toBeNull();
  await person.click(await opens('Edited cart.ts'));
  expect(thread().getByText(line)).toBeTruthy();
  expect(thread().getByText('Dates are there')).toBeTruthy();
});

test('with changes, it ends with what came of it, and its line does not say it twice', async () => {
  const list_changes = [fileChange('src/pages.ts', { added: 2 })];
  const { person } = await open('idle', FIXED, { list_changes });
  expect(await thread().findByText('pages.ts changed')).toBeTruthy();
  expect(thread().getByText('87 tests passed')).toBeTruthy();
  expect(thread().queryByText(/^Edited pages\.ts/)).toBeNull();
  await person.click(await opens(/^3 steps/));
  expect(thread().getByText('Let me look')).toBeTruthy();
  await person.click(thread().getByRole('button', { name: 'See the changes' }));
  await waitFor(() => expect(beside()).toBeTruthy());
});

test('while it is at work nothing is told as its result', async () => {
  const list_changes = [fileChange('src/pages.ts', { added: 2 })];
  await open('running', FIXED.slice(0, -1), { list_changes });
  expect(await thread().findByText('The filter is lost')).toBeTruthy();
  expect(thread().queryByRole('button', { name: 'See the changes' })).toBeNull();
});
