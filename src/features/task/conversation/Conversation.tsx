import { useT } from '@verbaly/react';
import { memo, type ReactNode, useMemo } from 'react';
import { Thread } from '@lacrax/components/talk/Thread';
import type { OpenFile } from '@lacrax/components/talk/Words';
import { Bone, Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useSteady } from '@lacrax/hooks/useSteady';
import type { Aside, FileChange, Message, Task } from '@lacrax/lib/api';
import { mentions } from '@lacrax/utils/mentions';
import { explain, type Problem } from '@lacrax/utils/problems';
import { PutAside } from '@lacrax/features/task/rewind/PutAside';
import { useFiles } from '@lacrax/features/task/useFiles';
import { isActive, isBlocked, isChat } from '@lacrax/utils/tasks';
import { turnsOf } from '@lacrax/utils/turns';
import { Compacted } from './Compacted';
import { ConversationTurn } from './ConversationTurn';
import { WaitingMessage } from './WaitingMessage';
import styles from './Conversation.module.css';

// What can be done with what was said, each one from its own place in it.
interface Done {
  openChanges: (path?: string) => void;
  openFile: (path: string) => void;
  takeBack: (said: string) => void;
  goBack: (message: Message) => void;
  recover: (aside: Aside) => void;
}

const NONE: FileChange[] = [];

export function Conversation({
  task,
  messages,
  error,
  changes = NONE,
  place,
  decision,
  ...does
}: Done & {
  task: Task;
  messages?: Message[];
  error?: Problem;
  changes?: FileChange[];
  // What is next to it. With something else there, everything in it has moved.
  place: string;
  // What it waits for, where it happened. It is there also while the rest is read, or if it fails.
  decision: ReactNode;
}) {
  const t = useT();
  // Only if the person named one, or a line of it. Until they are known, it is what they wrote.
  const isNamed = useMemo(
    () =>
      !!messages?.some(
        (m) => m.comments?.length || (['user', 'said'].includes(m.kind) && mentions(m.text)),
      ),
    [messages],
  );
  const { last: files } = useFiles(task, changes, isNamed && !isChat(task));
  const there = useMemo(() => new Set(files), [files]);
  const steady = {
    openChanges: useSteady(does.openChanges),
    openFile: useSteady(does.openFile),
    takeBack: useSteady(does.takeBack),
    goBack: useSteady(does.goBack),
    recover: useSteady(does.recover),
  };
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
          <Lines of={5} />
        </Skeleton>
      )}
      {messages && (
        <Said task={task} messages={messages} changes={changes} there={there} {...steady} />
      )}
    </Thread>
  );
}

// Apart from the box under it: each letter written there is nothing to all that was said.
const Said = memo(function Said({
  task,
  messages,
  changes,
  there,
  openChanges,
  openFile,
  takeBack,
  goBack,
  recover,
}: Done & {
  task: Task;
  messages: Message[];
  changes: FileChange[];
  // Its files, by their path.
  there: Set<string>;
}) {
  // Of those that nobody has read, each one with its way back. The rest is what was said.
  const waiting = messages.filter((m) => m.waiting);
  const said = messages.filter((m) => !m.waiting);
  const toFile: OpenFile = (path) => {
    if (changes.some((x) => x.path === path)) return () => openChanges(path);
    return there.has(path) ? () => openFile(path) : undefined;
  };
  const around = { task, status: task.status, changes, openChanges, openFile: toFile };
  // Inside of what was put aside nothing can be done: first it comes back.
  const told = (of: Message[], isAside = false) =>
    turnsOf(of, isAside ? 'idle' : task.status).map((turn, i) =>
      turn.aside ? (
        <PutAside
          key={turn.aside.id}
          aside={turn.aside}
          isAtWork={isActive(task)}
          recover={isAside ? undefined : () => recover(turn.aside!)}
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
          {...(isAside ? { status: 'idle', changes: [], openFile: undefined } : { goBack })}
        />
      ),
    );
  return (
    <>
      {told(said)}
      {waiting.map((m) => (
        <WaitingMessage
          key={m.waiting}
          message={m}
          status={task.status}
          openFile={toFile}
          onTakeBack={() => takeBack(m.waiting!)}
        />
      ))}
    </>
  );
});
