import { useT } from '@verbaly/react';
import type { CSSProperties, Ref } from 'react';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { isNearEnd } from '@lacrax/components/ui/Meter';
import type { Context, Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { shareOf } from '@lacrax/utils/context';
import styles from './ContextGauge.module.css';

// How full a conversation is, as a ring: it turns amber when its AI is about to sum it up.
export function ContextGauge({
  ref,
  task,
  full,
  isOpen,
  onTurn,
}: {
  ref: Ref<HTMLButtonElement>;
  task: Task;
  full: Context;
  // What it opens is in the same box, and it closes it too.
  isOpen: boolean;
  onTurn: () => void;
}) {
  const t = useT();
  const share = shareOf(full.used, full.limit);
  return (
    <IconButton
      ref={ref}
      name={share ? t`Context: {${share}:percent} full` : t`Context`}
      className={classes(isOpen && styles.open)}
      aria-expanded={isOpen}
      onClick={onTurn}
    >
      <i
        className={classes(
          styles.ring,
          isNearEnd(share) && styles.high,
          task.is_compacting && 'spin',
        )}
        style={{ '--used': `${share * 100}%` } as CSSProperties}
      />
    </IconButton>
  );
}
