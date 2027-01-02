import { type ReactNode, useEffect, useRef } from 'react';
import { keepFading } from '@lacrax/utils/beats';
import { classes } from '@lacrax/utils/classes';
import type { Sign } from '@lacrax/utils/lists';
import styles from './Name.module.css';

// The name of a row says what goes on with it: in orange it waits, and it fades while it works.
export function Name({
  sign,
  isCalm,
  className,
  children,
}: {
  sign?: Sign | false;
  // Nothing is new in it: it is there to be found, and steps back.
  isCalm?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const place = useRef<HTMLSpanElement>(null);
  const fades = sign === 'works';
  useEffect(() => (fades ? keepFading(place.current!) : undefined), [fades]);
  return (
    <span
      ref={place}
      className={classes(styles.name, 'grow truncate', className)}
      data-sign={sign || undefined}
      data-calm={isCalm || undefined}
    >
      {children}
    </span>
  );
}
