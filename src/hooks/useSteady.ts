import { useCallback, useLayoutEffect, useRef } from 'react';

// The same function in every render, which does what the last one says. To press, never to paint.
export function useSteady<Given extends unknown[], Answer>(does: (...given: Given) => Answer) {
  const last = useRef(does);
  useLayoutEffect(() => {
    last.current = does;
  });
  return useCallback((...given: Given) => last.current(...given), []);
}
