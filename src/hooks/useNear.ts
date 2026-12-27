import { useEffect, useRef, useState } from 'react';

// Whether something of a long page has ever been about to be seen. Its parent is what scrolls.
export function useNear<E extends HTMLElement>(margin = 600) {
  const ref = useRef<E>(null);
  const [isNear, setNear] = useState(false);
  useEffect(() => {
    if (isNear || !ref.current) return;
    const look = new IntersectionObserver(
      (all) => all.some((x) => x.isIntersecting) && setNear(true),
      { root: ref.current.parentElement, rootMargin: `${margin}px 0px` },
    );
    look.observe(ref.current);
    return () => look.disconnect();
  }, [isNear, margin]);
  return [ref, isNear] as const;
}
