import type { Check, CheckRow, StepState, When } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';

// The color of its square, which always has its word next to it.
export type MarkState = 'good' | 'bad' | 'wait' | 'none' | 'busy';

export const markOf = (state: StepState | null, isOnce = false): MarkState => {
  if (state === 'passed') return 'good';
  if (state === 'running') return 'busy';
  // A copy that could not be got ready says nothing against the work.
  if (state === 'failed') return isOnce ? 'wait' : 'bad';
  return state === 'unfinished' ? 'wait' : 'none';
};

export const listOfPaths = (paths: string[]) => paths.join(', ');

export function whenWord(t: T, when: When, paths: string[]) {
  const places = listOfPaths(paths);
  return {
    once: t`Once per copy`,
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

const isOver = ({ state }: CheckRow) => state === 'failed' || state === 'unfinished';
export const isOnce = ({ check }: CheckRow) => check.when === 'once';

// What the card of a finished task says of its checks, in one word for all of them.
export function standingOf(rows: CheckRow[]) {
  const own = rows.filter((r) => !isOnce(r));
  const due = own.filter((r) => r.is_due && !r.gone);
  const unready = rows.find((r) => isOnce(r) && isOver(r));
  return {
    own,
    due,
    // The copy could not be got ready, and the rest did not begin.
    unready,
    readying: rows.find((r) => isOnce(r) && r.state === 'running'),
    isRunning: rows.some((r) => r.state === 'running' || r.state === 'waiting'),
    failed: unready ? [] : own.filter((r) => r.state === 'failed'),
    isUntouched: !due.length && own.every((r) => !r.state) && own.some(isByPlace),
  };
}
const isByPlace = ({ check, gone }: CheckRow) => check.when === 'paths' && !gone;

const LINES = 60;
const LETTERS = 4000;

// The end of what a check said, for the agent that has to fix it.
export const endOf = (said: string) =>
  said.trimEnd().split('\n').slice(-LINES).join('\n').slice(-LETTERS);
