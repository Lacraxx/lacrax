import { useT } from '@verbaly/react';
import type { Ref } from 'react';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { Ring } from '@lacrax/components/ui/Ring';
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
      <Ring used={share} size={17} className={classes(task.is_compacting && 'spin')} />
    </IconButton>
  );
}
