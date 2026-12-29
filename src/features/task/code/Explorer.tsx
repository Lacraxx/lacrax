import type { ReactNode, Ref } from 'react';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import styles from './Explorer.module.css';

// The files on the left, and next to them what is in them. With no room for both, one of the two.
export function Explorer({
  listName,
  list,
  listRef,
  name,
  bar,
  children,
}: {
  listName: string;
  list?: ReactNode;
  listRef?: Ref<HTMLElement>;
  name: string;
  // Over it: which one is open.
  bar?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <>
      {list && (
        <nav ref={listRef} className={styles.tree} aria-label={listName}>
          {list}
        </nav>
      )}
      {children && (
        <section className={styles.viewer} aria-label={name}>
          {bar && <div className={styles.bar}>{bar}</div>}
          {children}
        </section>
      )}
    </>
  );
}

// The shape of the list while it is read.
export const ComingNames = ({ name, of }: { name: string; of: number }) => (
  <Skeleton name={name} className={styles.coming}>
    <Lines of={of} />
  </Skeleton>
);
