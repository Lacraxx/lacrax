import { useT } from '@verbaly/react';
import { useState } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import { Mark } from '@lacrax/components/ui/Mark';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useNow } from '@lacrax/hooks/useNow';
import { api, type CheckRow } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { isOnce, listOfPaths, markOf, secondsWord } from '@lacrax/utils/checks';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import styles from './CheckedRow.module.css';

// What it needs to be believed, or why nobody ran it. In amber, what the person should look at.
function reasonOf(t: T, row: CheckRow): [words: string, isNotable?: boolean] {
  const { check, state, is_due, gone, touched } = row;
  const paths = listOfPaths(check.paths);
  if (gone) return [t`the script “${gone}” is not in package.json any more`, true];
  if (state === 'failed' && isOnce(row)) return [t`the others did not get to begin`];
  if (touched) return [t`this task changed what it runs, in ${touched}`, true];
  if (state || is_due) return [''];
  return [check.when === 'asked' ? t`only if you ask for it` : t`it did not touch ${paths}`];
}

function outcomeOf(t: T, row: CheckRow) {
  const { state, seconds, by_agent, is_due, gone } = row;
  const time = secondsWord(t, seconds);
  if (gone) return t`Not run`;
  if (state === 'passed') return by_agent ? t`Passed` : t`Passed, ${time}`;
  if (state === 'failed') return isOnce(row) ? t`It did not finish` : t`Failed, ${time}`;
  if (state === 'unfinished') return t`It did not finish`;
  if (state === 'waiting') return t`Waiting`;
  return is_due ? '' : t`Not run`;
}

export function CheckedRow({
  task,
  row,
  isRunning,
  isStarting,
  run,
  stop,
}: {
  task: string;
  row: CheckRow;
  // One of them is at it: until it ends, no other begins.
  isRunning: boolean;
  isStarting: boolean;
  run: (rows: CheckRow[]) => void;
  stop: () => void;
}) {
  const t = useT();
  const { check, state, is_due, gone, said } = row;
  const { name, command } = check;
  const [showsAll, setShowsAll] = useState(false);
  const [reason, isNotable] = reasonOf(t, row);
  const canShow = state === 'failed' || state === 'unfinished';
  const canRun = !state && !is_due && !gone && !isRunning && !isOnce(row);
  return (
    <li className={styles.row}>
      <Mark state={gone ? 'wait' : markOf(state, isOnce(row))} />
      <span className={styles.name} data-tip={command}>
        {name}
      </span>
      <span className={classes('grow truncate', isNotable ? 'amber' : 'muted')}>{reason}</span>
      {state === 'running' ? (
        <>
          <Seconds since={row.started_at} />
          <Button variant="faint" className={styles.act} onClick={stop}>
            {t`Stop`}
          </Button>
        </>
      ) : (
        <span className={styles.said}>{outcomeOf(t, row)}</span>
      )}
      {canRun && (
        <Button
          variant="faint"
          className={styles.act}
          aria-label={t`Run ${name}`}
          disabled={isStarting}
          onClick={() => run([row])}
        >
          {t`Run`}
        </Button>
      )}
      {canShow && (
        <Button
          variant="faint"
          className={styles.act}
          aria-expanded={showsAll}
          onClick={() => setShowsAll(!showsAll)}
        >
          {showsAll ? t`Hide the output` : t`See the output`}
        </Button>
      )}
      {canShow && (showsAll ? <Output task={task} row={row} /> : said && <Words>{said}</Words>)}
    </li>
  );
}

const Words = ({ children }: { children: string }) => (
  <pre className={classes(styles.output, 'code selectable')}>{children}</pre>
);

function Seconds({ since }: { since: number }) {
  const t = useT();
  const seconds = Math.max(0, Math.floor((useNow(1000) - since) / 1000));
  return <time className={styles.said}>{secondsWord(t, seconds)}</time>;
}

// All that it said, with its end in sight: that is where it tells how it went.
function Output({ task, row: { check, said, started_at } }: { task: string; row: CheckRow }) {
  const t = useT();
  const { name, command } = check;
  const { data, error } = useLoad(`${task} ${command} ${started_at}`, () =>
    api.checkOutput(task, command),
  );
  return (
    <pre
      ref={(el) => el?.scrollTo({ top: el.scrollHeight })}
      className={classes(styles.output, 'code selectable')}
      tabIndex={0}
      role="region"
      aria-label={t`Output of ${name}`}
    >
      {error ? explain(t, error) : (data ?? said)}
    </pre>
  );
}
