import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import type { Task } from '@lacrax/lib/api';
import { ContextGauge } from './ContextGauge';
import { ContextLine } from './ContextLine';
import { ContextStrip } from './ContextStrip';
import { useFullness } from './useFullness';

// The context of a task inside of its box: nothing of it floats over what the person reads.
export function useContextBar(task: Task, toBox: () => void) {
  const full = useFullness(task);
  const ring = useRef<HTMLButtonElement>(null);
  const [isWanted, setWanted] = useState(false);
  // How many times it closed by itself, with what had the keyboard inside of it.
  const [hasEnded, setEnded] = useState(0);
  const isOpen = isWanted && !!full;
  const close = () => setWanted(false);
  useEffect(() => {
    if (hasEnded && document.activeElement === document.body) toBox();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasEnded]);
  return {
    isOpen,
    close,
    onKeyDown: (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || !isOpen) return;
      e.preventDefault();
      close();
      ring.current?.focus();
    },
    ring: full && (
      <ContextGauge
        ref={ring}
        task={task}
        full={full}
        isOpen={isOpen}
        onTurn={() => setWanted(!isOpen)}
      />
    ),
    strip: full && <ContextStrip task={task} full={full} isOpen={isOpen} />,
    line: isOpen && (
      <ContextLine
        task={task}
        full={full}
        onDone={() => {
          close();
          setEnded((n) => n + 1);
        }}
      />
    ),
  };
}
