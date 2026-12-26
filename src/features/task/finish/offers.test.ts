import { verbaly } from 'verbaly/app';
import { expect, test } from 'vitest';
import type { Fit, Task } from '@lacrax/lib/api';
import { task } from '@lacrax/test/backend';
import { offersOf, type Standing } from './offers';

const { t } = verbaly;
const PULL = 'https://github.com/ana/shop/pull/12';
const fits = (fit: Fit) => ({ fit, into: 'develop', files: fit === 'ready' ? [] : ['a.ts'] });
const onGithub = (is_behind = false) => ({ repo: 'ana/shop', is_behind });
const offers = (standing: Standing, change: Partial<Task> = {}) =>
  offersOf(t, task('done', change), standing).offers;

test('until it is known how it fits, only what is already on GitHub is offered', () => {
  const line = 'Its work is in lacrax/done.';
  expect(offersOf(t, task('done'), {})).toEqual({ line, offers: [] });
  expect(offers({}, { pull_request: PULL })).toEqual(['see_pull']);
  const error = { reason: 'git_failed', detail: 'it is locked' } as const;
  expect(offersOf(t, task('done'), { error }).line).toContain('it is locked');
});

test('a first PR is for work that is not in the folder yet, in a project that is on GitHub', () => {
  expect(offers({ check: fits('ready'), pull: onGithub() })).toEqual(['merge', 'new_pull']);
  expect(offers({ check: fits('no_branch'), pull: onGithub() })).toEqual(['new_pull']);
  expect(offers({ check: fits('placed'), pull: onGithub() })).toEqual(['open_folder']);
  expect(offers({ check: fits('merged'), pull: onGithub() })).toEqual([]);
  const nowhere = { repo: '', is_behind: false };
  expect(offers({ check: fits('ready'), pull: nowhere })).toEqual(['merge']);
});

test('what is merged on GitHub is not merged here too, unless something was done since', () => {
  const own = { pull_request: PULL };
  const check = fits('ready');
  expect(offers({ check, pull: onGithub(), pullState: 'merged' }, own)).toEqual(['see_pull']);
  const left = offers({ check, pull: onGithub(true), pullState: 'merged' }, own);
  expect(left).toEqual(['another_pull', 'merge', 'see_pull']);
});

test('what stops it in the folder is said after its PR, and what does not is left out', () => {
  const own = task('done', { pull_request: PULL });
  const line = (fit: Fit) => offersOf(t, own, { check: fits(fit), pull: onGithub() }).line;
  expect(line('ready')).toBe('Its PR is ana/shop#12.');
  expect(line('clash')).toBe(
    'Its PR is ana/shop#12. It clashes with what changed in develop: a.ts.',
  );
  // Once it is in the folder, its PR has nothing to add
  expect(line('merged')).toBe('Its work is already in develop.');
});
