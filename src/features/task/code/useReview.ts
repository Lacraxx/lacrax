import { useMemo, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type FileChange, type Task, type TaskReview } from '@lacrax/lib/api';
import { isChat } from '@lacrax/utils/tasks';

const NOTHING: TaskReview = { seen: [], comments: [] };

export type Review = ReturnType<typeof useReview>;

// What the person has seen of the changes of a task, and what they say of its lines.
export function useReview(task: Task) {
  const { run } = useApp();
  const { id, since } = task;
  const { last, error, refresh } = useLoad(`${id} ${since}`, async () =>
    isChat(task) || task.discarded ? NOTHING : api.review(id),
  );
  // What was just ticked, until Rust says it too: a box answers at once.
  const [ticked, setTicked] = useState<ReadonlyMap<string, string | null>>(new Map());
  // The same one until something in it changes: there can be thousands of lines that look at it.
  return useMemo(() => {
    const { seen, comments } = last ?? NOTHING;
    const versions = new Map<string, string | null>(seen.map((x) => [x.path, x.version]));
    ticked.forEach((version, path) => versions.set(path, version));
    // Once it is done, what is on screen has it.
    const change = (action: () => Promise<void>) =>
      run(async () => {
        await action();
        await refresh();
      });
    const isSeen = ({ path, version }: FileChange) => versions.get(path) === version;
    return {
      error,
      refresh,
      comments,
      unsent: comments.filter((x) => x.delivery === 'unsent').map((x) => x.comment.id),
      isSeen,
      // It was seen, and it is not the same any more.
      isStale: (file: FileChange) => typeof versions.get(file.path) === 'string' && !isSeen(file),
      see: async ({ path, version }: FileChange, on: boolean) => {
        setTicked((before) => new Map(before).set(path, on ? version : null));
        await change(() => api.seeFile(id, path, version, on));
        setTicked((before) => new Map([...before].filter(([ticked]) => ticked !== path)));
      },
      add: (path: string, line: number, code: string, words: string) =>
        change(() => api.comment(id, path, line, code, words)),
      rewrite: (comment: string, words: string) =>
        change(() => api.rewriteComment(id, comment, words)),
      forget: (all: string[]) => change(() => api.forgetComments(id, all)),
    };
  }, [id, run, refresh, last, error, ticked]);
}
