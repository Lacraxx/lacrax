import { useT } from '@verbaly/react';
import { type CSSProperties, useState } from 'react';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { isNearEnd } from '@lacrax/components/ui/Meter';
import { Popover } from '@lacrax/components/ui/Popover';
import type { Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { formatAmount } from '@lacrax/utils/format';
import { isClosed } from '@lacrax/utils/tasks';
import { ContextPanel } from './ContextPanel';
import { useFullness } from './useFullness';
import styles from './ContextGauge.module.css';

// How full a conversation is, as a ring: it turns amber when its AI is about to sum it up.
export function ContextGauge({ task }: { task: Task }) {
  const t = useT();
  const full = useFullness(task);
  // What fills it is asked for each time it opens: its AI takes a second to say it.
  const [isOpen, setOpen] = useState(false);
  if (!full || isClosed(task)) return null;
  const { used, limit } = full;
  const share = limit ? Math.min(1, used / limit) : 0;
  const [now, near] = [formatAmount(t, used), formatAmount(t, limit)];
  const name = t`Context`;
  return (
    <Popover
      name={name}
      side="end"
      className={styles.panel}
      onClosed={() => setOpen(false)}
      button={(opens) => (
        <IconButton
          name={used && limit ? t`Context: ${now} of ${near}` : name}
          {...opens}
          onClick={() => setOpen(true)}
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
      )}
    >
      {(close) => isOpen && <ContextPanel task={task} full={full} close={close} />}
    </Popover>
  );
}
