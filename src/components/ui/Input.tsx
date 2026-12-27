import type { ComponentProps, ReactNode } from 'react';
import { classes } from '@lacrax/utils/classes';
import styles from './Input.module.css';

export function Input({
  className,
  end,
  ...rest
}: ComponentProps<'input'> & {
  // Inside of it, at the end: one or two small buttons that act on what it says.
  end?: ReactNode;
}) {
  const input = <input className={classes(styles.input, className)} {...rest} />;
  if (!end) return input;
  return (
    <span className={styles.box}>
      {input}
      <span className={styles.end}>{end}</span>
    </span>
  );
}
