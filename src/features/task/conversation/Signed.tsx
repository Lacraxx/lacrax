import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Working } from '@lacrax/components/talk/Working';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import { TaskFace } from '@lacrax/components/who/TaskFace';
import type { Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { subjectOf, verbFor } from '@lacrax/utils/tasks';
import type { Step } from '@lacrax/utils/turns';
import styles from './Signed.module.css';

// Under its work, who did it. While it goes on, what it is on now, in sight also from above.
export function Signed({
  task,
  isWorking,
  isWriting,
  now,
}: {
  task: Task;
  isWorking: boolean;
  // Its words come right under this, and they say enough of what it does.
  isWriting: boolean;
  now?: Step;
}) {
  const app = useApp();
  const t = useT();
  const isAgent = !!app.agent(task.agent);
  const isBusy = isWriting || !!now;
  // The name is not for a screen reader: it heard it before the work, as the title of all this.
  return (
    <div className={classes(styles.signed, isWorking && styles.live)}>
      <span className={styles.icon}>
        {isAgent ? (
          <TaskFace task={task} size={28} thinks={isWorking} />
        ) : (
          <Puzzle does={!isWorking ? 'rest' : isBusy ? 'work' : 'think'} />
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
              now && (
                <>
                  {verbFor(t, now)}
                  <span className={classes(styles.subject, 'code truncate')} data-tip={now.text}>
                    {subjectOf(now)}
                  </span>
                </>
              )
            }
          >
            {now ? t`Working…` : task.status === 'queued' ? t`Starting…` : t`Thinking…`}
          </Working>
        )}
      </div>
    </div>
  );
}
