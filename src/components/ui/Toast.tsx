import { Check, LoaderCircle, TriangleAlert } from 'lucide-react';
import { type ReactNode, useLayoutEffect, useRef } from 'react';
import { classes } from '@lacrax/utils/classes';
import { farewell } from '@lacrax/utils/farewell';
import styles from './Toast.module.css';

export interface Said {
  title: string;
  about: ReactNode;
  // It is still going on, or it went wrong. Otherwise, it is done.
  tone?: 'busy' | 'bad';
  // What can be done about it.
  action?: ReactNode;
}

const ICONS = { busy: LoaderCircle, bad: TriangleAlert, done: Check };

// What happens where the person is not looking. Its holder decides where, and for how long.
export function Toast({ className, said }: { className?: string; said?: Said | null }) {
  return (
    <div className={classes(styles.toast, className)} role="status" data-id="corner">
      {said && <Card key={said.title} {...said} />}
    </div>
  );
}

function Card({ title, about, tone, action }: Said) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const own = ref.current!;
    return () => farewell(own);
  }, []);
  const Icon = ICONS[tone ?? 'done'];
  return (
    <div ref={ref} className={classes(styles.card, 'arrives')}>
      <Icon
        size={16}
        aria-hidden
        className={{ busy: 'blue spin', bad: 'red', done: undefined }[tone ?? 'done']}
      />
      <p className="grow">
        <b>{title}</b>
        <small>{about}</small>
      </p>
      {action}
    </div>
  );
}
