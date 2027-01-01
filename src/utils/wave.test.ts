import { expect, test } from 'vitest';
import { advance, barsOf, STEP } from './wave';

// As the microphone really gives it: together, or late
const COMES = [80, 95, 230, 235, 330, 400, 480, 640, 641, 720, 800, 885, 960, 1040, 1120];

test('it runs without a jump, however what is heard comes', () => {
  let at = 0;
  const steps: number[] = [];
  for (let now = 33; now < 1200; now += 33) {
    const next = advance(at, COMES.filter((x) => x <= now).length, 33);
    steps.push((next - at) * STEP);
    at = next;
  }
  // Never back, and never a whole bar at once, which is how it was
  expect(Math.min(...steps)).toBeGreaterThanOrEqual(0);
  expect(Math.max(...steps)).toBeLessThan(STEP);
  expect(steps.filter((x) => x > 0).length).toBeGreaterThan(25);
  expect(COMES.length - at).toBeLessThan(2);
});

test('after a while with no time to draw it catches up, and goes no further than what was heard', () => {
  let at = advance(0, 40, 5000);
  expect(at * STEP).toBeLessThan(6 * STEP);
  for (let i = 0; i < 100; i++) at = advance(at, 40, 33);
  expect(at).toBe(40);
});

test('the newest comes in from the right, and before the person speaks they are all flat', () => {
  const bars = barsOf([0.2, 0.9], 1.5, 20);
  expect(bars.map((x) => x.level)).toEqual([0.9, 0.2, 0, 0]);
  expect(bars.map((x) => x.x)).toEqual([17.5, 12.5, 7.5, 2.5]);
  expect(barsOf([], 0, 20).every((x) => x.level === 0)).toBe(true);
});
