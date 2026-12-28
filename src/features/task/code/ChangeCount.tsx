import { useT } from '@verbaly/react';
import type { FileChange } from '@lacrax/lib/api';
import styles from './ChangeCount.module.css';

export function ChangeCount({ added, removed }: Pick<FileChange, 'added' | 'removed'>) {
  const t = useT();
  if (!added && !removed) return <span className="muted">{t`None`}</span>;
  // Only what there is: a "−0" next to each new file says nothing.
  return (
    <span className={styles.count}>
      {added > 0 && <span className="green">+{added}</span>}
      {added > 0 && removed > 0 && ' '}
      {removed > 0 && <span className="red">−{removed}</span>}
    </span>
  );
}
