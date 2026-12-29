import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { DiffLine, FileChange, PlacedComment, Prompt, TaskReview } from '@lacrax/lib/api';
import {
  agent,
  failure,
  fileChange,
  message,
  permission,
  settings,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock, stopClock } from '@lacrax/test/clock';
import { beside, box, chat, dialog, inMain, open, openBeside } from '@lacrax/test/window';

moveClock();

const PRICE = 'src/cart/price.ts';
const line = (sign: DiffLine['sign'], n: number | null, was: number | null, text = '') => ({
  sign,
  n,
  was,
  text,
});
// A line that is gone, two that came, and twenty that are the same
const DIFF = [
  line('@', null, null),
  line('-', null, 1, 'old_price'),
  line('+', 1, null, 'price'),
  line('+', 2, null, 'tax'),
  ...Array.from({ length: 20 }, (_, i) => line(' ', i + 3, i + 2, `same_${i + 3}`)),
];
const FILES = [fileChange(PRICE, { added: 2, removed: 1 }), fileChange('src/list.ts')];

const placed = (change: Partial<PlacedComment> = {}, words = 'Say why'): PlacedComment => ({
  comment: { id: words, path: PRICE, line: 1, code: 'price', version: 'v', words },
  delivery: 'unsent',
  sent_at: 0,
  now: 1,
  is_changed: false,
  ...change,
});
const review = (change: Partial<TaskReview> = {}): TaskReview => ({
  seen: [],
  comments: [],
  ...change,
});

async function openChanges(answers: Record<string, unknown> = {}, own = task('review')) {
  const all = await open({
    load_state: state([{ ...own, files: 2, agent: 'mara' }], { agents: [agent()] }),
    list_changes: FILES,
    file_diff: DIFF,
    ...answers,
  });
  await openBeside(all.person, 'Changes', true);
  await screen.findByRole('region', { name: 'All the changes' });
  return all;
}
const file = (path = PRICE) => within(screen.getByRole('region', { name: path }));
const code = (path = PRICE) => file(path).findByRole('region', { name: `Changes in ${path}` });
const texts = (inside: HTMLElement) => [...inside.querySelectorAll('span:last-child')];
const listed = () =>
  within(screen.getByRole('navigation', { name: 'Changed files' })).getAllByRole('button');
const seenBox = (path = PRICE) => file(path).getByRole<HTMLInputElement>('checkbox');

test('all the files are one after another, and what did not change is folded', async () => {
  const { rust, person } = await openChanges();
  expect(listed().map((x) => x.textContent)).toEqual(['price.ts+2 −1', 'list.ts+1']);
  const lines = await code();
  await code('src/list.ts');
  expect(rust.asked('file_diff').map((x) => x.path)).toEqual([PRICE, 'src/list.ts']);
  expect(within(lines).getByText('old_price')).toBeTruthy();
  expect(within(lines).getByText('same_5')).toBeTruthy();
  expect(within(lines).queryByText('same_6')).toBeNull();
  await person.click(within(lines).getByRole('button', { name: 'See 17 more lines' }));
  expect(within(lines).getByText('same_22')).toBeTruthy();
  // The button that was pressed is gone, and the keyboard goes on from where it was
  expect(document.activeElement).toBe(lines);
});

test('in two columns, what was is next to what is, and it stays chosen', async () => {
  const { rust, person } = await openChanges({
    list_changes: [FILES[0], fileChange('new.ts', { state: 'new' })],
  });
  await person.click(screen.getByRole('radio', { name: 'Two columns' }));
  expect(rust.asked('save_settings')).toMatchObject([{ settings: { two_columns: true } }]);
  rust.answer(
    'load_state',
    state([task('review')], { settings: { ...settings, two_columns: true } }),
  );
  await rust.tell('tasks');
  const pair = await waitFor(() => {
    const before = file().getByText('old_price').closest('div')!;
    expect(before.nextElementSibling?.textContent).toContain('price');
    return before.parentElement!;
  });
  expect(pair.children).toHaveLength(2);
  // One that was not there has nothing to put on the left
  const alone = within(await code('new.ts'))
    .getByText('price')
    .closest('div')!;
  expect(alone.nextElementSibling?.textContent).not.toContain('old_price');
});

test('a file that was seen folds and is counted, until it changes', async () => {
  const { rust, person } = await openChanges();
  await code();
  expect(screen.getByText('0 of 2')).toBeTruthy();
  let answer = () => {};
  rust.answer('see_file', () => new Promise<void>((done) => (answer = done)));
  await person.click(seenBox());
  // At once, before Rust says it
  expect(seenBox().checked).toBe(true);
  expect(file().queryByRole('region')).toBeNull();
  expect(screen.getByText('1 of 2')).toBeTruthy();
  expect(rust.asked('see_file')).toEqual([
    { task: 'review', path: PRICE, version: FILES[0]!.version, on: true },
  ]);
  const seen = [{ path: PRICE, version: FILES[0]!.version }];
  rust.answer('task_review', review({ seen }));
  answer();
  await waitFor(() => expect(rust.asked('task_review').length).toBeGreaterThan(1));
  // It can be looked at again, and it is still seen
  await person.click(file().getByRole('button', { expanded: false }));
  expect(await code()).toBeTruthy();
  expect(seenBox().checked).toBe(true);

  rust.answer('list_changes', [{ ...FILES[0]!, version: 'another' }, FILES[1]]);
  await rust.tell('checks', 'review');
  expect(await file().findByText('Changed since you saw it')).toBeTruthy();
  expect(seenBox().checked).toBe(false);
  expect(screen.getByText('0 of 2')).toBeTruthy();
});

test('what cannot be compared line by line is told in words', async () => {
  const odd: FileChange[] = [
    fileChange('empty.png', { added: 0, is_binary: true }),
    fileChange('data.bin', { added: 0, is_binary: true }),
    fileChange('package-lock.json', { added: 4812, removed: 310 }),
    fileChange('old.ts', { added: 0, removed: 64, state: 'gone', version: '' }),
  ];
  const { rust, person } = await openChanges({ list_changes: odd });
  expect(file('empty.png').getByText(/It is an image/)).toBeTruthy();
  expect(file('data.bin').getByText(/It is not text/)).toBeTruthy();
  await person.click(file('empty.png').getByRole('button', { name: 'Open in VS Code' }));
  expect(rust.asked('open_editor')).toEqual([{ task: 'review' }]);
  expect(rust.asked('file_diff')).toEqual([]);
  expect(file('package-lock.json').getByText(/It is very long/)).toBeTruthy();
  await person.click(file('package-lock.json').getByRole('button', { name: 'Show it anyway' }));
  expect(await code('package-lock.json')).toBeTruthy();
  expect(file('old.ts').getByText('Mara deleted this file.')).toBeTruthy();
  await person.click(file('old.ts').getByRole('button', { name: 'See what it said' }));
  expect(await code('old.ts')).toBeTruthy();
});

test('a line is commented where it is, and it is kept if it could not be saved', async () => {
  const { rust, person } = await openChanges({ add_comment: failure('line_gone') });
  const lines = within(await code());
  // What was removed is not there to say anything of
  expect(
    lines.getAllByRole('button', { name: /^Comment on/ })[0]!.getAttribute('aria-label'),
  ).toMatch(/line 1$/);
  await person.click(lines.getByRole('button', { name: 'Comment on line 2' }));
  const words = lines.getByRole<HTMLTextAreaElement>('textbox', { name: 'Comment for Mara' });
  expect(document.activeElement).toBe(words);
  await person.type(words, 'Only here{Enter}');
  expect(await screen.findByText(/That line has just changed/)).toBeTruthy();
  expect(lines.getByRole<HTMLTextAreaElement>('textbox').value).toBe('Only here');

  // Written halfway, it is there again on coming back
  await person.click(beside().getByRole('button', { name: 'Close' }));
  await openBeside(person, 'Changes', true);
  const again = within(await code());
  expect(again.getByRole<HTMLTextAreaElement>('textbox').value).toBe('Only here');
  rust.answer('add_comment', null);
  rust.answer('task_review', review({ comments: [placed({ now: 2 }, 'Only here')] }));
  await person.click(again.getByRole('button', { name: 'Save' }));
  const said = await again.findByRole('article');
  expect(rust.asked('add_comment').at(-1)).toEqual({
    task: 'review',
    path: PRICE,
    line: 2,
    code: 'tax',
    words: 'Only here',
  });
  expect(said.previousElementSibling?.textContent).toContain('tax');
  expect(within(said).getByText('Not sent')).toBeTruthy();
  expect(again.queryByRole('textbox')).toBeNull();
  expect(listed()[0]!.textContent).toContain('1');
});

test('with the keyboard, the arrows go from line to line', async () => {
  const { person } = await openChanges();
  const lines = await code();
  lines.focus();
  await person.keyboard('{ArrowDown}{ArrowDown}');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Comment on line 2');
  await person.keyboard('{ArrowUp}{Enter}');
  const words = within(lines).getByRole('textbox');
  expect(document.activeElement).toBe(words);
  // Writing, the arrows are of the text
  await person.keyboard('a{ArrowDown}{Escape}');
  expect(within(lines).queryByRole('textbox')).toBeNull();
  expect(document.activeElement).toBe(lines);
});

test('the comments go in the box of always, alone or with something else', async () => {
  const comments = [placed(), placed({ now: 2 }, 'And here')];
  const { rust, person } = await openChanges({ task_review: review({ comments }) });
  expect(await inMain().findByText('2 comments')).toBeTruthy();
  const own = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Your message' });
  expect(own.placeholder).toBe('Add something else, or send only the comments');
  rust.answer('task_review', review());
  await person.click(inMain().getByRole('button', { name: 'Send' }));
  const sent = rust.asked('send_message')[0]!.prompt as Prompt;
  expect([sent.text, sent.comments]).toEqual(['', ['Say why', 'And here']]);
  await waitFor(() => expect(inMain().queryByText('2 comments')).toBeNull());
  expect(inMain().getByRole<HTMLButtonElement>('button', { name: 'Send' }).disabled).toBe(true);
});

test('a denial takes only words, and the comments wait for the next message', async () => {
  const { rust, person } = await openChanges(
    { task_review: review({ comments: [placed()] }) },
    permission(),
  );
  await inMain().findByText('1 comment');
  const send = inMain().getByRole<HTMLButtonElement>('button', { name: 'Deny and send' });
  expect(send.disabled).toBe(true);
  await person.type(screen.getByRole('textbox', { name: 'Your message' }), 'Not that');
  await person.click(send);
  expect(rust.asked('answer_permission')).toMatchObject([{ allow: false, message: 'Not that' }]);
  expect(rust.asked('send_message')).toEqual([]);
  expect(inMain().getByText('1 comment')).toBeTruthy();
});

test('what was said is changed or taken away, and several are not lost with one press', async () => {
  const comments = [placed(), placed({ now: 2 }, 'And here')];
  const { rust, person } = await openChanges({ task_review: review({ comments }) });
  const [first] = await file().findAllByRole('article');
  await person.click(within(first!).getByRole('button', { name: 'Edit' }));
  const words = file().getByRole<HTMLTextAreaElement>('textbox');
  expect(words.value).toBe('Say why');
  await person.clear(words);
  await person.type(words, 'Say it better');
  await person.click(file().getByRole('button', { name: 'Save' }));
  await waitFor(() =>
    expect(rust.asked('rewrite_comment')).toEqual([
      { task: 'review', comment: 'Say why', words: 'Say it better' },
    ]),
  );
  await person.click(file().getAllByRole('button', { name: 'Remove' })[1]!);
  expect(rust.asked('forget_comments')).toEqual([{ task: 'review', comments: ['And here'] }]);

  await person.click(inMain().getByRole('button', { name: 'Remove the comments' }));
  await person.click(dialog('Remove the 2 comments?').getByRole('button', { name: 'Remove them' }));
  expect(rust.asked('forget_comments')[1]!.comments).toEqual(['Say why', 'And here']);
});

test('after the answer, each comment says what became of its line', async () => {
  const sent_at = new Date().setHours(15, 36, 0, 0);
  const sent = { delivery: 'sent', sent_at } as const;
  const comments = [
    placed({ ...sent, now: null, is_changed: true }, 'Not this'),
    placed({ ...sent, now: 2, is_changed: true }, 'Only with dates'),
    placed({ ...sent, now: 20 }, 'The same'),
    placed({ delivery: 'waiting', now: 1 }, 'Later'),
  ];
  await openChanges({ task_review: review({ comments }) });
  const all = await file().findAllByRole('article');
  // The one without a line, at the top
  expect(all[0]!.textContent).toContain('It was about line 1, which Mara has removed: price');
  expect(all[1]!.textContent).toContain('It reads it when it finishes');
  expect(all[2]!.textContent).toContain('Mara changed this line afterwards.');
  expect(all[2]!.textContent).toMatch(/Sent, .*36/);
  // What is folded opens around what was said in it
  expect(all[3]!.previousElementSibling?.textContent).toContain('same_20');
  expect(file().queryByText('same_10')).toBeNull();
  expect(file().queryByRole('button', { name: 'Edit' })).toBeNull();
  expect(inMain().queryByText(/comments$/)).toBeNull();
});

test('a comment is in sight also when its file is not read line by line', async () => {
  const gone = [fileChange(PRICE, { added: 0, removed: 9, state: 'gone', version: '' })];
  const comments = [placed({ now: null, is_changed: true })];
  const { rust, person } = await openChanges({
    list_changes: gone,
    task_review: review({ comments }),
  });
  expect(file().getByText('Mara deleted this file.')).toBeTruthy();
  const said = within(await file().findByRole('article'));
  expect(said.getByText('Say why')).toBeTruthy();
  await person.click(said.getByRole('button', { name: 'Remove' }));
  expect(rust.asked('forget_comments')).toHaveLength(1);
  // Asking for what it said, it is there only once
  await person.click(file().getByRole('button', { name: 'See what it said' }));
  await code();
  expect(file().getAllByRole('article')).toHaveLength(1);
});

test('comments alone do not answer a question that has just come', async () => {
  const working = task('running', { id: 'review' });
  const { rust, person } = await openChanges(
    { task_review: review({ comments: [placed()] }) },
    working,
  );
  await inMain().findByText('1 comment');
  const { pass } = stopClock();
  const decision = { question: 'Which one?', options: ['A', 'B'] };
  rust.answer('load_state', state([task('question', { id: 'review', since: 5, decision })]));
  await rust.tell('tasks');
  await screen.findByText('An answer waits for you');
  fireEvent.click(inMain().getByRole('button', { name: 'Send' }));
  expect(rust.asked('send_message')).toEqual([]);
  // Having read it, it is up to them
  pass(1000);
  await person.click(inMain().getByRole('button', { name: 'Send' }));
  expect(rust.asked('send_message')).toHaveLength(1);
});

test('what ended is decided on with the changes of now, never with those of before', async () => {
  const { rust, person } = await openChanges({}, task('running', { id: 'review' }));
  await person.click(beside().getByRole('button', { name: 'Back to the chat' }));
  let answer: (files: FileChange[]) => void = () => {};
  rust.answer('list_changes', () => new Promise((done) => (answer = done)));
  rust.answer('load_state', state([task('review', { since: 5, files: 1 })]));
  await rust.tell('tasks');
  const card = within(await screen.findByRole('region', { name: 'Pending decision' }));
  expect(card.queryByRole('button', { name: PRICE })).toBeNull();
  answer([fileChange('src/last.ts')]);
  expect(await card.findByRole('button', { name: 'src/last.ts' })).toBeTruthy();
});

test('one that was not sent is in sight also when its file has no changes any more', async () => {
  await openChanges({ list_changes: [], task_review: review({ comments: [placed()] }) });
  expect(await inMain().findByText('has no changes any more.')).toBeTruthy();
  expect(inMain().queryByText('0 of 0')).toBeNull();
  expect(inMain().getByText('Say why')).toBeTruthy();
});

test('in the conversation, a comment leads to its file while it can be seen', async () => {
  const comments = [placed().comment, { ...placed().comment, id: 'b', path: 'gone.ts' }];
  const conversation = [
    message({ kind: 'user', comments }),
    message({ text: 'Done' }),
    message({ kind: 'said', comments, waiting: '1', goes_next: true }),
  ];
  const { person } = await open({
    load_state: state([task('running')]),
    list_changes: FILES,
    file_diff: DIFF,
    conversation,
  });
  const thread = chat();
  expect(await thread.findAllByText('2 comments on the changes')).toHaveLength(2);
  expect(thread.getByText('It reads it when it finishes')).toBeTruthy();
  expect(thread.queryByRole('button', { name: /^gone\.ts/ })).toBeNull();
  // Also of the one that nobody has read yet
  const links = thread.getAllByRole('button', { name: `${PRICE}, line 1` });
  expect(links).toHaveLength(2);
  await person.click(links[1]!);
  expect(beside().getByRole('tab', { name: 'Changes', selected: true })).toBeTruthy();
  expect(await code()).toBeTruthy();
});

test('while its agent ends, what is being read stays', async () => {
  const { rust } = await openChanges({}, task('running', { id: 'review' }));
  const lines = await code();
  rust.answer('list_changes', () => new Promise(() => {}));
  rust.answer('load_state', state([task('review', { since: 5 })]));
  await rust.tell('tasks');
  expect(await screen.findByText('It finished. Say if it is good')).toBeTruthy();
  expect(lines.isConnected && box()).toBeTruthy();
  fireEvent.scroll(lines.closest('section')!.parentElement!);
  expect(texts(lines).length).toBeGreaterThan(3);
});
