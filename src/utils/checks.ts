import type { Check, CheckRow, StepState, When } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';

// The color of its square, which always has its word next to it.
export type MarkState = 'good' | 'bad' | 'wait' | 'none' | 'busy';

export const markOf = (state: StepState | null): MarkState => {
  if (state === 'passed') return 'good';
  if (state === 'running') return 'busy';
  if (state === 'failed') return 'bad';
  return state === 'unfinished' ? 'wait' : 'none';
};

export const listOfPaths = (paths: string[]) => paths.join(', ');

export function whenWord(t: T, when: When, paths: string[]) {
  const places = listOfPaths(paths);
  return {
    always: t`Always`,
    paths: t`If ${places} changes`,
    asked: t`Only if I ask`,
  }[when];
}

export function secondsWord(t: T, seconds: number) {
  const [minutes, rest] = [Math.floor(seconds / 60), seconds % 60];
  return minutes ? t`${minutes} min ${rest} s` : t`${rest} s`;
}

export const isSame = (a: Check, b: Check) =>
  a.name === b.name &&
  a.command === b.command &&
  a.when === b.when &&
  listOfPaths(a.paths) === listOfPaths(b.paths);

// What a proposal does to the checks there were, for the person to look only at that.
export function changesOf(before: Check[], after: Check[]) {
  // With its name and another command it is the same check, and it takes the place of only one.
  const has = (all: Check[], { command }: Check) => all.some((x) => x.command === command);
  const fresh = after.filter((x) => !has(before, x));
  const isReplaced = ({ name }: Check) => {
    const at = fresh.findIndex((x) => x.name === name);
    return at >= 0 && fresh.splice(at, 1).length > 0;
  };
  return {
    changed: after.filter((x) => !before.some((y) => isSame(x, y))),
    same: after.filter((x) => before.some((y) => isSame(x, y))),
    gone: before.filter((x) => !has(after, x) && !isReplaced(x)),
  };
}

// What the checks say of the work of a task, all of them together.
export function standingOf(rows: CheckRow[]) {
  const due = rows.filter((r) => r.is_due && !r.gone);
  return {
    rows,
    due,
    isRunning: rows.some((r) => r.state === 'running' || r.state === 'waiting'),
    failed: rows.filter((r) => r.state === 'failed'),
    isUntouched: !due.length && rows.every((r) => !r.state) && rows.some(isByPlace),
  };
}
const isByPlace = ({ check, gone }: CheckRow) => check.when === 'paths' && !gone;

// The same in a line. Nothing when there is nothing to say: none is set, or none looks at it.
export function saidOf(
  t: T,
  { due, failed, isRunning }: ReturnType<typeof standingOf>,
): { words: string; mark: MarkState } | undefined {
  const [many, bad] = [due.length, failed.length];
  if (isRunning) return { words: t`Checking…`, mark: 'busy' };
  if (bad) return { words: t`{${bad} | one: A check fails | other: # checks fail}`, mark: 'bad' };
  if (!many) return undefined;
  if (due.every((r) => r.state === 'passed'))
    return {
      words: t`{${many} | one: The check passed | other: The # checks passed}`,
      mark: 'good',
    };
  const isHalf = due.some((r) => r.state === 'unfinished');
  return isHalf
    ? { words: t`A check did not finish`, mark: 'wait' }
    : { words: t`Not checked yet`, mark: 'none' };
}

const LINES = 60;
const LETTERS = 4000;

// The end of what a check said, for the agent that has to fix it.
export const endOf = (said: string) =>
  said.trimEnd().split('\n').slice(-LINES).join('\n').slice(-LETTERS);
