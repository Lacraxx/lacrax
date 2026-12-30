import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Working } from '@lacrax/components/talk/Working';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import { TaskFace } from '@lacrax/components/who/TaskFace';
import type { Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { aheadOf, startsAfter, subjectOf, verbFor } from '@lacrax/utils/tasks';
import type { Step } from '@lacrax/utils/turns';
import styles from './Signed.module.css';

// Under its work, who did it. While it goes on, what it is on now, in sight also from above.
export function Signed({
  task,
  isLast,
  isWorking,
  isWriting,
  now,
}: {
  task: Task;
  isLast: boolean;
  isWorking: boolean;
  // Its words come right under this, and they say enough of what it does.
  isWriting: boolean;
  now?: Step;
}) {
  const app = useApp();
  const t = useT();
  const isAgent = !!app.agent(task.agent);
  // By itself, in the middle of its work, or after it, because the person asked for it.
  const compacts = now?.kind === 'compacted' || (!isWorking && isLast && task.is_compacting);
  const isBusy = isWriting || !!now;
  const does = compacts ? 'compact' : !isWorking ? 'rest' : isBusy ? 'work' : 'think';
  const isWaiting = task.status === 'queued';
  const ahead = aheadOf(task, app.tasks);
  // The name is not for a screen reader: it heard it before the work, as the title of all this.
  return (
    <div className={classes(styles.signed, isWorking && styles.live)}>
      <span className={styles.icon}>
        {isAgent ? (
          <TaskFace task={task} size={28} thinks={isWorking || compacts} />
        ) : (
          <Puzzle does={does} />
        )}
      </span>
      <div className={styles.by}>
        <div className={styles.author}>
          <span aria-hidden>
            <b>{whoDoes(app, task)}</b>
            {isAgent && <span className="muted"> {t`agent`}</span>}
          </span>
          {isWorking && isWriting && <Working since={task.since}>{t`Writing…`}</Working>}
        </div>
        {isWorking && !isWriting && (
          <Working
            since={task.since}
            step={
              now &&
              !compacts && (
                <>
                  {verbFor(t, now)}
                  <span className={classes(styles.subject, 'code truncate')} data-tip={now.text}>
                    {subjectOf(now)}
                  </span>
                </>
              )
            }
          >
            {compacts
              ? t`Compacting the conversation…`
              : now
                ? t`Working…`
                : isWaiting && task.is_compacting
                  ? t`It starts once the conversation is compacted`
                  : ahead
                    ? startsAfter(t, ahead)
                    : isWaiting
                      ? t`Starting…`
                      : t`Thinking…`}
          </Working>
        )}
      </div>
    </div>
  );
}
