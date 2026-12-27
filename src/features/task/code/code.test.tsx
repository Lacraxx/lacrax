import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { failure, fileChange, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { inMain, open } from '@lacrax/test/window';

moveClock();

const review = { load_state: state([task('review', { files: 1 })]) };
const list_files = ['src/cart/index.ts', 'src/cart/price.ts', 'docs/read.md', 'package.json'];
const list_changes = [fileChange('src/cart/price.ts', { added: 3, removed: 1 })];
const names = () =>
  within(screen.getByRole('navigation', { name: 'Project files' }))
    .getAllByRole('button')
    .map((x) => x.textContent);

test('the folders with changes start open, and each one opens and closes in its place', async () => {
  const { person } = await open({ ...review, list_files, list_changes });
  await person.click(screen.getByRole('tab', { name: 'Files' }));
  const all = ['docs', 'src', 'cart', 'index.ts', 'price.tsM', 'package.json'];
  await waitFor(() => expect(names()).toEqual(all));
  const press = (name: string) => person.click(inMain().getByRole('button', { name }));
  await press('docs');
  expect(names().slice(0, 3)).toEqual(['docs', 'read.md', 'src']);
  await press('src');
  expect(names()).toEqual(['docs', 'read.md', 'src', 'package.json']);
  // Closed by the person, it stays so: what is in it is as they left it
  await press('src');
  expect(names()).toEqual([
    'docs',
    'read.md',
    'src',
    'cart',
    'index.ts',
    'price.tsM',
    'package.json',
  ]);
});

test('a file is read as the agent has it, line by line', async () => {
  const read_file = 'const a = 1;\r\n\r\nconst b = 2;\r\n';
  const { rust, person } = await open({ ...review, list_files: ['a.ts'], read_file });
  await person.click(screen.getByRole('tab', { name: 'Files' }));
  expect(await inMain().findByText(/as the agent has it in its working copy/)).toBeTruthy();
  await person.click(inMain().getByRole('button', { name: 'a.ts' }));
  const code = await inMain().findByRole('region', { name: 'Contents of a.ts' });
  // The end of the last line is not one more
  expect([...code.children].map((x) => x.textContent)).toEqual([
    '1const a = 1;',
    '2',
    '3const b = 2;',
  ]);
  expect(rust.asked('read_file')).toEqual([{ task: 'review', path: 'a.ts' }]);
});

test('what cannot be read is said where it would be', async () => {
  const read_file = failure('file_too_big');
  const { rust, person } = await open({ ...review, list_files: ['a.zip'], read_file });
  await person.click(screen.getByRole('tab', { name: 'Files' }));
  await person.click(await inMain().findByRole('button', { name: 'a.zip' }));
  expect(await inMain().findByText(/weighs more than 1 MB/)).toBeTruthy();
  rust.answer('list_changes', failure('git_failed', 'it is locked'));
  await rust.tell('conversation', 'review');
  await person.click(screen.getByRole('tab', { name: 'Changes' }));
  expect(await inMain().findByText('The changes could not be read')).toBeTruthy();
});
