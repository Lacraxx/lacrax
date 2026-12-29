import { useT } from '@verbaly/react';
import { type ReactNode, use, useState } from 'react';
import { Following } from '@lacrax/components/talk/following';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import type { Todo } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { marksOf, resultsOf, type Step, summaryOf } from '@lacrax/utils/turns';
import { Summary } from './ConversationAction';
import styles from './TodoRow.module.css';

// The corner that the logo is missing: not there yet, on its way, or in its place.
const FRAME = 'M8.6 2.9H2.9v10.2h10.2V7.4';

// A part of the work of an AI, by its own list. The one it is on is open, with what it does.
export function TodoRow({
  todo: { text, state },
  steps,
  isOver,
  children,
}: {
  todo: Todo;
  steps: Step[];
  // Its turn ended: the one it was on was left halfway.
  isOver: boolean;
  children: ReactNode;
}) {
  const t = useT();
  const isCut = isOver && state === 'now';
  const [isOpen, setOpen] = useState(state === 'now');
  const isFollowing = use(Following);
  const [before, setBefore] = useState(state);
  if (before !== state) {
    setBefore(state);
    if (state === 'now') setOpen(true);
    else if (isFollowing) setOpen(false);
  }

  const words = {
    next: t.id('todo.next')`To do`,
    now: t.id('todo.now')`Now`,
    done: t.id('todo.done')`Done`,
  };
  const line = (
    <>
      <svg className={styles.mark} width={16} height={16} viewBox="0 0 16 16" aria-hidden>
        {state === 'done' ? (
          <path d="M2 2h12v12H2z" />
        ) : (
          <path className={styles.frame} d={FRAME} />
        )}
        {state === 'now' && !isCut && <path className={styles.piece} d="M10.4 1.4h4.2v4.2h-4.2z" />}
      </svg>
      {!isCut && <span className="visually-hidden">{words[state]}</span>}
      <span className={classes(styles.name, 'truncate')} data-tip={text}>
        {text}
      </span>
      {isCut ? (
        <span className={classes(styles.cut, 'amber')}>{t`It did not finish`}</span>
      ) : (
        state === 'done' && !isOpen && <Results of={steps} />
      )}
    </>
  );
  return (
    <li className={styles.todo} data-state={isCut ? 'cut' : state}>
      {steps.length > 0 ? (
        <details open={isOpen} onToggle={(e) => setOpen(e.currentTarget.open)}>
          <summary className={styles.line}>{line}</summary>
          {isOpen && <div className={styles.within}>{children}</div>}
        </details>
      ) : (
        <div className={styles.line}>{line}</div>
      )}
    </li>
  );
}

// What it ran and what it changed or, with none of that, what it looked at. And what went wrong.
function Results({ of: steps }: { of: Step[] }) {
  const t = useT();
  const results = resultsOf(steps);
  return (
    <>
      <span className={classes(styles.results, 'truncate')}>
        {results.map(({ name, lines }) => (
          <span key={name} className={styles.result}>
            <span className="code">{name}</span>
            {lines && lines.added + lines.removed > 0 && <ChangeCount {...lines} />}
          </span>
        ))}
        {!results.length && <Summary of={summaryOf(t, steps)} plain />}
      </span>
      {marksOf(t, steps).map(({ text, isBad }) => (
        <span key={text} className={classes(styles.wrong, isBad && 'red')}>
          {text}
        </span>
      ))}
    </>
  );
}
