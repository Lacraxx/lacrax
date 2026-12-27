import type { ReactNode } from 'react';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import styles from './Explorer.module.css';

// The files on the left, and next to them what is in them.
export function Explorer({
  listName,
  list,
  name,
  bar,
  children,
}: {
  listName: string;
  list: ReactNode;
  name: string;
  // Over it: which one is open, or how all of them are.
  bar?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <>
      <nav className={styles.tree} aria-label={listName}>
        {list}
      </nav>
      <section className={styles.viewer} aria-label={name}>
        {bar && <div className={styles.bar}>{bar}</div>}
        {children}
      </section>
    </>
  );
}

// The shape of the list while it is read.
export const ComingNames = ({ name, of }: { name: string; of: number }) => (
  <Skeleton name={name} className={styles.coming}>
    <Lines of={of} />
  </Skeleton>
);
