import { useCallback, useLayoutEffect, useRef } from 'react';
import { oneAtATime } from '@lacrax/utils/oneAtATime';

// Whatever is asked while it runs is a single one more, with the latest version of the job.
export function useOneAtATime(job: () => Promise<void>) {
  const latest = useRef(job);
  const run = useRef<() => Promise<void>>(undefined);
  useLayoutEffect(() => {
    latest.current = job;
  });
  return useCallback(() => {
    run.current ??= oneAtATime(() => latest.current());
    return run.current();
  }, []);
}
