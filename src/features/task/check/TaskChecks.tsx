import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { useProposer } from '@lacrax/state/useProposer';
import { AskAi } from '@lacrax/components/who/AskAi';
import { Button } from '@lacrax/components/ui/Button';
import { Mark } from '@lacrax/components/ui/Mark';
import { Bone, Skeleton } from '@lacrax/components/ui/Skeleton';
import type { FileChange, Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { fileName } from '@lacrax/utils/format';
import { explain } from '@lacrax/utils/problems';
import { CheckedRow } from './CheckedRow';
import type { Checks } from './useTaskChecks';
import styles from './TaskChecks.module.css';

// Whether what was done works: each check with how it came out, also those that did not run.
export function TaskChecks({
  task,
  who,
  checks,
  changes,
}: {
  task: Task;
  who: string;
  checks: Checks;
  changes?: FileChange[];
}) {
  const t = useT();
  const { data, error, own, due, unready, readying, isRunning, isUntouched } = checks;
  const { isStarting, run, stop } = checks;
  if (error)
    return (
      <p role="alert" className={classes(styles.checks, styles.line)}>
        {explain(t, error)}
      </p>
    );
  if (!data)
    return (
      <Skeleton name={t`Loading…`} className={classes(styles.checks, styles.line)}>
        <Bone width="45%" />
      </Skeleton>
    );
  if (!data.is_set) return <NotSet task={task} />;
  if (!own.length) return null;
  const parts = { task: task.id, isRunning, isStarting, run, stop };
  if (isUntouched && !isRunning) {
    const file = changes?.length === 1 ? fileName(changes[0]!.path) : '';
    return (
      <div className={classes(styles.checks, styles.line)}>
        <Mark state="none" />
        <p className="grow">
          <b>{t`Nothing to check.`}</b>{' '}
          <span className="muted">
            {file
              ? t`Only ${file} changed, and no check looks at it.`
              : t`No check looks at what changed.`}
          </span>
        </p>
        <Button
          variant="faint"
          disabled={isStarting}
          onClick={() => run(own.filter((r) => r.check.when !== 'asked' && !r.gone))}
        >
          {t`Check anyway`}
        </Button>
      </div>
    );
  }
  // With the copy not ready, the rest did not begin: what they would say is not there yet.
  const first = unready ?? readying;
  return (
    <section className={styles.checks} aria-label={t`Checks`}>
      <ul>
        {first && <CheckedRow {...parts} row={first} />}
        {!unready && own.map((row) => <CheckedRow key={row.check.command} {...parts} row={row} />)}
      </ul>
      {!isRunning && due.length > 0 && <Foot who={who} checks={checks} again={() => run(due)} />}
    </section>
  );
}

// What can be done with all of them at once, and what that means.
function Foot({ who, checks, again }: { who: string; checks: Checks; again: () => void }) {
  const t = useT();
  const { data, due, unready, isStarting } = checks;
  const moved = data!.moved.slice(0, 3).join(', ');
  const isAll = due.every((r) => r.state);
  const isGood = due.every((r) => r.state === 'passed');
  const isOfAgent = isGood && due.some((r) => r.by_agent);
  // Lacrax ran them all, they passed and nothing changed: there is nothing else to do.
  if (isGood && !isOfAgent) return null;
  const isAgain = isAll || !!unready || !!moved;
  return (
    <p className={styles.foot}>
      <span className="muted">
        {moved
          ? t`${moved} changed while they ran, so what they said does not count.`
          : isOfAgent
            ? t`${who} ran them, and nothing has changed since.`
            : t`It runs code that ${who} wrote.`}
      </span>
      <Button
        variant={isAgain ? 'faint' : undefined}
        className={styles.again}
        disabled={isStarting}
        onClick={again}
      >
        {isAgain ? t`Check again` : t`Check`}
      </Button>
    </p>
  );
}

function NotSet({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const by = useProposer();
  const { name } = by;
  return (
    <div className={classes(styles.checks, styles.line)}>
      <Mark state="none" />
      <b className="grow">{t`Nobody has said how this project is checked.`}</b>
      {by.isReady ? (
        <AskAi
          by={by}
          onClick={() =>
            void by
              .proposeChecks(task.project)
              .then((ok) => ok && app.openPlace('project', task.project, true))
          }
        >
          {t`Let ${name} propose it`}
        </AskAi>
      ) : (
        <Button onClick={() => app.openPlace('project', task.project, true)}>
          {t`Write it myself`}
        </Button>
      )}
    </div>
  );
}
