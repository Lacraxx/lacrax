import { useT } from '@verbaly/react';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import type { Writing } from './useToAvoid';
import styles from './WordsNote.module.css';

// Under the box that it fills in, only what has to be known: that it failed, or that it cannot.
export function WordsNote({ writing: { by, isWriting, problem } }: { writing: Writing }) {
  const t = useT();
  const { name, whyNot } = by;
  // Its sphere says it to whoever sees it.
  if (isWriting)
    return <p className="visually-hidden" role="status">{t`${name} is writing it…`}</p>;
  if (problem)
    return (
      <p className={classes(styles.note, 'red')} role="alert">
        {explain(t, problem)}
      </p>
    );
  return whyNot && <p className={classes(styles.note, 'muted')}>{whyNot}</p>;
}
