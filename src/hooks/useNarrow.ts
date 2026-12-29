import { useEffect, useRef, useState } from 'react';

// Whether something is this wide or less, whatever the window and the sidebar take.
export function useNarrow<E extends HTMLElement>(most: number) {
  const ref = useRef<E>(null);
  const [isNarrow, setNarrow] = useState(false);
  useEffect(() => {
    const look = new ResizeObserver(([seen]) => setNarrow(seen!.contentRect.width <= most));
    look.observe(ref.current!);
    return () => look.disconnect();
  }, [most]);
  return [ref, isNarrow] as const;
}
