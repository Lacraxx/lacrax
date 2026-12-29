import { useT } from '@verbaly/react';
import { ChevronRight } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { Composer } from '@lacrax/components/write/Composer';
import { HowMenus } from '@lacrax/components/write/HowMenus';
import { SendButton } from '@lacrax/components/write/SendButton';
import { Button } from '@lacrax/components/ui/Button';
import { ContextGauge } from '@lacrax/features/task/context/ContextGauge';
import { MergeOffer } from '@lacrax/features/task/finish/MergeOffer';
import { ToAvoid } from '@lacrax/features/task/propose/ToAvoid';
import { type Aside, api, type FileChange, type Task } from '@lacrax/lib/api';
import { waitingOf } from '@lacrax/utils/lists';
import { hasWork, isActive, isBlocked, isChat, isClosed, titleOf } from '@lacrax/utils/tasks';
import { Comments } from './Comments';
import type { Answer } from './useAnswer';
import styles from './Dock.module.css';

// The box of a task, always the same one and always free. What is decided is in the chat.
export function Dock({
  task,
  answer,
  changes,
  attempt,
}: {
  task: Task;
  answer: Answer;
  changes: FileChange[];
  // The one that the person has just gone back from.
  attempt?: Aside;
}) {
  const t = useT();
  const { status } = task;
  const { prompt, write, canSend, unsent, busy, isWorking, send, stop } = answer;
  const dock = useRef<HTMLDivElement>(null);
  // The button that decided took the focus with it. In the box, no key allows anything.
  const isFree = answer.hasDecided && !isBlocked(task);
  useEffect(() => {
    if (isFree && document.activeElement === document.body)
      dock.current?.querySelector('textarea')?.focus({ preventScroll: true });
  }, [isFree, task.since]);
  // What was pressed is gone, or is about to: once its dialog has given the focus back.
  const { hasReturned } = answer;
  useEffect(() => {
    if (!hasReturned) return;
    const i = requestAnimationFrame(() =>
      dock.current?.querySelector('textarea')?.focus({ preventScroll: true }),
    );
    return () => cancelAnimationFrame(i);
  }, [hasReturned]);
  if (task.discarded)
    return (
      <p className={styles.gone}>
        {t`You discarded the work of this task. To try again, ask for it in a new one.`}
      </p>
    );
  const asks = {
    queued: t`Write to it while it works`,
    running: t`Write to it while it works`,
    permission: t`Or tell it what to do instead`,
    question: t`Or answer in your own words`,
    review: t`Ask for an adjustment, or go on with something else`,
    stopped: t`Tell it how to go on, if it needs it`,
    limit: t`Tell it how to go on, if it needs it`,
    idle: isChat(task) ? t`Reply, or ask for something else` : t`Write what you need`,
    done: t`Write to pick this task up again`,
    cancelled: t`Write to pick this task up again`,
  }[status];
  const isAsking = status === 'permission';
  const many = unsent.length;
  return (
    <div ref={dock} className={styles.dock}>
      {hasWork(task) && (
        <div className={styles.offer}>
          <MergeOffer task={task} />
        </div>
      )}
      <Next task={task} isOffered={answer.hasDecided} />
      <section className="panel" aria-label={t`Write to the agent`} aria-busy={busy}>
        <Composer
          prompt={prompt}
          onChange={write}
          send={send}
          label={t`Your message`}
          placeholder={
            many && !isAsking
              ? t`{${many} | one: Add something else, or send only the comment | other: Add something else, or send only the comments}`
              : asks
          }
          above={
            (attempt || many > 0) && (
              <>
                {attempt && !isWorking && (
                  <ToAvoid
                    key={attempt.id}
                    task={task.id}
                    aside={attempt.id}
                    text={prompt.text}
                    onChange={(text) => write({ ...prompt, text })}
                  />
                )}
                {many > 0 && <Comments many={many} forget={answer.forgetUnsent} />}
              </>
            )
          }
          tail={
            isAsking
              ? t`On sending it you deny this permission, and it goes on with what you tell it.`
              : undefined
          }
          onlyText={isAsking}
          files={
            isChat(task)
              ? undefined
              : {
                  of: task.id,
                  ask: () => api.files(task.id),
                  changed: changes.map((x) => x.path),
                }
          }
          tools={
            <HowMenus
              prompt={prompt}
              inChat={isChat(task)}
              saysAi
              isLater={isWorking || isAsking}
              onChange={write}
            />
          }
          after={
            <>
              <ContextGauge task={task} />
              {(isActive(task) || task.is_compacting) && (
                <Button variant="quiet" onClick={stop}>
                  {t`Stop`}
                </Button>
              )}
              <SendButton
                name={isAsking ? t`Deny and send` : t`Send`}
                disabled={busy || !canSend}
                onClick={send}
              />
            </>
          }
        />
      </section>
    </div>
  );
}

// Nobody is taken from what they were reading: the next one that waits is one press away.
function Next({ task, isOffered }: { task: Task; isOffered: boolean }) {
  const app = useApp();
  const t = useT();
  const next = waitingOf(app.tasks).find((x) => x.id !== task.id);
  if (!isOffered || !next || isBlocked(task)) return null;
  const title = titleOf(t, next);
  return (
    <button type="button" className={styles.next} onClick={() => app.openTask(next.id)}>
      <i className="piece" aria-hidden />
      <span className="truncate">
        {isClosed(task) ? t`Next:` : t`Also waiting for you:`} <b>{title}</b>
      </span>
      <ChevronRight size={16} aria-hidden />
    </button>
  );
}
