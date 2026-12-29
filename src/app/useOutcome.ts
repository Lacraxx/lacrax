import { useCallback, useEffect, useState } from 'react';
import type { AppValue, Told } from '@lacrax/state/context';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { type Problem, toProblem } from '@lacrax/utils/problems';

const SHOWN = 6000;

// How what was asked for ended: what went well is said for a moment, and what failed stays.
export function useOutcome() {
  const [told, setTold] = useState<Told | null>(null);
  const [error, setError] = useState<Problem | null>(null);
  useEffect(() => {
    if (!told) return;
    const i = setTimeout(() => setTold(null), SHOWN);
    return () => clearTimeout(i);
  }, [told]);
  // What failed behind the window, with nobody waiting for its answer.
  useBackendEvent<Problem>('trouble', setError);
  const run = useCallback<AppValue['run']>(async (action, told) => {
    try {
      await action();
      setError(null);
      if (told) setTold(told);
      return true;
    } catch (e) {
      setError(toProblem(e));
      return false;
    }
  }, []);
  return { run, told, error, setError };
}
