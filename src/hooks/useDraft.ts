import { useEffect, useState } from 'react';

const kept = new Map<string, unknown>();
// The box that is in sight for each of them, which has to know what changes from somewhere else.
const shown = new Map<string, (value: unknown) => void>();

function put<T>(key: string, value: T) {
  kept.set(key, value);
  shown.get(key)?.(value);
}

// Leaves it in another box, after what that one already keeps.
export const addToDraft = <T>(key: string, value: T, join: (before: T, after: T) => T) =>
  put(key, kept.has(key) ? join(kept.get(key) as T, value) : value);

// The same in those that somebody has already touched. In any other there is nothing to change.
export function changeDrafts<T>(isOne: (key: string) => boolean, change: (before: T) => T) {
  for (const key of [...kept.keys()].filter(isOne)) put(key, change(kept.get(key) as T));
}

// What was written and not sent is there again on coming back.
export function useDraft<T>(
  key: string,
  empty: T,
  {
    isWorthKeeping = () => true,
    follows = false,
  }: {
    isWorthKeeping?: (kept: T) => boolean;
    // Until somebody touches it, it is as what it begins with is now, and not as it was.
    follows?: boolean;
  } = {},
) {
  const [own, setOwn] = useState<{ value: T; isTouched: boolean }>(() => {
    const before = kept.has(key) ? (kept.get(key) as T) : undefined;
    const isTouched = before !== undefined && isWorthKeeping(before);
    return { value: isTouched ? before : empty, isTouched };
  });
  useEffect(() => {
    const hear = (value: unknown) => setOwn({ value: value as T, isTouched: true });
    shown.set(key, hear);
    return () => {
      // The next one may be there already.
      if (shown.get(key) === hear) shown.delete(key);
    };
  }, [key]);
  const write = (next: T) => {
    kept.set(key, next);
    setOwn({ value: next, isTouched: true });
  };
  const clear = (next = empty) => {
    kept.delete(key);
    setOwn({ value: next, isTouched: false });
  };
  return [follows && !own.isTouched ? empty : own.value, write, clear] as const;
}
