import type { CSSProperties, ReactNode } from 'react';
import { classes } from '@lacrax/utils/classes';
import { isNearEnd } from './Meter';
import styles from './Ring.module.css';

// From 0 to 1, what is used of something, around what it is of. What it says goes next to it.
export function Ring({
  used,
  size,
  className,
  children,
}: {
  used: number;
  size: number;
  className?: string;
  children?: ReactNode;
}) {
  const style = { width: size, height: size, '--used': `${used * 100}%` } as CSSProperties;
  return (
    <span
      className={classes(styles.ring, isNearEnd(used) && styles.high, className)}
      style={style}
      aria-hidden
    >
      {children}
    </span>
  );
}
