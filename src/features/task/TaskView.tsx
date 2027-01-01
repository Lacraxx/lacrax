import { useT } from '@verbaly/react';
import { useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { type BesideName, useApp } from '@lacrax/state/context';
import { Aside } from '@lacrax/components/page/Aside';
import { COVERS } from '@lacrax/components/ui/SidePanel';
import { land, receive } from '@lacrax/components/write/parting';
import { useTaskChecks } from '@lacrax/features/task/check/useTaskChecks';
import { Changes } from '@lacrax/features/task/code/Changes';
import { Conversation } from '@lacrax/features/task/conversation/Conversation';
import { Decision } from '@lacrax/features/task/decide/Decision';
import { Dock } from '@lacrax/features/task/decide/Dock';
import { useAnswer } from '@lacrax/features/task/decide/useAnswer';
import { Files } from '@lacrax/features/task/code/Files';
import { Details } from '@lacrax/features/task/details/Details';
import { RewindDialog } from '@lacrax/features/task/rewind/RewindDialog';
import { useNarrow } from '@lacrax/hooks/useNarrow';
import type { Message, Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { isBlocked } from '@lacrax/utils/tasks';
import { lastAttempt } from '@lacrax/utils/turns';
import { BesidePanel } from './BesidePanel';
import { TaskHeader } from './TaskHeader';
import { useProgress } from './useProgress';
import { useSeen } from './useSeen';
import styles from './TaskView.module.css';

// A chat, or a task with its chat, and next to it what it changed when the person wants to see it.
export function TaskView({ task }: { task: Task }) {
  const { beside, showBeside } = useApp();
  const t = useT();
  const { thread, changes, review } = useProgress(task);
  const answer = useAnswer(task, review);
  const checks = useTaskChecks(task);
  useSeen(task);
  // The message that the person is about to go back to.
  const [back, setBack] = useState<Message>();
  // Where what is next to it goes. Another one each time: it may be the same file again.
  const [start, setStart] = useState({ path: '' });
  const [widened, setWidened] = useState(false);
  const isWide = widened && !!beside && beside !== 'details';
  const [sheet, isNarrow] = useNarrow<HTMLDivElement>(COVERS);
  const opener = useRef<HTMLButtonElement>(null);
  const chat = useRef<HTMLElement>(null);
  // Just sent from where it began: what was written is still on its way here.
  const page = useRef<HTMLElement>(null);
  const isRead = !!thread.data || !!thread.error;
  useLayoutEffect(() => receive(page.current!), []);
  useLayoutEffect(() => {
    if (isRead) void land(page.current!);
  }, [isRead]);
  const show = (next: BesideName, path = '') => {
    // It opens next to the chat, however it was the last time.
    if (!beside || next === 'details') setWidened(false);
    setStart({ path });
    showBeside(next);
  };
  const openChanges = (path?: string) => show('changes', path);
  const close = () => {
    showBeside('');
    opener.current?.focus();
  };
  // Next to the chat, whoever was reviewing keeps their place. In a narrow sheet it would cover it.
  const goToChat = () => {
    flushSync(() => (isWide && !isNarrow ? setWidened(false) : showBeside('')));
    chat.current?.focus();
  };
  // Under the panel, or in another place, what it waits for is out of sight.
  const isAway = !!beside && (isWide || isNarrow) && isBlocked(task);

  return (
    <main ref={page} className={classes(styles.task, 'arrives')}>
      <TaskHeader
        task={task}
        changes={changes.last ?? []}
        opener={opener}
        isOpen={!!beside}
        onTurn={() => (beside ? close() : show('details'))}
      />
      <div ref={sheet} className={styles.sheet} data-wide={isWide || undefined}>
        <section
          ref={chat}
          className={styles.chat}
          aria-label={t`Conversation`}
          tabIndex={-1}
          hidden={isWide}
        >
          <Conversation
            task={task}
            messages={thread.data}
            error={thread.error}
            changes={changes.data ?? []}
            place={`${beside} ${isWide}`}
            openChanges={openChanges}
            openFile={(path) => show('files', path)}
            takeBack={answer.takeBack}
            goBack={setBack}
            recover={answer.recover}
            decision={
              <Decision
                key={`${task.since} ${task.decision?.id}`}
                task={task}
                answer={answer}
                checks={checks}
                openChanges={() => openChanges()}
              />
            }
          />
        </section>
        <div className={styles.foot}>
          {isAway && (
            <button type="button" className={styles.back} onClick={goToChat}>
              <i className="piece" aria-hidden />
              {t`An answer waits for you`}
            </button>
          )}
          <Dock
            task={task}
            answer={answer}
            changes={changes.data ?? []}
            attempt={lastAttempt(thread.data)}
          />
        </div>
        {beside === 'details' && (
          <Aside title={t`Details`} onClose={close} fills className={styles.beside}>
            <Details
              task={task}
              changes={changes.last}
              checks={checks}
              openChanges={openChanges}
              openFiles={() => show('files')}
            />
          </Aside>
        )}
        {beside && beside !== 'details' && (
          <BesidePanel
            task={task}
            shown={beside}
            // On coming back to the changes, the first one again.
            onShow={(next) => next !== beside && show(next)}
            hasChanges={!!changes.last?.length}
            isWide={isWide}
            onWiden={setWidened}
            onClose={close}
            className={styles.beside}
          >
            {beside === 'changes' ? (
              <Changes
                task={task}
                // Read again when its agent ends: until then, what is being read stays.
                changes={changes.last}
                error={changes.error}
                review={review}
                checks={checks}
                start={start}
                isWide={isWide}
              />
            ) : (
              <Files task={task} changes={changes.data ?? []} start={start} isWide={isWide} />
            )}
          </BesidePanel>
        )}
      </div>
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
