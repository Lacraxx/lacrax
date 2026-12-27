import { expect, test } from 'vitest';
import type { DiffLine } from '@lacrax/lib/api';
import { firstOf, nextOf, pairsOf, partsOf, placeOf, STEP } from './diff';

// " a", "-b" and "+c", with the numbers that git would give them
function diffOf(...all: string[]): DiffLine[] {
  let [n, was] = [1, 1];
  return all.map((line) => {
    const sign = line[0] as DiffLine['sign'];
    return {
      sign,
      n: sign === '-' || sign === '@' ? null : n++,
      was: sign === '+' || sign === '@' ? null : was++,
      text: line.slice(1),
    };
  });
}
const same = (many: number, name = 'x') => Array.from({ length: many }, (_, i) => ` ${name}${i}`);
const seen = (lines: DiffLine[], kept: number[] = []) =>
  partsOf(lines, new Set(kept)).map((part) =>
    part.kind === 'lines' ? part.lines.map((l) => l.text).join(' ') : part.many,
  );

test('what did not change is folded, away from what did', () => {
  const lines = diffOf('@', ...same(10, 'a'), '+new', ...same(20, 'b'), '-old', ...same(5, 'c'));
  expect(seen(lines)).toEqual([7, 'a7 a8 a9 new b0 b1 b2', 14, 'b17 b18 b19 old c0 c1 c2 c3 c4']);
  // Asked for, or with a comment in it, it is there
  expect(seen(lines, [1, 2])).toEqual(['a0 a1', 5, 'a7 a8 a9 new b0 b1 b2', 14, expect.anything()]);
});

test('a few lines are never folded, and every line is in its place only once', () => {
  const lines = diffOf('@', ...same(3), '+one', ...same(9), '+two', ' end');
  expect(seen(lines)).toEqual([expect.stringMatching(/^x0 .* end$/)]);
  expect(partsOf(diffOf('@', ...same(30)), new Set())).toEqual([
    { kind: 'folded', from: 1, many: 30 },
  ]);
  expect(partsOf([], new Set())).toEqual([]);
});

test('of a file that came cut, what is in between is told without a number', () => {
  const lines = diffOf('@', ...same(3), '+one', ...same(3), '@', ...same(3), '-two');
  expect(seen(lines)).toEqual(['x0 x1 x2 one x0 x1 x2', 0, 'x0 x1 x2 two']);
});

test('more lines come next to what is already being read', () => {
  expect(nextOf({ from: 12, many: 3 })).toEqual([12, 13, 14]);
  const above = nextOf({ from: 1, many: STEP + 50 });
  expect([above[0], above.length]).toEqual([51, STEP]);
  const below = nextOf({ from: 40, many: STEP + 50 });
  expect([below[0], below.length]).toEqual([40, STEP]);
});

test('a change with too many lines is cut, and says how many there were', () => {
  const parts = partsOf(diffOf('@', '+a', ...same(20), '+b', '+c'), new Set());
  expect(firstOf(parts, 100)).toEqual({ parts, all: 9 });
  const cut = firstOf(parts, 5);
  expect([cut.all, cut.parts.length]).toEqual([9, 3]);
  expect(cut.parts[2]).toMatchObject({ lines: [{ text: 'x17' }] });
});

test('in two columns, what replaces something is next to it', () => {
  const lines = diffOf(' a', '-b', '-c', '+B', ' d', '+e', '-f');
  const told = pairsOf(lines).map((pair) => pair.map((line) => line?.text ?? '').join('|'));
  expect(told).toEqual(['a|a', 'b|B', 'c|', 'd|d', '|e', 'f|']);
});

test('a line is found again by what it says, the nearest one', () => {
  const lines = diffOf(' }', '+new', ' }', '-gone', ' end');
  expect(placeOf(lines, 3, '}')).toBe(3);
  expect(placeOf(lines, 1, 'end')).toBe(4);
  expect(placeOf(lines, 4, 'gone')).toBeUndefined();
});
