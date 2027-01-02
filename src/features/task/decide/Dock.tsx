import { useT } from '@verbaly/react';
import { ChevronRight } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { MissingGit } from '@lacrax/components/page/MissingGit';
import { AnswerMenu } from '@lacrax/components/write/AnswerMenu';
import { Composer } from '@lacrax/components/write/Composer';
import { HowMenus } from '@lacrax/components/write/HowMenus';
import { SendButton } from '@lacrax/components/write/SendButton';
import { useContextBar } from '@lacrax/features/task/context/useContextBar';
import { ToAvoid } from '@lacrax/features/task/propose/ToAvoid';
import { type Aside, api, type FileChange, type Task } from '@lacrax/lib/api';
import { nameIn } from '@lacrax/utils/ais';
import { waitingOf } from '@lacrax/utils/lists';
import { isActive, isBlocked, isChat, isEmpty, titleOf } from '@lacrax/utils/tasks';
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
  const app = useApp();
  const t = useT();
  const { status } = task;
  const { prompt, write, canSend, unsent, busy, isWorking, send, stop } = answer;
  const dock = useRef<HTMLDivElement>(null);
  const toBox = () => dock.current?.querySelector('textarea')?.focus({ preventScroll: true });
  const context = useContextBar(task, toBox);
  // The button that decided took the focus with it. In the box, no key allows anything.
  const isFree = answer.hasDecided && !isBlocked(task);
  useEffect(() => {
    if (isFree && document.activeElement === document.body) toBox();
  }, [isFree, task.since]);
  // What was pressed is gone, or is about to: once its dialog has given the focus back.
  const { hasReturned } = answer;
  useEffect(() => {
    if (!hasReturned) return;
    const i = requestAnimationFrame(toBox);
    return () => cancelAnimationFrame(i);
  }, [hasReturned]);
  const asks = {
    queued: t`Write to it while it works`,
    running: t`Write to it while it works`,
    permission: t`Or tell it what to do instead`,
    question: t`Or answer in your own words`,
    stopped: t`Tell it how to go on, if it needs it`,
    limit: t`Tell it how to go on, if it needs it`,
    idle: isEmpty(task) ? t`Write what you need` : t`Reply, or ask for something else`,
  }[status];
  const isAsking = status === 'permission';
  const canStop = isActive(task) || task.is_compacting;
  const many = unsent.length;
  const agent = app.agent(task.agent)?.name;
  const other = nameIn(app.ais, prompt.ai);
  const isOther = prompt.ai !== task.ai && !isAsking && !isEmpty(task);
  return (
    <div ref={dock} className={styles.dock}>
      <Next task={task} isOffered={answer.hasDecided} />
      {!isChat(task) && <MissingGit />}
      <section
        className="panel"
        aria-label={t`Write to the agent`}
        aria-busy={busy}
        onKeyDown={context.onKeyDown}
      >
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
          notice={
            !isOther
              ? undefined
              : agent
                ? t`${agent} will go on with ${other}. First it reads the whole conversation.`
                : t`${other} will answer. First it reads the whole conversation.`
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
          strip={context.strip}
          instead={context.line}
          tools={
            <>
              <AnswerMenu
                task={task}
                prompt={prompt}
                isLater={isWorking || isAsking}
                onChange={write}
              />
              <HowMenus
                prompt={prompt}
                inChat={isChat(task)}
                // Its agent has its face in the other button.
                saysAi={!!agent}
                isLater={isWorking || isAsking}
                onChange={write}
              />
            </>
          }
          gauge={context.ring}
          onDictate={context.close}
          after={(send, isSpeaking) => (
            <SendButton
              name={isAsking ? t`Deny and send` : t`Send`}
              disabled={busy || !canSend}
              onClick={send}
              // While something is on its way, what was pressed is not yet something else.
              onStop={canStop && !isSpeaking && !busy ? () => void (stop(), toBox()) : undefined}
            />
          )}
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
        {t`Also waiting for you:`} <b>{title}</b>
      </span>
      <ChevronRight size={16} aria-hidden />
    </button>
  );
}
