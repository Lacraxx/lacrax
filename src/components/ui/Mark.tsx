import { LoaderCircle } from 'lucide-react';
import type { MarkState } from '@lacrax/utils/checks';
import { classes } from '@lacrax/utils/classes';
import styles from './Mark.module.css';

// How something came out, in a color. Its word goes next to it: a color alone says nothing.
export function Mark({ state }: { state: MarkState }) {
  return state === 'busy' ? (
    <LoaderCircle size={13} className={classes(styles.busy, 'spin')} aria-hidden />
  ) : (
    <i className={styles.mark} data-state={state} aria-hidden />
  );
}
