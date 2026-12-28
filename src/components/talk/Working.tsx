import { useT } from '@verbaly/react';
import type { ReactNode } from 'react';
import { useNow } from '@lacrax/hooks/useNow';
import { classes } from '@lacrax/utils/classes';
import { formatSeconds } from '@lacrax/utils/format';
import styles from './Working.module.css';

// What it is doing, and for how long: whoever waits knows that it goes on.
export function Working({
  since,
  step,
  children,
}: {
  since: number;
  // What it is on right now, in its place. It changes too often to read each one aloud.
  step?: ReactNode;
  children: ReactNode;
}) {
  const t = useT();
  const seconds = Math.max(0, Math.floor((useNow(1000) - since) / 1000));
  // The time is out of what is read aloud: it would be said every second.
  return (
    <p className={classes(styles.working, 'muted')}>
      <span role="status" className={step ? 'visually-hidden' : undefined}>
        {children}
      </span>
      {step && <span className={styles.step}>{step}</span>}
      <time aria-hidden>{formatSeconds(t, seconds)}</time>
    </p>
  );
}
