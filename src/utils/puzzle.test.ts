import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { type Does, puzzleOf } from './puzzle';

const animate = vi.fn();
beforeEach(() => {
  vi.useFakeTimers();
  HTMLElement.prototype.animate = animate;
});
afterEach(() => {
  vi.useRealTimers();
  animate.mockReset();
  delete (HTMLElement.prototype as Partial<HTMLElement>).animate;
});

const open = () => {
  const pieces = Array.from({ length: 4 }, () => document.createElement('i'));
  const go = puzzleOf([...pieces]);
  let stop: (() => void) | undefined;
  return {
    pieces,
    does: (does: Does) => {
      stop?.();
      stop = go(does);
    },
  };
};

test('its three pieces go round and never share a place, and the last one takes the gap', () => {
  const { pieces, does } = open();
  const START = ['* 0), calc(var(--step) * 0)', '* 1), calc(var(--step) * 1)'];
  does('work');
  for (let ms = 0; ms < 60_000; ms += 850) {
    vi.advanceTimersByTime(850);
    const places = pieces.slice(0, 3).map((el, i) => el.style.transform || START[i] || i);
    expect(new Set(places).size).toBe(3);
  }
  // Thinking in between, they stay where they were
  const before = pieces.map((el) => el.style.transform);
  does('think');
  vi.advanceTimersByTime(5000);
  expect(pieces.map((el) => el.style.transform)).toEqual(before);
  expect(pieces.filter((el) => el.style.opacity === '1')).toHaveLength(1);
  does('rest');
  expect(new Set(pieces.map((el) => el.style.transform)).size).toBe(4);
  expect(pieces.every((el) => !el.style.opacity)).toBe(true);
  // At rest nothing is painted: that is what costs
  animate.mockReset();
  vi.advanceTimersByTime(10_000);
  expect(animate).not.toHaveBeenCalled();
});

test('compacting, its pieces meet in the middle, and are back before anything else', () => {
  const { pieces, does } = open();
  const places = () => pieces.slice(0, 3).map((el) => el.style.transform);
  does('compact');
  vi.advanceTimersByTime(100);
  expect(new Set(places()).size).toBe(1);
  vi.advanceTimersByTime(850);
  expect(new Set(places()).size).toBe(3);
  // It changes while they are together
  vi.advanceTimersByTime(700);
  expect(new Set(places()).size).toBe(1);
  does('work');
  expect(new Set(places()).size).toBe(3);
  does('compact');
  vi.advanceTimersByTime(100);
  does('rest');
  expect(new Set(pieces.map((el) => el.style.transform)).size).toBe(4);
});

test('it ends in front of who saw it work, and one of before is just there', () => {
  const seen = open();
  seen.does('rest');
  expect(animate).not.toHaveBeenCalled();
  seen.does('work');
  seen.does('rest');
  expect(animate.mock.contexts).toEqual([seen.pieces[3]]);
});

test('for who wants nothing to move, nothing moves', () => {
  const { does } = open();
  vi.stubGlobal('matchMedia', () => ({ matches: true }));
  does('work');
  vi.advanceTimersByTime(10_000);
  does('rest');
  expect(animate).not.toHaveBeenCalled();
  vi.unstubAllGlobals();
});
