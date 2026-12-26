import type { Fit, MergeCheck, PullOffer, PullState, Task } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { explain, type Problem } from '@lacrax/utils/problems';
import { fileList, pullName } from '@lacrax/utils/tasks';

// What can be done with the work of a closed task, each one a button.
export type Offer =
  'another_pull' | 'upload' | 'merge' | 'solve' | 'open_folder' | 'new_pull' | 'see_pull';
type Told = [text: string, offer?: Offer];

// What is known of where its work is.
export interface Standing {
  // How it fits in the folder of the person. Nothing: it is being looked at, or it failed.
  check?: MergeCheck;
  pull?: PullOffer;
  // How its PR is on GitHub. Nothing: it did not say.
  pullState?: PullState | null;
  error?: Problem;
}

// It is already in the folder of the person.
export const isIn = (check: MergeCheck) => check.fit === 'merged' || check.fit === 'placed';

// Its project is there, so a PR has where to go.
export const isOnGithub = (pull?: PullOffer) => !!pull?.repo;

function toldOfFolder(t: T, task: Task, { fit, into, files: found }: MergeCheck): Told {
  const { branch, started_from } = task;
  const files = fileList(t, found);
  const here = t`Its work is in ${branch}.`;
  const says: Record<Fit, Told> = {
    ready: [
      started_from && started_from !== into ? t`${here} It started from ${started_from}.` : here,
      'merge',
    ],
    merged: [t`Its work is already in ${into}.`],
    placed: [
      t`Its changes are in your folder, ready and with no commit, so that you read them first.`,
      'open_folder',
    ],
    clash: [t`It clashes with what changed in ${into}: ${files}.`, 'solve'],
    changed: [
      t`To merge it, first commit or put away what you have changed in your folder: ${files}.`,
      'open_folder',
    ],
    in_the_way: [
      t`To merge it, first move these files of your folder, which git does not watch: ${files}.`,
      'open_folder',
    ],
    no_branch: [t`${here} To merge it, switch to a branch in your folder.`],
  };
  return says[fit];
}

function toldOfPull(t: T, url: string, state: Standing['pullState'], isBehind: boolean): Told {
  const itsPull = pullName(url);
  if (state === 'merged')
    return isBehind
      ? [t`Its PR, ${itsPull}, was merged without what was done since.`, 'another_pull']
      : [t`Its PR, ${itsPull}, is already merged on GitHub. Update your folder to have it here.`];
  if (state === 'closed')
    return [t`Its PR, ${itsPull}, was closed without merging.`, 'another_pull'];
  if (isBehind) return [t`Its PR is ${itsPull}, without what was done since.`, 'upload'];
  return [t`Its PR is ${itsPull}.`];
}

const those = (...offers: (Offer | false | undefined)[]) => offers.filter((x) => !!x) as Offer[];

// What is said of where its work is, and what is left to do with it, in the order of its buttons.
export function offersOf(t: T, task: Task, { check, pull, pullState, error }: Standing) {
  const { branch, pull_request } = task;
  const seeIt = !!pull_request && 'see_pull';
  if (!check)
    return { line: error ? explain(t, error) : t`Its work is in ${branch}.`, offers: those(seeIt) };
  const [ofFolder, inFolder] = toldOfFolder(t, task, check);
  if (isIn(check)) return { line: ofFolder, offers: those(inFolder, seeIt) };
  const canPublish = isOnGithub(pull);
  if (!pull_request) return { line: ofFolder, offers: those(inFolder, canPublish && 'new_pull') };
  const isBehind = !!pull?.is_behind;
  const [ofPull, onGithub] = toldOfPull(t, pull_request, pullState, isBehind);
  // All of it is there: merging it here too would clash with it later.
  if (pullState === 'merged' && !isBehind) return { line: ofPull, offers: those(seeIt) };
  return {
    line: check.fit === 'ready' ? ofPull : `${ofPull} ${ofFolder}`,
    offers: those(canPublish && onGithub, inFolder, seeIt),
  };
}
