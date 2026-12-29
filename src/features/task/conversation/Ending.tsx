import { useT } from '@verbaly/react';
import { Check, CircleSlash } from 'lucide-react';
import type { Task } from '@lacrax/lib/api';
import { isClosed } from '@lacrax/utils/tasks';
import { Happened } from './Happened';

// How the person left it, as one more line of what happened.
export function Ending({ task }: { task: Task }) {
  const t = useT();
  if (!isClosed(task)) return null;
  const isDone = task.status === 'done';
  return (
    <Happened icon={isDone ? Check : CircleSlash} at={task.since}>
      {task.discarded
        ? t`You discarded its work`
        : isDone
          ? t`You marked it as done`
          : t`You cancelled it`}
    </Happened>
  );
}
