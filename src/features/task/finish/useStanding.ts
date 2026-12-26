import { useEffect } from 'react';
import { useApp } from '@lacrax/state/context';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api, type Task } from '@lacrax/lib/api';
import { isIn, isOnGithub, type Standing } from './offers';

// Where the work of a closed task is, looked at again each time the person comes back.
export function useStanding(task: Task) {
  const { github } = useApp();
  const { data, error, refresh } = useLoad(`${task.id} ${task.since}`, () =>
    Promise.all([api.checkMerge(task.id), api.pullOffer(task.id)]),
  );
  const [check, pull] = data ?? [];
  // Each time it is a trip to GitHub: only while there is something left to offer.
  const itsUrl = check && !isIn(check) ? task.pull_request : '';
  const { data: pullState, refresh: lookAtPull } = useLoad(itsUrl, () =>
    itsUrl ? api.pullState(task.id) : Promise.resolve(null),
  );
  const isAsked = !!github.info || !!github.error || github.running;
  const canPublish = isOnGithub(pull);
  const { refresh: askGithub } = github;
  // Its session is asked for only when there is a PR to offer.
  useEffect(() => {
    if (canPublish && !isAsked) void askGithub();
  }, [canPublish, isAsked, askGithub]);
  // The person commits, changes branch or closes the PR in another window, and comes back.
  useOnFocus(() => {
    void refresh();
    void lookAtPull();
  });
  const standing: Standing = { check, pull, pullState, error };
  const isConnected = !github.info || github.info.state === 'ready';
  return { standing, isConnected, refresh };
}
