import type { ComponentProps, ReactNode } from 'react';
import styles from './CommentCard.module.css';

// The card of a comment, under its line: written, or while it is being written.
export function CommentCard({
  title,
  children,
  ...rest
}: Omit<ComponentProps<'article'>, 'title' | 'className'> & { title: ReactNode }) {
  return (
    <article className={styles.card} {...rest}>
      <div className={styles.head}>{title}</div>
      {children}
    </article>
  );
}
