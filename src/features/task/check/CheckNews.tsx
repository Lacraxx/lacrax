import { useT } from '@verbaly/react';
import { Button } from '@lacrax/components/ui/Button';
import { Card } from '@lacrax/features/task/decide/Card';
import type { Answer } from '@lacrax/features/task/decide/useAnswer';
import { CheckedRow } from './CheckedRow';
import type { Checks } from './useTaskChecks';

// In the chat, only what somebody has to know: that they are running, or that one fails.
export function CheckNews({
  task,
  answer,
  checks,
  openChanges,
}: {
  task: string;
  answer: Answer;
  checks: Checks;
  openChanges: () => void;
}) {
  const t = useT();
  const { rows, failed, isRunning, isStarting, run, stop, toFix } = checks;
  const { busy, reply } = answer;
  const told = isRunning ? rows.filter(({ state }) => state) : failed;
  if (!told.length) return null;
  const many = failed.length;
  return (
    <Card
      answer={answer}
      label={t`Checks`}
      title={
        isRunning
          ? t`Checking what it did…`
          : t`{${many} | one: A check fails | other: # checks fail}`
      }
      actions={
        !isRunning && (
          <>
            <Button variant="primary" disabled={busy} onClick={() => reply(toFix())}>
              {t`Ask it to fix it`}
            </Button>
            <Button onClick={openChanges}>{t`See the changes`}</Button>
          </>
        )
      }
    >
      <ul>
        {told.map((row) => (
          <CheckedRow
            key={row.check.command}
            {...{ task, row, isRunning, isStarting, run, stop }}
          />
        ))}
      </ul>
    </Card>
  );
}
