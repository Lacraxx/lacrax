import { useT } from '@verbaly/react';
import type { ReactNode } from 'react';
import { useApp } from '@lacrax/state/context';
import { DecisionCard } from '@lacrax/components/talk/DecisionCard';
import { Button } from '@lacrax/components/ui/Button';
import { Bone } from '@lacrax/components/ui/Skeleton';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import { useNow } from '@lacrax/hooks/useNow';
import { api, type FileChange, type Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { aiNames } from '@lacrax/utils/ais';
import { classes } from '@lacrax/utils/classes';
import { formatMoment } from '@lacrax/utils/format';
import { explain, toProblem } from '@lacrax/utils/problems';
import { isChat, isEdit, isSignedOut, requestTitle, waitsForLimit } from '@lacrax/utils/tasks';
import { limitTitle } from '@lacrax/utils/usage';
import type { Answer } from './useAnswer';
import styles from './Decision.module.css';

// What a task waits for, as the last thing of its chat: where it happened, and its box is free.
export function Decision({
  task,
  answer,
  changes,
  openChanges,
  goBack,
}: {
  task: Task;
  answer: Answer;
  // Nothing: they are still being read.
  changes?: FileChange[];
  openChanges: (path?: string) => void;
  // To before the last message. Nothing: there is none to go back to.
  goBack?: () => void;
}) {
  const parts = { task, answer };
  if (waitsForLimit(task) || task.status === 'limit') return <Limit {...parts} />;
  if (task.status === 'permission') return <Permission {...parts} />;
  if (task.status === 'question') return <Question {...parts} />;
  if (task.status === 'stopped') return <Stopped {...parts} />;
  if (task.status === 'review')
    return <Finished {...parts} changes={changes} openChanges={openChanges} goBack={goBack} />;
  return null;
}

interface Parts {
  task: Task;
  answer: Answer;
}

// The same one for all: what is asked, what it takes to decide and the buttons that do it.
function Card({
  answer: { busy, settled },
  title,
  actions,
  label,
  children,
}: {
  answer: Answer;
  title?: ReactNode;
  actions?: ReactNode;
  // With it, it waits for something else, and not for the person.
  label?: string;
  children?: ReactNode;
}) {
  return (
    <DecisionCard
      title={title}
      about={
        <>
          {children}
          {actions && <div className={styles.actions}>{actions}</div>}
        </>
      }
      waits={!label}
      label={label}
      busy={busy}
      settled={settled}
    />
  );
}

// All that is asked for. Allowing is not in orange: it should not be what calls the most.
function Permission({ task, answer }: Parts) {
  const app = useApp();
  const t = useT();
  const { busy, allow, deny } = answer;
  const d = task.decision ?? {};
  const project = app.project(task.project)?.name;
  return (
    <Card
      answer={answer}
      title={requestTitle(t, d, whoDoes(app, task))}
      actions={
        <>
          <Button variant="primary" disabled={busy} onClick={() => allow()}>
            {t`Allow`}
          </Button>
          <Button disabled={busy} onClick={deny}>
            {t`Deny`}
          </Button>
          {d.command && (
            <Button
              variant="quiet"
              disabled={busy}
              tip={
                isChat(task)
                  ? t`Only this exact command`
                  : t`Only this exact command, in ${project}`
              }
              onClick={() => allow(true)}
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

const SHOWN = 6;

function Finished({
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
  const t = useT();
  const { busy, close } = answer;
  // Their place is there before they come: they would push the buttons from under a click.
  const many = changes?.length ?? task.files;
  const more = many - SHOWN;
  return (
    <Card
      answer={answer}
      title={t`It finished. Do you take it as good?`}
      actions={
        <>
          <Button variant="decide" disabled={busy} onClick={() => close(true)}>
            {t`Mark as done`}
          </Button>
          {(many || task.files) > 0 && (
            <Button onClick={() => openChanges()}>{t`See the changes`}</Button>
          )}
          {goBack && (
            <Button variant="quiet" disabled={busy} onClick={goBack}>
              {t`Go back to how it was`}
            </Button>
          )}
        </>
      }
    >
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
    </Card>
  );
}

function Stopped({ task, answer }: Parts) {
  const app = useApp();
  const t = useT();
  const { busy, resume } = answer;
  const isOut = isSignedOut(task);
  const name = aiNames[task.ai];
  return (
    <Card
      answer={answer}
      title={isOut ? t`Your ${name} session expired` : t`The task stopped`}
      actions={
        <>
          {isOut && (
            <Button variant="primary" onClick={() => void app.run(() => api.signIn(task.ai))}>
              {t`Sign in`}
            </Button>
          )}
          <Button variant={isOut ? undefined : 'primary'} disabled={busy} onClick={resume}>
            {t`Resume`}
          </Button>
          <CancelTask task={task} answer={answer} />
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
  const t = useT();
  const now = useNow(60000);
  const { busy, wait, resume, stop } = answer;
  const name = aiNames[task.ai];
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
  const canWait = resets_at > now;
  return (
    <Card
      answer={answer}
      title={limitTitle(t, task.ai, limit)}
      actions={
        <>
          {canWait && (
            <Button
              variant="primary"
              disabled={busy}
              onClick={() => wait(t`The task goes on by itself when ${name} is back.`)}
            >
              {t`Wait until ${back}`}
            </Button>
          )}
          <Button variant={canWait ? undefined : 'primary'} disabled={busy} onClick={resume}>
            {canWait ? t`Try now` : t`Resume`}
          </Button>
          <CancelTask task={task} answer={answer} />
        </>
      }
    >
      <p className={styles.reason}>
        {canWait
          ? t`What it did is saved. It can go on by itself when the limit is back, or you can try now with another model.`
          : t`What it did is saved. You can go on now, or try with another model.`}
      </p>
    </Card>
  );
}

// A chat has nothing to close: it is left there.
function CancelTask({ task, answer: { busy, close } }: Parts) {
  const t = useT();
  if (isChat(task)) return null;
  return (
    <Button variant="quiet" disabled={busy} onClick={() => close(false)}>
      {t`Cancel task`}
    </Button>
  );
}
