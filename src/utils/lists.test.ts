import { expect, test } from 'vitest';
import type { Status } from '@lacrax/lib/api';
import { task } from '@lacrax/test/backend';
import { leavesOf, listOf } from './lists';

const NOON = new Date('2026-12-23T12:00:00').getTime();
const at = (status: Status, hoursAgo: number, id = `${status} ${hoursAgo}`) => {
  const since = NOON - hoursAgo * 3600000;
  return task(status, { id, since, created_at: since });
};
const names = (tasks: ReturnType<typeof at>[]) => tasks.map((x) => x.id);

// It ended, and the person has already opened it
const seen = (hoursAgo: number) => ({ ...at('idle', hoursAgo), is_seen: true });

test('whoever cannot go on comes first, then what ended, what works and the rest', () => {
  const tasks = [seen(1), seen(9), at('running', 1), at('idle', 6), at('permission', 5)];
  expect(names(listOf([...tasks, at('stopped', 2)]))).toEqual([
    'permission 5',
    'stopped 2',
    'idle 6',
    'running 1',
    'idle 1',
    'idle 9',
  ]);
});

test('under a project is all that is alive, and the last ones', () => {
  const tasks = [seen(1), seen(2), seen(3), at('running', 9), at('question', 4)];
  const under = (open?: string, most = 3) => names(leavesOf(tasks, open, most));
  expect(under()).toEqual(['idle 1', 'question 4', 'running 9']);
  const alive = ['question 4', 'running 9'];
  expect(under(undefined, 1), 'never hides one that is alive').toEqual(alive);
  expect(under('idle 3'), 'nor the open one').toEqual(['idle 3', ...alive]);
  const pinned = tasks.map((x) => (x.id === 'idle 3' ? { ...x, is_pinned: true } : x));
  expect(names(leavesOf(pinned, undefined, 1)), 'nor a pinned one').toEqual(['idle 3', ...alive]);
});
