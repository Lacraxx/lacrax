import { useT } from '@verbaly/react';
import { ChevronRight } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Working } from '@lacrax/components/talk/Working';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import { TaskFace } from '@lacrax/components/who/TaskFace';
import type { Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { aheadOf, startsAfter } from '@lacrax/utils/tasks';
import { type Step, toldOf } from '@lacrax/utils/turns';
import styles from './WorkLine.module.css';

// Under this, nobody is waiting yet.
const LONG = 8;

// What it is on now, in one line that changes in its place. It stays in sight from above.
export function WorkLine({
  task,
  now,
  isWriting,
  isEnding,
  opens,
}: {
  task: Task;
  now?: Step;
  // Its words come right under this.
  isWriting: boolean;
  // Its last piece comes, and it goes: `isReplaced` by the line of what it did.
  isEnding?: { isReplaced: boolean };
  // What it has already done is kept in it.
  opens?: { isOpen: boolean; toggle: () => void };
}) {
  const app = useApp();
  const t = useT();
  const compacts = now?.kind === 'compacted';
  const isWaiting = task.status === 'queued';
  const ahead = aheadOf(task, app.tasks);
  const does = isEnding ? 'rest' : compacts ? 'compact' : isWriting || now ? 'work' : 'think';
  const told = now && !compacts ? toldOf(t, now) : undefined;
  const name = t`What it has done`;
  return (
    <div
      className={classes(
        styles.line,
        isEnding ? !isEnding.isReplaced && styles.leaves : styles.live,
      )}
    >
      <span className={styles.icon}>
        {app.agent(task.agent) ? (
          <TaskFace task={task} size={24} thinks={!isEnding} />
        ) : (
          <Puzzle does={does} />
        )}
      </span>
      <Working
        since={task.since}
        from={LONG}
        step={
          told && (
            <span className="truncate" data-tip={now!.text}>
              {told.words}
              {!told.isWhole && <span className={classes(styles.code, 'code')}>{told.code}</span>}…
            </span>
          )
        }
      >
        {compacts
          ? t`Compacting the conversation…`
          : isWriting || isEnding
            ? t`Writing…`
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
      {opens && (
        <button
          type="button"
          className={styles.opens}
          aria-label={name}
          aria-expanded={opens.isOpen}
          onClick={opens.toggle}
        >
          <ChevronRight size={14} aria-hidden />
        </button>
      )}
    </div>
  );
}
