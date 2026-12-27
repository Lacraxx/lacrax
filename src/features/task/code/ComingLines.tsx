import { useT } from '@verbaly/react';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import styles from './ComingLines.module.css';

// The shape of the lines of a file while they are read.
export function ComingLines() {
  const t = useT();
  return (
    <Skeleton name={t`Loading…`} className={styles.coming}>
      <Lines of={9} />
    </Skeleton>
  );
}
