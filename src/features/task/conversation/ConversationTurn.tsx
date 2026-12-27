import { useT } from '@verbaly/react';
import { ChevronRight, Copy, FileDiff, MessageCircle } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { Asked } from '@lacrax/components/talk/Asked';
import { TaskFace } from '@lacrax/components/who/TaskFace';
import { Button } from '@lacrax/components/ui/Button';
import { Working } from '@lacrax/components/talk/Working';
import type { FileChange, Status, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { formatMoment } from '@lacrax/utils/format';
import { GoBack } from '@lacrax/features/task/rewind/GoBack';
import { blocksOf, isChange, marksOf, type Step, summaryOf, type Turn } from '@lacrax/utils/turns';
import { ConversationAction, LookedAt, Summary } from './ConversationAction';
import styles from './ConversationTurn.module.css';

interface Around {
  status: Status;
  changes: FileChange[];
  // To the changes of the task, and of this file if there is one.
  openChanges: (path?: string) => void;
  // To before one of the messages of the person.
  goBack?: (message: Step) => void;
}

// What the person asked, what the agent did about it, and what it said at the end.
export function ConversationTurn({ turn, task, ...around }: { turn: Turn; task: Task } & Around) {
  const app = useApp();
  const t = useT();
  const { asked, work, answer, isLast } = turn;
  // What it read of the person halfway is one more step of its work.
  const hasActions = work.some((step) => step.kind !== 'text');
  const isAgent = !!app.agent(task.agent);
  const isWorking = isLast && around.status === 'running';
  return (
    <>
      {asked && (
        <Asked
          {...asked}
          openFile={(path) =>
            around.changes.some((x) => x.path === path) ? () => around.openChanges(path) : undefined
          }
          near={
            (asked.asked_at > 0 || asked.turn) && (
              <>
                {asked.asked_at > 0 && <time>{formatMoment(asked.asked_at)}</time>}
                {asked.turn && around.goBack && <GoBack onPress={() => around.goBack!(asked)} />}
              </>
            )
          }
        />
      )}
      {(work.length > 0 || answer || isWorking) && (
        <div className={styles.agent}>
          <TaskFace task={task} size={24} thinks={isWorking} />
          <div>
            <h2 className={styles.author}>
              {whoDoes(app, task)}
              {isAgent && <span className="muted"> {t`agent`}</span>}
            </h2>
            {hasActions ? (
              <Work turn={turn} {...around} />
            ) : (
              work.map((step) => <AgentText key={step.at}>{step.text}</AgentText>)
            )}
            {isWorking && (
              <Working since={task.since}>{work.at(-1)?.live ? t`Working…` : t`Thinking…`}</Working>
            )}
            {answer && (
              <>
                <AgentText>{answer.text}</AgentText>
                <div className={styles.foot}>
                  <Button
                    variant="faint"
                    onClick={() =>
                      void app.run(() => navigator.clipboard.writeText(answer.text), t`Copied.`)
                    }
                  >
                    <Copy size={14} aria-hidden />
                    {t`Copy`}
                  </Button>
                  {around.changes.length > 0 && work.some(isChange) && (
                    <Button variant="faint" onClick={() => around.openChanges()}>
                      <FileDiff size={14} aria-hidden />
                      {t`See the changes`}
                    </Button>
                  )}
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </>
  );
}

function Work({
  turn: { work, answer, isLast },
  status,
  changes,
  openChanges,
}: { turn: Turn } & Around) {
  const t = useT();
  // Open while it works. When it ends it stays so: nothing folds under who is reading.
  const [isOpen, setOpen] = useState(isLast && !answer);
  const row = (step: Step) => {
    if (step.kind === 'text')
      return (
        <AgentText key={step.at} className={styles.said}>
          {step.text}
        </AgentText>
      );
    if (step.kind === 'said')
      return (
        <div key={step.at} className={styles.heard}>
          <p className={classes(styles.read, 'muted')}>
            <MessageCircle size={15} aria-hidden />
            {step.waiting ? t`It did not read this message` : t`It read your message`}
          </p>
          <p className={classes(styles.words, 'selectable')}>{step.text}</p>
        </div>
      );
    const hasDiff = changes.some(({ path }) => path === step.text);
    // Codex asks for several files at once, and each one brings the same answer.
    const next = work[work.indexOf(step) + 1];
    const isToldNext = next?.denied === step.denied && next?.result === step.result;
    return (
      <ConversationAction
        key={step.at}
        step={step}
        asks={step.live && isLast && status === 'permission'}
        isToldNext={isToldNext}
        onOpenFile={hasDiff ? () => openChanges(step.text) : undefined}
      />
    );
  };
  return (
    <details className={styles.work} open={isOpen} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <ChevronRight size={15} className={styles.chevron} aria-hidden />
        <span className="grow">
          <Summary of={summaryOf(t, work)} />
        </span>
        {marksOf(t, work).map(({ text, isBad }) => (
          <span key={text} className={classes(styles.mark, isBad && 'red')}>
            {text}
          </span>
        ))}
      </summary>
      {isOpen && (
        <div className={classes(styles.steps, 'appears')}>
          {blocksOf(work).map((steps) =>
            steps.length > 1 ? (
              <LookedAt key={steps[0]!.at} steps={steps}>
                {steps.map(row)}
              </LookedAt>
            ) : (
              row(steps[0]!)
            ),
          )}
        </div>
      )}
    </details>
  );
}
