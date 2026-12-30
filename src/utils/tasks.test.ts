import { verbaly } from 'verbaly/app';
import { expect, test } from 'vitest';
import type { Message, Status } from '@lacrax/lib/api';
import { message, task } from '@lacrax/test/backend';
import {
  aheadOf,
  isActive,
  modelName,
  modeOf,
  needsYou,
  permissionModes,
  requestTitle,
  taskLine,
  verbFor,
} from './tasks';

const { t } = verbaly;
const STATUSES: Status[] = [
  'queued',
  'running',
  'permission',
  'question',
  'stopped',
  'limit',
  'idle',
];

test('each mode says what it does without asking, and none says less than it does', () => {
  expect(permissionModes(t).map(([id]) => id)).toEqual([
    'auto',
    'default',
    'bypassPermissions',
    'plan',
  ]);
  expect(modeOf(t, 'auto').note).toMatch(/asks you before uploading, publishing/);
  expect(modeOf(t, 'default').note).toMatch(/asks before/);
  const free = modeOf(t, 'bypassPermissions');
  expect(free.note).toMatch(/without asking you, also deleting, uploading and publishing/);
  expect([free.isFree, modeOf(t, 'auto').isFree]).toEqual([true, false]);
  // Of a newer Lacrax: it is not told as one that works alone.
  expect(modeOf(t, 'something').id).toBe('default');
});

test('every status needs the person or works', () => {
  const those = (is: (x: ReturnType<typeof task>) => boolean) =>
    STATUSES.filter((status) => is(task(status)));
  expect(those(needsYou)).toEqual(['permission', 'question', 'stopped', 'limit', 'idle']);
  // What ended, however it did, stops asking for them once they have opened it.
  for (const status of ['idle', 'stopped', 'limit'] as const)
    expect(needsYou(task(status, { is_seen: true })), status).toBe(false);
  expect(needsYou(task('question', { is_seen: true }))).toBe(true);
  // An answer in a chat holds nobody up
  expect(needsYou(task('idle', { project: '' }))).toBe(false);
  expect(those(isActive)).toEqual(['queued', 'running', 'permission']);
});

test('a model is named as people know it', () => {
  const name = (actual_model: string, model = 'opus') =>
    modelName(t, task('running', { actual_model, model }));
  expect(name('claude-opus-5-6')).toBe('Opus 5.6');
  expect(name('claude-haiku-4-5-20251001')).toBe('Haiku 4.5');
  expect(name('claude-sonnet-6-20270101')).toBe('Sonnet 6');
  expect(name('gpt-5.6-luna')).toBe('GPT-5.6-Luna');
  expect(name('', 'gpt-6-luna')).toBe('GPT-6-Luna');
  expect(name('')).toBe('Opus');
  expect(name('some-other-model')).toBe('some-other-model');
  expect(name('', '')).toBe('Default');
});

test('a request is announced by what it wants to do', () => {
  expect(requestTitle(t, { kind: 'command' }, 'Mara')).toBe('Mara wants to run a command');
  expect(requestTitle(t, { kind: 'web_page' }, 'Claude')).toBe('Claude wants to open a web page');
  expect(requestTitle(t, {}, 'Claude')).toBe('Claude wants to use a tool');
});

test('a task says in its line what it needs and where, or what its agent is on', () => {
  const line = (...of: Parameters<typeof task>) => taskLine(t, task(...of), 'shop');
  expect(line('permission')).toBe('Permission in shop');
  expect(line('question')).toBe('Question in shop');
  expect(line('stopped')).toBe('Stopped in shop');
  expect(line('queued')).toBe('Starting…');
  expect(line('running')).toBe('Thinking…');
  // A file is known by its name; a command is told as it is
  expect(line('running', { doing: { verb: 'edit', text: 'src/a/cart.ts' } })).toBe('Edits cart.ts');
  expect(line('running', { doing: { verb: 'run', text: 'node a/b.js' } })).toBe('Runs node a/b.js');
  expect(line('idle')).toBe('Finished in shop');
  expect(line('idle', { decision: null })).toBe('Not started, in shop');
  expect(line('idle', { project: '' })).toBe('Chat');
});

test('one that waits for another in the same folder says for which', () => {
  const [first, next] = [task('permission', { title: 'The cart' }), task('queued')];
  expect(aheadOf(next, [next, first])).toBe(first);
  expect(taskLine(t, next, 'shop', first)).toBe('It starts when “The cart” ends');
  // Neither one of another folder, nor one that only waits too, nor what it waits for by itself
  expect(aheadOf(next, [task('running', { folder: 'C:/blog' })])).toBeUndefined();
  expect(aheadOf(next, [next, task('queued', { id: 'other' })])).toBeUndefined();
  expect(aheadOf(task('queued', { starts_at: 1 }), [first])).toBeUndefined();
});

test('an action that was denied is never told as done', () => {
  const action = (change: Partial<Message>) =>
    message({ kind: 'action', text: 'rm all', verb: 'run', ...change });
  expect(verbFor(t, action({ live: true }))).toBe('Runs');
  expect(verbFor(t, action({}))).toBe('Ran');
  expect(verbFor(t, action({ unfinished: true }))).toBe('Runs');
  expect(verbFor(t, action({ denied: 'person', error: true }))).toBe('Asked');
});
