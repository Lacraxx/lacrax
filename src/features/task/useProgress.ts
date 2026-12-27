import { useRef } from 'react';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Task } from '@lacrax/lib/api';
import { isChat } from '@lacrax/utils/tasks';
import { useReview } from './code/useReview';

// Changes come from git: once every couple of seconds is enough.
const PAUSE = 2000;

// What was said in a task and what it changed, read again as its agent goes on.
export function useProgress(task: Task) {
  const { id, since } = task;
  const thread = useLoad(id, () => api.conversation(id), 'conversation');
  const changes = useLoad(
    `${id} ${since}`,
    async () => (isChat(task) ? [] : api.changes(id)),
    'changes',
  );
  const review = useReview(task);
  const lastRefresh = useRef(0);
  // What is said of a line goes with it.
  const look = () => {
    void changes.refresh();
    void review.refresh();
  };
  useBackendEvent<string>('conversation', (of) => {
    if (of !== id) return;
    void thread.refresh();
    if (Date.now() - lastRefresh.current <= PAUSE) return;
    lastRefresh.current = Date.now();
    look();
  });
  // What a check leaves in the copy is part of the work from then on.
  useBackendEvent<string>('checks', (of) => of === id && look());
  return { thread, changes, review };
}
