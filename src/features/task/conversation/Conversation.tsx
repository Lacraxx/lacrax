import { useT } from '@verbaly/react';
import type { ReactNode } from 'react';
import { Thread } from '@lacrax/components/talk/Thread';
import { Bone, Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import type { Aside, FileChange, Message, Task } from '@lacrax/lib/api';
import { explain, type Problem } from '@lacrax/utils/problems';
import { PutAside } from '@lacrax/features/task/rewind/PutAside';
import { isActive, isBlocked } from '@lacrax/utils/tasks';
import { turnsOf } from '@lacrax/utils/turns';
import { Compacted } from './Compacted';
import { ConversationTurn } from './ConversationTurn';
import { Ending } from './Ending';
import { WaitingMessage } from './WaitingMessage';
import styles from './Conversation.module.css';

export function Conversation({
  task,
  messages,
  error,
  changes,
  place,
  openChanges,
  takeBack,
  goBack,
  recover,
  decision,
}: {
  task: Task;
  messages?: Message[];
  error?: Problem;
  changes: FileChange[];
  // What is next to it. With something else there, everything in it has moved.
  place: string;
  openChanges: (path?: string) => void;
  takeBack: (said: string) => void;
  goBack: (message: Message) => void;
  recover: (aside: Aside) => void;
  // What it waits for, where it happened. It is there also while the rest is read, or if it fails.
  decision: ReactNode;
}) {
  const t = useT();
  // Of those that nobody has read, each one with its way back. The rest is what was said.
  const waiting = messages?.filter((m) => m.waiting) ?? [];
  const said = messages?.filter((m) => !m.waiting);
  const around = { task, status: task.status, changes, openChanges };
  // Inside of what was put aside nothing can be done: first it comes back.
  const told = (of: Message[], isAside = false) =>
    turnsOf(of, isAside ? 'review' : task.status).map((turn, i) =>
      turn.aside ? (
        <PutAside
          key={turn.aside.id}
          aside={turn.aside}
          isAtWork={isActive(task)}
          recover={isAside || task.discarded ? undefined : () => recover(turn.aside!)}
        >
          {told(turn.aside.messages, true)}
        </PutAside>
      ) : turn.compacted ? (
        <Compacted key={i} task={task} message={turn.compacted} />
      ) : (
        <ConversationTurn
          key={i}
          turn={turn}
          {...around}
          {...(isAside ? { status: 'review', changes: [] } : { goBack })}
        />
      ),
    );
  return (
    <Thread
      news={[messages, task.status, task.decision, changes, place]}
      asked={`${task.since} ${task.decision?.id} ${place}`}
      waits={isBlocked(task)}
      decision={decision}
    >
      {error && (
        <p className="red" role="alert">
          {explain(t, error)}
        </p>
      )}
      {!messages && !error && (
        <Skeleton name={t`Loading the conversation…`} className={styles.coming}>
          <Bone width="42%" height={42} />
          <div>
            <Bone width="100%" height={38} />
          </div>
          <div>
            <Bone width={24} height={24} />
            <Lines of={4} />
          </div>
        </Skeleton>
      )}
      {said && told(said)}
      {waiting.map((m) => (
        <WaitingMessage
          key={m.waiting}
          message={m}
          status={task.status}
          onTakeBack={() => takeBack(m.waiting!)}
        />
      ))}
      {messages && <Ending task={task} />}
    </Thread>
  );
}
