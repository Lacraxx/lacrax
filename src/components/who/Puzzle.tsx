import { useEffect, useRef } from 'react';
import { classes } from '@lacrax/utils/classes';
import { type Does, puzzleOf } from '@lacrax/utils/puzzle';
import styles from './Puzzle.module.css';

// What an AI is doing, whichever it is: four places and three pieces, until it ends.
export function Puzzle({ does, small }: { does: Does; small?: boolean }) {
  const place = useRef<HTMLSpanElement>(null);
  // Its pieces go on from where they are, also when it does something else.
  const puzzle = useRef<ReturnType<typeof puzzleOf>>(undefined);
  useEffect(() => {
    puzzle.current ??= puzzleOf([...place.current!.children] as HTMLElement[]);
    return puzzle.current(does);
  }, [does]);
  return (
    <span
      ref={place}
      className={classes(styles.puzzle, small && styles.small, does === 'rest' && styles.whole)}
      aria-hidden
    >
      <i />
      <i />
      <i />
      <i />
    </span>
  );
}
