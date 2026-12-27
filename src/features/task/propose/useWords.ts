import { useEffect, useEffectEvent, useSyncExternalStore } from 'react';
import { useApp } from '@lacrax/state/context';
import { useProposer } from '@lacrax/state/useProposer';
import { api, type Words, type WordsFor } from '@lacrax/lib/api';
import { type Problem, toProblem } from '@lacrax/utils/problems';

interface Asked {
  since: number;
  words?: Words;
  problem?: Problem;
}

// By its box and its task: it goes on while the person looks at something else, and waits there.
const asked = new Map<string, Asked>();
const listeners = new Set<() => void>();
const listen = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};
const put = (key: string, one?: Asked) => {
  if (one) asked.set(key, one);
  else asked.delete(key);
  listeners.forEach((listener) => listener());
};

export type Writing = ReturnType<typeof useWords>;

// What an AI writes in a box when its button is pressed. The box takes it once, in `onWords`.
export function useWords(
  task: string,
  what: WordsFor,
  onWords: (words: Words) => void,
  // When a task has several of those boxes, which one: what is said of one is not of another.
  of = '',
) {
  const app = useApp();
  const by = useProposer();
  const key = `${what} ${task} ${of}`;
  const one = useSyncExternalStore(listen, () => asked.get(key));
  const words = one?.words;
  const take = useEffectEvent(onWords);
  useEffect(() => {
    if (!words) return;
    put(key);
    take(words);
  }, [key, words]);
  const isWriting = !!one && !words && !one.problem;
  return {
    by,
    isWriting,
    since: one?.since ?? 0,
    problem: one?.problem,
    ask: () => {
      const mine: Asked = { since: Date.now() };
      // Stopped and asked for again: what comes then is of the next one.
      const settle = (next?: Asked) => {
        if (asked.get(key) === mine) put(key, next);
      };
      put(key, mine);
      void by.proposeWords(task, what).then(
        (words) => settle(words ? { ...mine, words } : undefined),
        (e) => settle({ ...mine, problem: toProblem(e) }),
      );
    },
    stop: () => {
      if (!isWriting) return;
      put(key);
      void app.run(() => api.stopWords(task, what));
    },
  };
}
