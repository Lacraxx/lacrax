import { useT } from '@verbaly/react';
import { ArrowsToAxisDashedHorizontal } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import type { Message, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { compactedLine } from '@lacrax/utils/context';
import { Happened } from './Happened';
import styles from './Compacted.module.css';

// From here on, its AI goes on with a summary of all that is above.
export function Compacted({ task, message }: { task: Task; message: Message }) {
  const app = useApp();
  const t = useT();
  const line = <span role="status">{compactedLine(t, whoDoes(app, task), message)}</span>;
  if (message.live)
    return (
      <p className={styles.live}>
        <Puzzle does="compact" />
        {line}
      </p>
    );
  return (
    <Happened icon={ArrowsToAxisDashedHorizontal} at={message.asked_at}>
      {line}
    </Happened>
  );
}
