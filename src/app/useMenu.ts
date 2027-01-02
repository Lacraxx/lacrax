import { useCallback, useMemo, useRef, useState } from 'react';
import type { AskedMenu, OpenMenu } from '@lacrax/state/context';

// The menu of something of the window. There is one at most, and another one takes its place.
export function useMenu() {
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  // Never the same one twice: one asked for as another leaves would be taken for it.
  const last = useRef(0);
  const openMenu = useCallback((next: AskedMenu) => setMenu({ ...next, key: ++last.current }), []);
  const closeMenu = useCallback(
    (old: OpenMenu) => setMenu((now) => (now === old ? null : now)),
    [],
  );
  return useMemo(() => ({ menu, openMenu, closeMenu }), [menu, openMenu, closeMenu]);
}
