import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { formatMoment } from '@lacrax/utils/format';
import styles from './Happened.module.css';

// One more line of what happened between two messages, and when.
export function Happened({
  icon: Icon,
  at,
  children,
}: {
  icon: LucideIcon;
  // Nothing: it is still going on.
  at?: number;
  children: ReactNode;
}) {
  return (
    <p className={styles.line}>
      <Icon size={14} aria-hidden />
      <span>{children}</span>
      {!!at && <time>{formatMoment(at)}</time>}
    </p>
  );
}
