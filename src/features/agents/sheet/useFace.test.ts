import { expect, test } from 'vitest';
import type { Part, Parts } from '@lacrax/utils/looks';
import { stepped } from './useFace';

const many = { hair: 3, glasses: 2, beard: 1 };
const after = (part: Part, now: number, by: number) =>
  stepped({ many, parts: { hair: 2, glasses: 0, beard: 0, [part]: now } as Parts }, part, by);

test('each part goes round, and only the hair is never none', () => {
  expect([0, 1, 2].map((now) => after('glasses', now, 1).glasses)).toEqual([1, 2, 0]);
  expect([0, 1, 2].map((now) => after('glasses', now, -1).glasses)).toEqual([2, 0, 1]);
  expect([1, 2, 3].map((now) => after('hair', now, 1).hair)).toEqual([2, 3, 1]);
  expect([1, 2, 3].map((now) => after('hair', now, -1).hair)).toEqual([3, 1, 2]);
  // Nobody chose the rest: it stays as it was
  expect(after('beard', 0, 1)).toEqual({ hair: 2, glasses: 0, beard: 1 });
});
