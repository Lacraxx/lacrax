import { expect, test } from 'vitest';
import { type TreeNode, treeOf } from './tree';

// Each one with what is in it, as it is read from top to bottom
const read = (nodes: TreeNode[]): unknown[] =>
  nodes.map((n) => (n.children ? [n.path, read(n.children)] : n.path));

test('the files are in their folders, that go first, each part by its name', () => {
  const paths = ['README.md', 'src/b.ts', 'src/a/z.ts', 'app.ts', 'docs/a.md', 'src/a/b.ts'];
  expect(read(treeOf(paths))).toEqual([
    ['docs', ['docs/a.md']],
    ['src', [['src/a', ['src/a/b.ts', 'src/a/z.ts']], 'src/b.ts']],
    'app.ts',
    'README.md',
  ]);
});

test('a folder with only folders in it is there too, by its own name', () => {
  const [app] = treeOf(['app/src/cart/index.ts']);
  expect([app!.name, app!.children![0]!.name]).toEqual(['app', 'src']);
  expect(read([app!])).toEqual([
    ['app', [['app/src', [['app/src/cart', ['app/src/cart/index.ts']]]]]],
  ]);
});
