import type { ReactNode } from 'react';
import { Elapsed } from '@lacrax/components/who/Elapsed';
import { classes } from '@lacrax/utils/classes';
import styles from './Working.module.css';

// What it is doing, and for how long: whoever waits knows that it goes on.
export function Working({
  since,
  from,
  step,
  children,
}: {
  since: number;
  // How long it has to take for that to be said, in seconds.
  from?: number;
  // What it is on right now, in its place. It changes too often to read each one aloud.
  step?: ReactNode;
  children: ReactNode;
}) {
  return (
    <p className={classes(styles.working, 'muted')}>
      <span role="status" className={step ? 'visually-hidden' : undefined}>
        {children}
      </span>
      {step && <span className={styles.step}>{step}</span>}
      <Elapsed since={since} from={from} />
    </p>
  );
}
