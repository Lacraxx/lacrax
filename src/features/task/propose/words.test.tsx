import { act, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { Message } from '@lacrax/lib/api';
import { claude, failure, limits, message, pullCheck, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { box, choose, done, inMain, open } from '@lacrax/test/window';

moveClock();

const accounts = [claude()];
const placed = { check_merge: { fit: 'placed', into: 'develop', files: [] } };
const words = (change = {}) => ({ title: '', text: '', avoid: [], ...change });

// An answer that comes when the test says so.
function later<T>() {
  let give!: (value: T) => void;
  const answer = new Promise<T>((resolve) => (give = resolve));
  return { answer: () => answer, give: (value: T) => act(async () => give(value)) };
}

const field = () => inMain().findByRole<HTMLInputElement>('textbox', { name: 'Commit message' });
const button = (name: string) => inMain().getByRole<HTMLButtonElement>('button', { name });

test('after merging, an AI writes the message only when it is asked to, and it can be undone', async () => {
  const { rust, person } = await open({
    load_state: state([done({ id: 'message' })], { accounts }),
    ...placed,
    propose_words: words({ title: '[Fix]: Keep the dates' }),
  });
  const input = await field();
  expect(rust.asked('propose_words')).toEqual([]);
  expect(button('Copy').disabled).toBe(true);
  await person.type(input, 'My own');
  const ask = button('Propose the message');
  // In few words, and with which model: it spends a little of the plan.
  expect(ask.dataset.tip).toBe('Propose it with Haiku 4.5');
  await person.click(ask);
  await waitFor(() => expect(input.value).toBe('[Fix]: Keep the dates'));
  expect(rust.asked('propose_words')).toEqual([
    { task: 'message', what: 'commit', ai: 'claude', model: 'haiku', language: 'English' },
  ]);
  await person.click(button('Copy'));
  expect(await navigator.clipboard.readText()).toBe('[Fix]: Keep the dates');
  await person.click(button('Put back what there was'));
  expect(input.value).toBe('My own');
  expect(document.activeElement).toBe(button('Propose the message'));
  expect(inMain().queryByRole('button', { name: 'Put back what there was' })).toBeNull();
});

test('only what was merged and has no commit yet has a box for its message', async () => {
  await open({ load_state: state([done({ id: 'ready' })], { accounts }) });
  await inMain().findByRole('button', { name: 'Merge into develop' });
  expect(inMain().queryByRole('textbox', { name: 'Commit message' })).toBeNull();
});

test('it goes on while the person looks at something else, and waits there', async () => {
  const slow = later();
  const one = done({ id: 'elsewhere', title: 'One' });
  const { person } = await open({
    load_state: state([one, task('review', { title: 'Two' })], { accounts }),
    ...placed,
    propose_words: slow.answer,
  });
  await choose(person, 'One');
  await field();
  await person.click(button('Propose the message'));
  expect(inMain().getByText('Claude is writing it…')).toBeTruthy();
  await choose(person, 'Two');
  await slow.give(words({ title: 'Keep the dates' }));
  await choose(person, 'One');
  await waitFor(async () => expect((await field()).value).toBe('Keep the dates'));
  // Taken once: what the person corrects of it is not written over on coming back.
  await person.type(await field(), ' too');
  await choose(person, 'Two');
  await choose(person, 'One');
  expect((await field()).value).toBe('Keep the dates too');
});

test('pressed again it stops, and what it says later is of nobody', async () => {
  const slow = later();
  const { rust, person } = await open({
    load_state: state([done({ id: 'stopped-words' })], { accounts }),
    ...placed,
    propose_words: slow.answer,
  });
  const input = await field();
  await person.click(button('Propose the message'));
  await person.click(button('Stop'));
  expect(rust.asked('stop_words')).toEqual([{ task: 'stopped-words', what: 'commit' }]);
  await slow.give(words({ title: 'Too late' }));
  expect(input.value).toBe('');
  expect(button('Propose the message')).toBeTruthy();
});

test('if it fails it says so there, and what was written stays', async () => {
  const { person } = await open({
    load_state: state([done({ id: 'failed-words' })], { accounts }),
    ...placed,
    propose_words: failure('words_unclear'),
  });
  await person.type(await field(), 'My own');
  await person.click(button('Propose the message'));
  expect((await inMain().findByRole('alert')).textContent).toMatch(/could not be understood/);
  expect((await field()).value).toBe('My own');
});

test('with no plan left it cannot be pressed, and it says until when', async () => {
  const spent = [{ ...limits[0]!, used: 100 }];
  await open({
    load_state: state([done({ id: 'no-plan' })], { accounts: [claude({}, spent)] }),
    ...placed,
  });
  await field();
  expect(button('Propose the message').disabled).toBe(true);
  expect(inMain().getByText(/Claude has no plan left/)).toBeTruthy();
});

test('the title and the text of a PR change together, and come back together', async () => {
  const { rust, person } = await open({
    load_state: state([done({ id: 'pull-words', title: 'Fix the cart' })], { accounts }),
    pull_offer: { repo: 'ana/shop', is_behind: false },
    check_pull: pullCheck(),
    propose_words: words({ title: 'Keep the prices', text: 'They were lost.' }),
  });
  await person.click(await inMain().findByRole('button', { name: 'Create a PR' }));
  const dialog = within(await screen.findByRole('dialog', { name: 'Create a PR' }));
  const title = await dialog.findByRole<HTMLInputElement>('textbox', { name: 'Title' });
  const text = () => dialog.queryByRole<HTMLTextAreaElement>('textbox', { name: /^Description/ });
  const now = () => [title.value, text()?.value];
  expect(now()).toEqual(['Fix the cart', undefined]);
  await person.click(dialog.getByRole('button', { name: 'Propose the title and the description' }));
  await waitFor(() => expect(now()).toEqual(['Keep the prices', 'They were lost.']));
  expect(dialog.getByRole('textbox', { name: 'Description, proposed by Claude' })).toBeTruthy();
  expect(rust.asked('publish_task')).toEqual([]);
  await person.click(dialog.getByRole('button', { name: 'Put back what there was' }));
  expect(now()).toEqual(['Fix the cart', undefined]);
});

const you = (text: string) => message({ kind: 'user', text, turn: text });
const ran = (text: string, change: Partial<Message> = {}) =>
  message({ kind: 'action', verb: 'run', text, ...change });
const back = (id: string, messages: Message[]) =>
  message({ kind: 'aside', aside: { id, at: Date.now(), files: 1, messages } });
const QUESTION = /^Anything of the attempt before/;

test('after going back, what is chosen to avoid is written in the message', async () => {
  const kv = { did: 'install idb-keyval', without: 'without installing idb-keyval' };
  const wait = { did: 'make the table wait', without: 'without making the table wait' };
  const { rust, person } = await open({
    load_state: state([task('review', { id: 'avoid' })], { accounts }),
    conversation: [you('Keep them'), back('a1', [you('Another day'), ran('npm i idb-keyval')])],
    propose_words: words({ avoid: [kv, wait] }),
  });
  expect(await inMain().findByText(QUESTION)).toBeTruthy();
  await person.type(box(), 'Another day');
  await person.click(button('Propose what to avoid'));
  const first = await inMain().findByRole('button', { name: 'install idb-keyval' });
  // What was pressed went away, and the keyboard goes on from what came.
  await waitFor(() => expect(document.activeElement).toBe(first));
  await person.click(first);
  await person.click(button('make the table wait'));
  expect(box().value).toBe(
    'Another day, without installing idb-keyval, without making the table wait',
  );
  expect(first.getAttribute('aria-pressed')).toBe('true');
  await person.click(first);
  expect(box().value).toBe('Another day, without making the table wait');
  // It only writes there: sending it is of the person.
  expect(rust.asked('send_message')).toEqual([]);
});

test('what one attempt did is not offered for the next one', async () => {
  const slow = later();
  const load_state = state([task('review', { id: 'two-attempts' })], { accounts });
  const { rust, person } = await open({
    load_state,
    conversation: [back('t1', [ran('npm i idb-keyval')])],
    propose_words: slow.answer,
  });
  await person.click(await inMain().findByRole('button', { name: 'Propose what to avoid' }));
  rust.answer('conversation', [back('t2', [ran('npm run migrate')])]);
  await rust.tell('conversation', 'two-attempts');
  await waitFor(() => expect(button('Propose what to avoid')).toBeTruthy());
  await slow.give(words({ avoid: [{ did: 'add kv', without: 'without adding kv' }] }));
  expect(inMain().queryByRole('button', { name: 'add kv' })).toBeNull();
  expect(inMain().getByText(QUESTION)).toBeTruthy();
});

test('whoever goes on writing meanwhile is not taken out of the box', async () => {
  const slow = later();
  const { person } = await open({
    load_state: state([task('review', { id: 'writing' })], { accounts }),
    conversation: [back('w1', [ran('npm i idb-keyval')])],
    propose_words: slow.answer,
  });
  await person.click(await inMain().findByRole('button', { name: 'Propose what to avoid' }));
  await person.click(box());
  await slow.give(words({ avoid: [{ did: 'add kv', without: 'without adding kv' }] }));
  expect(await inMain().findByRole('button', { name: 'add kv' })).toBeTruthy();
  expect(document.activeElement).toBe(box());
});

test.each([
  ['with something asked for since', [back('b1', [ran('npm test')]), you('In blue')]],
  ['if it had done nothing', [you('Keep them'), back('b2', [you('Another day')])]],
  ['if all it asked for was denied', [back('b3', [ran('rm all', { denied: 'person' })])]],
])('nothing is offered to avoid %s', async (_, conversation) => {
  await open({
    load_state: state([task('review', { id: 'not-avoid' })], { accounts }),
    conversation,
  });
  await waitFor(() => expect(screen.queryByText('Loading the conversation…')).toBeNull());
  expect(inMain().queryByText(QUESTION)).toBeNull();
});
