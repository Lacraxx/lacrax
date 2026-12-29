import { useT } from '@verbaly/react';
import { ArrowsToAxisDashedHorizontal } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import type { Message, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { compactedLine } from '@lacrax/utils/context';
import { Happened } from './Happened';

// From here on, its AI goes on with a summary of all that is above.
export function Compacted({ task, message }: { task: Task; message: Message }) {
  const app = useApp();
  const t = useT();
  return (
    <Happened icon={ArrowsToAxisDashedHorizontal} at={message.live ? undefined : message.asked_at}>
      <span role="status">{compactedLine(t, whoDoes(app, task), message)}</span>
    </Happened>
  );
}
