import { useEffect, useEffectEvent, useSyncExternalStore } from 'react';
import { useApp } from '@lacrax/state/context';
import { useProposer } from '@lacrax/state/useProposer';
import { api, type ToAvoid } from '@lacrax/lib/api';
import { type Problem, toProblem } from '@lacrax/utils/problems';

interface Asked {
  since: number;
  all?: ToAvoid[];
  problem?: Problem;
}

// By what was put aside: it goes on while the person looks at something else, and waits there.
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

export type Writing = ReturnType<typeof useToAvoid>;

// What an AI proposes to avoid when its button is pressed. It is given once, in `onAll`.
export function useToAvoid(
  task: string,
  // What is said of one attempt is not of another.
  aside: string,
  onAll: (all: ToAvoid[]) => void,
) {
  const app = useApp();
  const by = useProposer();
  const one = useSyncExternalStore(listen, () => asked.get(aside));
  const all = one?.all;
  const take = useEffectEvent(onAll);
  useEffect(() => {
    if (!all) return;
    put(aside);
    take(all);
  }, [aside, all]);
  const isWriting = !!one && !all && !one.problem;
  return {
    by,
    isWriting,
    since: one?.since ?? 0,
    problem: one?.problem,
    ask: () => {
      const mine: Asked = { since: Date.now() };
      // Stopped and asked for again: what comes then is of the next one.
      const settle = (next?: Asked) => {
        if (asked.get(aside) === mine) put(aside, next);
      };
      put(aside, mine);
      void by.proposeToAvoid(task).then(
        (all) => settle(all ? { ...mine, all } : undefined),
        (e) => settle({ ...mine, problem: toProblem(e) }),
      );
    },
    stop: () => {
      if (!isWriting) return;
      put(aside);
      void app.run(() => api.stopToAvoid(task));
    },
  };
}
