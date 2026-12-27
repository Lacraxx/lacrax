import { useT } from '@verbaly/react';
import { useState } from 'react';
import { type TabName, useApp } from '@lacrax/state/context';
import { panelOf, Tabs } from '@lacrax/components/ui/Tabs';
import { Changes } from '@lacrax/features/task/code/Changes';
import { Conversation } from '@lacrax/features/task/conversation/Conversation';
import { Decision } from '@lacrax/features/task/decide/Decision';
import { Dock } from '@lacrax/features/task/decide/Dock';
import { useAnswer } from '@lacrax/features/task/decide/useAnswer';
import { Files } from '@lacrax/features/task/code/Files';
import { RewindDialog } from '@lacrax/features/task/rewind/RewindDialog';
import type { Message, Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { isBlocked, isChat, isFinished } from '@lacrax/utils/tasks';
import { lastAsked, lastAttempt } from '@lacrax/utils/turns';
import { TaskHeader } from './TaskHeader';
import { useProgress } from './useProgress';
import { useSeen } from './useSeen';
import styles from './TaskView.module.css';

const TABS: TabName[] = ['conversation', 'changes', 'files'];

export function TaskView({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const { tab } = app;
  const tabNames = { conversation: t`Conversation`, changes: t`Changes`, files: t`Files` };
  const inChat = isChat(task);
  const { thread, changes, review } = useProgress(task);
  const answer = useAnswer(task, review);
  useSeen(task);
  // The message that the person is about to go back to.
  const [back, setBack] = useState<Message>();
  const last = lastAsked(thread.data);
  // The one that is open in the changes. On coming back to them, the first one again.
  const [file, setFile] = useState('');
  const show = (next: TabName, path = '') => {
    if (next !== tab) setFile(path);
    app.showTab(next);
  };
  // What was pressed leaves with its part, and the keyboard goes on from the tab of the new one.
  const goTo = (next: TabName, path?: string) => {
    show(next, path);
    document.getElementById(`task-${next}`)?.focus();
  };
  const openChanges = (path?: string) => goTo('changes', path);
  // In another part of it, what it waits for is out of sight.
  const isAway = !inChat && tab !== 'conversation' && (isBlocked(task) || isFinished(task));

  return (
    <main className={classes(styles.task, 'arrives')}>
      <TaskHeader task={task} />
      {!inChat && (
        <Tabs
          id="task"
          name={t`Parts of the task`}
          className={styles.tabs}
          tabs={TABS.map((id) => {
            const many = id === 'changes' && changes.data?.length;
            return [id, `${tabNames[id]}${many ? ` ${many}` : ''}`];
          })}
          chosen={tab}
          onChoose={(next) => show(next)}
        />
      )}
      <div className={styles.part} {...(!inChat && panelOf('task', tab))}>
        {tab === 'conversation' && (
          <Conversation
            task={task}
            messages={thread.data}
            error={thread.error}
            changes={changes.data ?? []}
            openChanges={openChanges}
            takeBack={answer.takeBack}
            goBack={setBack}
            recover={answer.recover}
            decision={
              <Decision
                key={`${task.since} ${task.decision?.id}`}
                task={task}
                answer={answer}
                changes={changes.data ?? (changes.error ? [] : undefined)}
                openChanges={openChanges}
                goBack={last && (() => setBack(last))}
              />
            }
          />
        )}
        {tab === 'changes' && (
          <Changes
            task={task}
            // Read again when its agent ends: until then, what is being read stays.
            changes={changes.last}
            error={changes.error}
            review={review}
            start={file}
          />
        )}
        {tab === 'files' && <Files task={task} changes={changes.data ?? []} />}
      </div>
      {isAway && (
        <button type="button" className={styles.back} onClick={() => goTo('conversation')}>
          <i className="piece" aria-hidden />
          {isBlocked(task) ? t`An answer waits for you` : t`It finished. Say if it is good`}
        </button>
      )}
      <Dock task={task} answer={answer} attempt={lastAttempt(thread.data)} />
      {back && (
        <RewindDialog
          task={task}
          message={back}
          messages={thread.data ?? []}
          rewind={answer.rewind}
          onClose={() => setBack(undefined)}
        />
      )}
    </main>
  );
}
