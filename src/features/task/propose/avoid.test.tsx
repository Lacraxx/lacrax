import { act, cleanup, screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { Message } from '@lacrax/lib/api';
import { claude, failure, limits, message, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { box, choose, inMain, open } from '@lacrax/test/window';

moveClock();

const accounts = [claude()];

// An answer that comes when the test says so.
function later<T>() {
  let give!: (value: T) => void;
  const answer = new Promise<T>((resolve) => (give = resolve));
  return { answer: () => answer, give: (value: T) => act(async () => give(value)) };
}

const button = (name: string) => inMain().getByRole<HTMLButtonElement>('button', { name });
const ASK = 'Propose what to avoid';
const KV = { did: 'add kv', without: 'without adding kv' };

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
    load_state: state([task('idle', { id: 'avoid' })], { accounts }),
    conversation: [you('Keep them'), back('a1', [you('Another day'), ran('npm i idb-keyval')])],
    propose_to_avoid: [kv, wait],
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
  const load_state = state([task('idle', { id: 'two-attempts' })], { accounts });
  const { rust, person } = await open({
    load_state,
    conversation: [back('t1', [ran('npm i idb-keyval')])],
    propose_to_avoid: slow.answer,
  });
  await person.click(await inMain().findByRole('button', { name: 'Propose what to avoid' }));
  rust.answer('conversation', [back('t2', [ran('npm run migrate')])]);
  await rust.tell('conversation', 'two-attempts');
  await waitFor(() => expect(button('Propose what to avoid')).toBeTruthy());
  await slow.give([KV]);
  expect(inMain().queryByRole('button', { name: 'add kv' })).toBeNull();
  expect(inMain().getByText(QUESTION)).toBeTruthy();
});

test('whoever goes on writing meanwhile is not taken out of the box', async () => {
  const slow = later();
  const { person } = await open({
    load_state: state([task('idle', { id: 'writing' })], { accounts }),
    conversation: [back('w1', [ran('npm i idb-keyval')])],
    propose_to_avoid: slow.answer,
  });
  await person.click(await inMain().findByRole('button', { name: 'Propose what to avoid' }));
  await person.click(box());
  await slow.give([KV]);
  expect(await inMain().findByRole('button', { name: 'add kv' })).toBeTruthy();
  expect(document.activeElement).toBe(box());
});

test.each([
  ['with something asked for since', [back('b1', [ran('npm test')]), you('In blue')]],
  ['if it had done nothing', [you('Keep them'), back('b2', [you('Another day')])]],
  ['if all it asked for was denied', [back('b3', [ran('rm all', { denied: 'person' })])]],
])('nothing is offered to avoid %s', async (_, conversation) => {
  await open({
    load_state: state([task('idle', { id: 'not-avoid' })], { accounts }),
    conversation,
  });
  await waitFor(() => expect(screen.queryByText('Loading the conversation…')).toBeNull());
  expect(inMain().queryByText(QUESTION)).toBeNull();
});

test('it goes on while the person looks at something else, and waits there', async () => {
  const slow = later();
  const [one, two] = [task('idle', { id: 'one', title: 'One' }), task('idle', { title: 'Two' })];
  const attempt = [back('e1', [ran('npm i idb-keyval')])];
  const { rust, person } = await open({
    load_state: state([one, two], { accounts }),
    conversation: ({ task }: { task: string }) => (task === 'one' ? attempt : []),
    propose_to_avoid: slow.answer,
  });
  await choose(person, 'One');
  const ask = await inMain().findByRole('button', { name: ASK });
  // With which model: it spends a little of the plan, and only when it is asked to.
  expect(rust.asked('propose_to_avoid')).toEqual([]);
  expect(ask.dataset.tip).toBe('Propose it with Haiku 4.5');
  await person.click(ask);
  expect(rust.asked('propose_to_avoid')).toEqual([
    { task: 'one', ai: 'claude', model: 'haiku', language: 'English' },
  ]);
  expect(inMain().getByText('Claude is looking at what it did…')).toBeTruthy();
  await choose(person, 'Two');
  await slow.give([KV]);
  await choose(person, 'One');
  expect(await inMain().findByRole('button', { name: 'add kv' })).toBeTruthy();
});

test('pressed again it stops, and what it says later is of nobody', async () => {
  const slow = later();
  const { rust, person } = await open({
    load_state: state([task('idle', { id: 'stopped-words' })], { accounts }),
    conversation: [back('s1', [ran('npm i idb-keyval')])],
    propose_to_avoid: slow.answer,
  });
  await person.click(await inMain().findByRole('button', { name: ASK }));
  await person.click(button('Stop'));
  expect(rust.asked('stop_to_avoid')).toEqual([{ task: 'stopped-words' }]);
  await slow.give([KV]);
  expect(inMain().queryByRole('button', { name: 'add kv' })).toBeNull();
  expect(button(ASK)).toBeTruthy();
});

test('if it fails it says so there, and with no plan left, until when', async () => {
  const conversation = [back('f1', [ran('npm i idb-keyval')])];
  const failed = await open({
    load_state: state([task('idle', { id: 'failed-words' })], { accounts }),
    conversation,
    propose_to_avoid: failure('words_unclear'),
  });
  await failed.person.click(await inMain().findByRole('button', { name: ASK }));
  expect((await inMain().findByRole('alert')).textContent).toMatch(/could not be understood/);
  cleanup();
  const spent = [{ ...limits[0]!, used: 100 }];
  await open({
    load_state: state([task('idle', { id: 'no-plan' })], { accounts: [claude({}, spent)] }),
    conversation: [back('n1', [ran('npm i idb-keyval')])],
  });
  expect(await inMain().findByText(/Claude has no plan left/)).toBeTruthy();
  expect(button(ASK).disabled).toBe(true);
});
