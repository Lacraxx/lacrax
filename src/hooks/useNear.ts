import { useEffect, useRef, useState } from 'react';

const parentOf = (el: HTMLElement): Element | null => el.parentElement;

// Whether something of a long page has ever been about to be seen. `scrolls`: what moves it.
export function useNear<E extends HTMLElement>(margin = 600, scrolls = parentOf) {
  const ref = useRef<E>(null);
  const [isNear, setNear] = useState(false);
  useEffect(() => {
    if (isNear || !ref.current) return;
    const look = new IntersectionObserver(
      (all) => all.some((x) => x.isIntersecting) && setNear(true),
      { root: scrolls(ref.current), rootMargin: `${margin}px 0px` },
    );
    look.observe(ref.current);
    return () => look.disconnect();
  }, [isNear, margin, scrolls]);
  return [ref, isNear] as const;
}
