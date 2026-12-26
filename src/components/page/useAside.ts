import { useRef, useState } from 'react';

// Whether the panel of a page is open. Closed, the keyboard is back on the button that opens it.
export function useAside(startsOpen: boolean) {
  const [isOpen, setOpen] = useState(startsOpen);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  return { isOpen, setOpen, button, close };
}
