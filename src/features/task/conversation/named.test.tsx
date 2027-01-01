import { waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { fileChange, message, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { beside, chat, choose, inMain, open } from '@lacrax/test/window';

moveClock();

const you = (text: string, change = {}) => message({ kind: 'user', text, ...change });
const did = message({ kind: 'action', verb: 'edit', text: 'src/a.ts' });
const answers = {
  load_state: state([task('running')]),
  list_files: ['src/a.ts', 'src/b.ts', 'docs/deep/c.md'],
  list_changes: [fileChange('src/a.ts')],
  file_diff: [{ sign: '+', n: 1, was: null, text: 'inside a' }],
  read_file: 'inside it\n',
};
const link = (name: string) => chat().queryByRole('button', { name });

test('a file that the person named leads to its changes, or to the file if it has none', async () => {
  const { person } = await open({
    ...answers,
    conversation: [you('As in @src/a.ts, @src/b.ts and @docs/deep/c.md. Ask @ana'), did],
  });
  await waitFor(() => expect(link('@src/b.ts')).toBeTruthy());
  expect(link('@ana')).toBeNull();
  expect(chat().getByText(/^As in/).textContent).toBe(
    'As in @src/a.ts, @src/b.ts and @docs/deep/c.md. Ask @ana',
  );
  await person.click(link('@src/a.ts')!);
  expect(await beside().findByRole('region', { name: 'Changes in src/a.ts' })).toBeTruthy();
  await person.click(link('@src/b.ts')!);
  expect(await beside().findByRole('region', { name: 'Contents of src/b.ts' })).toBeTruthy();
  await person.click(link('@docs/deep/c.md')!);
  expect(await beside().findByRole('region', { name: 'Contents of docs/deep/c.md' })).toBeTruthy();
  // With room for the list, it is there and seen: its folders are open
  await person.click(beside().getByRole('button', { name: 'Make it bigger' }));
  const list = within(beside().getByRole('navigation', { name: 'Project files' }));
  expect(list.getByRole('button', { current: true }).textContent).toBe('c.md');
});

test('also in what waits to be read, and in what it read halfway', async () => {
  const said = (text: string, change = {}) => message({ kind: 'said', text, ...change });
  const { person } = await open({
    ...answers,
    conversation: [
      you('Do it'),
      did,
      said('Like @src/b.ts'),
      said('And @docs/deep/c.md', { waiting: '1' }),
    ],
  });
  await waitFor(() => expect(link('@docs/deep/c.md')).toBeTruthy());
  await person.click(chat().getByRole('button', { name: 'What it has done' }));
  expect(link('@src/b.ts')).toBeTruthy();
});

test('with nothing named by the person, nobody asks for the files', async () => {
  const says = message({ kind: 'text', text: 'It uses @types/node' });
  const { rust } = await open({ ...answers, conversation: [you('Do it'), did, says] });
  await inMain().findByRole('button', { name: /^Details \+/ });
  expect(rust.asked('list_files')).toEqual([]);
});

test('in a chat, which has no files, it is only words', async () => {
  const talk = task('idle', { id: 'talk', project: '', title: 'Only a chat' });
  const { rust, person } = await open({
    ...answers,
    load_state: state([task('idle'), talk]),
    conversation: [you('As in @src/b.ts')],
  });
  await waitFor(() => expect(link('@src/b.ts')).toBeTruthy());
  const before = rust.asked('list_files').length;
  await choose(person, talk.title);
  await waitFor(() => expect(link('@src/b.ts')).toBeNull());
  expect(rust.asked('list_files')).toHaveLength(before);
});

test('inside of what was put aside nothing leads anywhere, as its files are not there', async () => {
  const aside = { id: 'x', at: 1, files: 1, messages: [you('As in @src/b.ts')] };
  const { person } = await open({
    ...answers,
    load_state: state([task('idle')]),
    conversation: [
      you('Then @src/b.ts'),
      message({ kind: 'text', text: 'Done' }),
      message({ kind: 'aside', text: '', aside }),
    ],
  });
  await waitFor(() => expect(link('@src/b.ts')).toBeTruthy());
  await person.click(chat().getByText(/^You went back/));
  expect(await chat().findByText('As in @src/b.ts')).toBeTruthy();
  expect(chat().getAllByRole('button', { name: '@src/b.ts' })).toHaveLength(1);
});

test('while its agent goes on changing more, what leads to a file still does', async () => {
  const { rust } = await open({ ...answers, conversation: [you('As in @src/b.ts'), did] });
  await waitFor(() => expect(link('@src/b.ts')).toBeTruthy());
  rust.answer('list_files', () => new Promise(() => {}));
  rust.answer(
    'list_changes',
    ['src/a.ts', 'src/new.ts'].map((path) => fileChange(path, { added: 7 })),
  );
  await rust.tell('checks', 'running');
  await inMain().findByRole('button', { name: 'Details +14' });
  expect(link('@src/b.ts')).toBeTruthy();
});
