import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { useNow } from '@lacrax/hooks/useNow';
import { api, type Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { type AiInfo, aiOf, canWork, isTwin, kindOf, nameIn, wholeName } from '@lacrax/utils/ais';
import { classes } from '@lacrax/utils/classes';
import { formatMoment } from '@lacrax/utils/format';
import { choiceIn } from '@lacrax/utils/models';
import { explain, toProblem } from '@lacrax/utils/problems';
import { isEdit, isSignedOut, requestTitle, waitsForLimit } from '@lacrax/utils/tasks';
import { limitTitle, tightest, usedOf } from '@lacrax/utils/usage';
import { CheckNews } from '@lacrax/features/task/check/CheckNews';
import type { Checks } from '@lacrax/features/task/check/useTaskChecks';
import { Card, type Parts } from './Card';
import type { Answer } from './useAnswer';
import styles from './Decision.module.css';

// What a task waits for, as the last thing of its chat: where it happened, and its box is free.
export function Decision({
  task,
  answer,
  checks,
  openChanges,
}: {
  task: Task;
  answer: Answer;
  checks: Checks;
  openChanges: () => void;
}) {
  const parts = { task, answer };
  if (waitsForLimit(task) || task.status === 'limit') return <Limit {...parts} />;
  if (task.status === 'permission') return <Permission {...parts} />;
  if (task.status === 'question') return <Question {...parts} />;
  if (task.status === 'stopped') return <Stopped {...parts} />;
  return task.status === 'idle' ? (
    <CheckNews answer={answer} task={task.id} checks={checks} openChanges={openChanges} />
  ) : null;
}

// All that is asked for. Allowing is not in orange: it should not be what calls the most.
function Permission({ task, answer }: Parts) {
  const app = useApp();
  const t = useT();
  const { busy, allow, leaveAlone, deny } = answer;
  const d = task.decision ?? {};
  return (
    <Card
      answer={answer}
      title={requestTitle(t, d, whoDoes(app, task), task.wants)}
      actions={
        <>
          <Button variant="primary" disabled={busy} onClick={allow}>
            {t`Allow`}
          </Button>
          <Button disabled={busy} onClick={deny}>
            {t`Deny`}
          </Button>
          {!d.once && (
            <Button
              variant="quiet"
              disabled={busy}
              tip={t`From now on it works alone, and asks you only before uploading, publishing or anything dangerous`}
              onClick={leaveAlone}
            >
              {t`Always allow`}
            </Button>
          )}
        </>
      }
    >
      {d.everywhere && (
        <p className={styles.scope}>{t`It changes every match in the file, not only one.`}</p>
      )}
      {d.outside && <p className={styles.scope}>{t`It runs in another folder: ${d.outside}`}</p>}
      <div
        className={classes(styles.preview, 'code selectable')}
        tabIndex={0}
        role="region"
        aria-label={t`Contents of the request`}
      >
        {isEdit(d)
          ? d.code?.split('\n').map((l, i) => (
              <div key={i} className={{ '+': 'green', '-': 'red' }[l[0]!]}>
                {l || '\u00a0'}
              </div>
            ))
          : d.code}
      </div>
      {d.leaves && (
        <p className={classes(styles.scope, 'amber')}>
          {t`It leaves your PC, and Lacrax cannot undo it.`}
        </p>
      )}
      {d.detail && <p className={classes(styles.detail, 'muted selectable')}>{d.detail}</p>}
    </Card>
  );
}

function Question({ task, answer }: Parts) {
  const { busy, reply } = answer;
  const { question, options = [] } = task.decision ?? {};
  return (
    <Card
      answer={answer}
      title={question}
      actions={
        options.length > 0 &&
        options.map((text) => (
          <Button key={text} disabled={busy} onClick={() => reply(text)}>
            {text}
          </Button>
        ))
      }
    />
  );
}

function Stopped({ task, answer }: Parts) {
  const app = useApp();
  const t = useT();
  const { busy, resume } = answer;
  const isHere = app.ais.some((ai) => ai.id === task.ai);
  const isOut = isSignedOut(task) && isHere;
  const name = nameIn(app.ais, task.ai);
  return (
    <Card
      answer={answer}
      title={isOut ? t`Your ${name} session expired` : t`The task stopped`}
      actions={
        <>
          {isOut && (
            <Button
              variant="primary"
              onClick={() =>
                void app.run(async () => {
                  if (await api.signIn(task.ai)) await aiOf(app.ais, task.ai).refresh();
                })
              }
            >
              {t`Sign in`}
            </Button>
          )}
          <Button variant={isOut ? undefined : 'primary'} disabled={busy} onClick={() => resume()}>
            {t`Resume`}
          </Button>
        </>
      }
    >
      <p className={styles.reason}>
        {isOut
          ? t`Sign in again and Lacrax sends your message by itself. Nothing was lost.`
          : explain(t, toProblem(task.decision ?? {}))}
      </p>
    </Card>
  );
}

// Its AI has no plan left: the task waits for it by itself, or the person goes on another way.
function Limit({ task, answer }: Parts) {
  const app = useApp();
  const t = useT();
  const now = useNow(60000);
  const { prompt, busy, wait, resume, tryAgain, stop } = answer;
  const name = nameIn(app.ais, task.ai);
  const limit = task.decision?.limit;
  const resets_at = limit?.resets_at ?? 0;
  const [back, start] = [formatMoment(resets_at), formatMoment(task.starts_at)];
  if (waitsForLimit(task))
    return (
      <Card
        answer={answer}
        label={t`Waiting for its plan`}
        actions={<Button onClick={stop}>{t`Stop waiting`}</Button>}
      >
        <p className="muted">
          {t`${name} has no plan left until ${start}. Then the task goes on by itself or, if Lacrax is closed, as soon as you open it.`}
        </p>
      </Card>
    );
  const isHere = app.ais.some((ai) => ai.id === task.ai);
  const canWait = resets_at > now && isHere;
  // Another one that has some left goes on now, and is told all that was said.
  const hasPlan = (ai: AiInfo) => {
    const most = tightest(ai.limits, now);
    return !most || usedOf(most, now) < 1;
  };
  const isSame = (ai: AiInfo) => kindOf(ai.id) === kindOf(task.ai);
  const spent = aiOf(app.ais, task.ai);
  const others = app.ais
    .filter((ai) => ai.id !== task.ai && canWork(ai) && hasPlan(ai) && !isTwin(ai, spent))
    // Another account of the same AI changes the least.
    .sort((a, b) => Number(isSame(b)) - Number(isSame(a)));
  const other = others[0];
  const otherName = other && wholeName(other);
  // As it is in the box, if the person has already chosen it there.
  const goOn = (ai: AiInfo) =>
    resume(prompt.ai === ai.id ? {} : choiceIn(t, ai, task, app.settings));
  return (
    <Card
      answer={answer}
      title={limitTitle(t, name, limit)}
      actions={
        <>
          {others.map((ai) => {
            const name = wholeName(ai);
            return (
              <Button
                key={ai.id}
                variant={ai === other ? 'decide' : undefined}
                disabled={busy}
                onClick={() => goOn(ai)}
              >
                {t`Go on with ${name}`}
              </Button>
            );
          })}
          {canWait && (
            <Button variant={other ? undefined : 'primary'} disabled={busy} onClick={wait}>
              {t`Wait until ${back}`}
            </Button>
          )}
          <Button
            variant={other ? 'quiet' : canWait ? undefined : 'primary'}
            disabled={busy}
            onClick={tryAgain}
          >
            {canWait ? t`Try now` : t`Resume`}
          </Button>
        </>
      }
    >
      <p className={styles.reason}>
        {others.length > 1
          ? t`What it did is saved. You can go on now with another one: first it reads the whole conversation.`
          : other
            ? t`What it did is saved. You can go on now with ${otherName}: first it reads the whole conversation.`
            : canWait
              ? t`What it did is saved. It can go on by itself when the limit is back, or you can try now with another model.`
              : t`What it did is saved. You can go on now, or try with another model.`}
      </p>
    </Card>
  );
}
