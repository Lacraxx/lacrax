import type { ReactNode } from 'react';
import { DecisionCard } from '@lacrax/components/talk/DecisionCard';
import type { Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import type { Answer } from './useAnswer';
import styles from './Card.module.css';

export interface Parts {
  task: Task;
  answer: Answer;
}

// The same one for all: what is asked, what it takes to decide and the buttons that do it.
export function Card({
  answer: { busy, settled },
  title,
  actions,
  foot,
  label,
  children,
}: {
  answer: Answer;
  title?: ReactNode;
  actions?: ReactNode;
  // Under the buttons, what there is to know and nothing to press.
  foot?: ReactNode;
  // With it, it waits for something else, and not for the person.
  label?: string;
  children?: ReactNode;
}) {
  return (
    <DecisionCard
      title={title}
      about={
        <>
          {children}
          {actions && <div className={styles.actions}>{actions}</div>}
          {foot && <p className={classes(styles.foot, 'muted')}>{foot}</p>}
        </>
      }
      waits={!label}
      label={label}
      busy={busy}
      settled={settled}
    />
  );
}
