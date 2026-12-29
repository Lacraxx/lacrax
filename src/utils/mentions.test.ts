import { expect, test } from 'vitest';
import { filesLike, mentionOf, namedIn, namingAt } from './mentions';

const FILES = [
  'README.md',
  'db/orders.sql',
  'src/orders/FilterBar.tsx',
  'src/orders/filter.ts',
  'src/pay/profile.ts',
];

test('a file is being named from an @ that begins a word, up to where one writes', () => {
  expect(namingAt('As in @fil', 10)).toEqual({ from: 6, words: 'fil' });
  expect(namingAt('As in @fil and more', 10)).toEqual({ from: 6, words: 'fil' });
  expect(namingAt('@', 1)).toEqual({ from: 0, words: '' });
  expect(namingAt('See\n(@src/@ty', 13)).toEqual({ from: 5, words: 'src/@ty' });
  // An address is not a file, and after a space it is something else
  expect(namingAt('ana@example.com', 15)).toBeNull();
  expect(namingAt('As in @fil and', 14)).toBeNull();
});

test('first the ones that begin like that, then with it, and then in a folder like that', () => {
  expect(filesLike(FILES, 'fil')).toEqual([
    'src/orders/FilterBar.tsx',
    'src/orders/filter.ts',
    'src/pay/profile.ts',
  ]);
  expect(filesLike(FILES, 'ORDERS')).toEqual([
    'db/orders.sql',
    'src/orders/FilterBar.tsx',
    'src/orders/filter.ts',
  ]);
  expect(filesLike(FILES, 'src\\pay')).toEqual(['src/pay/profile.ts']);
  expect(filesLike(['docs/Guía.md'], 'guia')).toEqual(['docs/Guía.md']);
  expect(filesLike(FILES, 'nothing')).toEqual([]);
});

test('of those that fit the same, first what the task changed, and never more than seven', () => {
  expect(filesLike(FILES, 'fil', ['src/orders/filter.ts', 'src/gone.ts'])[0]).toBe(
    'src/orders/filter.ts',
  );
  expect(filesLike(FILES, '', ['src/pay/profile.ts']).slice(0, 2)).toEqual([
    'src/pay/profile.ts',
    'README.md',
  ]);
  const many = Array.from({ length: 30 }, (_, i) => `a${i}.ts`);
  expect(filesLike(many, 'a')).toHaveLength(7);
});

test('one that is already whole has nothing to be completed', () => {
  expect(filesLike(['a.ts', 'b/a.ts'], 'a.ts')).toEqual([]);
  expect(filesLike(['b/a.ts'], 'a.ts')).toEqual(['b/a.ts']);
});

test('what is sent is cut where it names a file, and only one that is there', () => {
  const cut = (text: string) =>
    namedIn(text, (path) => [...FILES, 'my notes.md'].includes(path)).map(({ text, path }) =>
      path ? { [path]: text } : text,
    );
  expect(cut('As in @src/orders/filter.ts, and @README.md.')).toEqual([
    'As in ',
    { 'src/orders/filter.ts': '@src/orders/filter.ts' },
    ', and ',
    { 'README.md': '@README.md' },
    '.',
  ]);
  expect(cut('Ask @ana, ana@README.md or @constructor')).toEqual([
    'Ask @ana, ana@README.md or @constructor',
  ]);
  // What is chosen from the list is found again
  expect(cut(`See ${mentionOf('my notes.md')}`)).toEqual([
    'See ',
    { 'my notes.md': '@"my notes.md"' },
  ]);
  expect(cut('See @"README.md", please')).toEqual([
    'See ',
    { 'README.md': '@"README.md"' },
    ', please',
  ]);
  expect(cut(mentionOf('README.md'))).toEqual([{ 'README.md': '@README.md' }]);
  expect(cut('')).toEqual([]);
});
