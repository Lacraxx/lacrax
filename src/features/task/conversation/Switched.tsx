import { useT } from '@verbaly/react';
import { ArrowRightLeft } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import type { Message, Task } from '@lacrax/lib/api';
import { nameIn } from '@lacrax/utils/ais';
import { Happened } from './Happened';

// From here on another AI answers, and what it knows of all that is above.
export function Switched({ task, message }: { task: Task; message: Message }) {
  const app = useApp();
  const t = useT();
  const name = message.by && nameIn(app.ais, message.by);
  const agent = app.agent(task.agent)?.name;
  return (
    <Happened icon={ArrowRightLeft} at={message.asked_at}>
      {agent ? t`From here on ${agent} works with ${name}.` : t`From here on ${name} answers.`}{' '}
      {message.is_cut
        ? t`It was too long to read whole: it read the last part.`
        : t`It read the whole conversation.`}
    </Happened>
  );
}
