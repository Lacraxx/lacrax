import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Bone } from '@lacrax/components/ui/Skeleton';
import { TaskChecks } from '@lacrax/features/task/check/TaskChecks';
import { useTaskChecks } from '@lacrax/features/task/check/useTaskChecks';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import type { FileChange } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { Card, type Parts } from './Card';
import styles from './Finished.module.css';

const SHOWN = 6;

// Its work is over: what changed, in words and by files, how it was checked and what to do now.
export function Finished({
  task,
  answer,
  changes,
  openChanges,
  goBack,
}: Parts & {
  changes?: FileChange[];
  openChanges: (path?: string) => void;
  goBack?: () => void;
}) {
  const app = useApp();
  const t = useT();
  const { busy, close, reply } = answer;
  const checks = useTaskChecks(task);
  const { failed } = checks;
  const who = whoDoes(app, task);
  const changed = task.decision?.changed;
  // Their place is there before they come: they would push the buttons from under a click.
  const many = changes?.length ?? task.files;
  const more = many - SHOWN;
  const failing = failed.length;
  const seeChanges = (many || task.files) > 0 && (
    <Button onClick={() => openChanges()}>{t`See the changes`}</Button>
  );
  const done = (
    <Button variant={failing ? 'quiet' : 'decide'} disabled={busy} onClick={() => close(true)}>
      {t`Mark as done`}
    </Button>
  );
  return (
    <Card
      answer={answer}
      title={
        failing
          ? t`{${failing} | one: It finished, but a check fails | other: It finished, but # checks fail}`
          : t`It finished. Do you take it as good?`
      }
      actions={
        <>
          {failing ? (
            <>
              <Button variant="primary" disabled={busy} onClick={() => reply(checks.toFix())}>
                {t`Ask it to fix it`}
              </Button>
              {seeChanges}
              {done}
            </>
          ) : (
            <>
              {done}
              {seeChanges}
            </>
          )}
          {goBack && (
            <Button variant="quiet" disabled={busy} onClick={goBack}>
              {t`Go back to how it was`}
            </Button>
          )}
        </>
      }
      foot={
        many > 0 && t`Everything happened in a copy. Your folder stays as it is until you merge it.`
      }
    >
      {changed && (
        <p className={classes(styles.phrase, 'selectable')}>
          {changed} <span className="muted">{t`Summed up by ${who}.`}</span>
        </p>
      )}
      {many > 0 && (
        <ul className={styles.files} aria-busy={!changes}>
          {changes
            ? changes.slice(0, SHOWN).map(({ path, added, removed }) => (
                <li key={path}>
                  <button type="button" className="code truncate" onClick={() => openChanges(path)}>
                    {path}
                  </button>
                  <ChangeCount added={added} removed={removed} />
                </li>
              ))
            : Array.from({ length: Math.min(many, SHOWN) }, (_, i) => (
                <li key={i}>
                  <Bone width={180} />
                </li>
              ))}
          {more > 0 && (
            <li className="muted">{t`{${more} | one: # file | other: # files} more`}</li>
          )}
        </ul>
      )}
      {many > 0 && <TaskChecks task={task} who={who} checks={checks} changes={changes} />}
    </Card>
  );
}
