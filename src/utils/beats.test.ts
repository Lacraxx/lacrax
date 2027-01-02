import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { keepFading } from './beats';

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  document.body.animate ??= vi.fn();
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});
const row = () => document.createElement('span');
const shade = (one: HTMLElement) => Number(one.style.opacity);

test('all that fade go together, with one clock, and it stops with the last of them', () => {
  const [one, other] = [row(), row()];
  const leave = keepFading(one);
  vi.advanceTimersByTime(300);
  const leaveOther = keepFading(other);
  const seen = Array.from({ length: 70 }, () => {
    vi.advanceTimersByTime(30);
    return [shade(one), shade(other)] as const;
  });
  expect(seen.every(([a, b]) => a === b)).toBe(true);
  // From whole to less than half, and never so much at once that it is seen to jump
  const all = seen.map(([a]) => a);
  expect([Math.min(...all), Math.max(...all)]).toEqual([
    expect.closeTo(0.4, 1),
    expect.closeTo(1, 1),
  ]);
  const jumps = all.slice(1).map((x, i) => Math.abs(x - all[i]!));
  expect(Math.max(...jumps)).toBeLessThan(0.035);
  expect(vi.getTimerCount()).toBe(1);
  leave();
  expect(one.style.opacity).toBe('');
  expect(vi.getTimerCount()).toBe(1);
  leaveOther();
  expect(vi.getTimerCount()).toBe(0);
});

test('with nothing that moves in Windows, a title stays whole', () => {
  vi.spyOn(globalThis, 'matchMedia').mockReturnValue({ matches: true } as MediaQueryList);
  const one = row();
  const leave = keepFading(one);
  vi.advanceTimersByTime(900);
  expect(one.style.opacity).toBe('');
  leave();
});
