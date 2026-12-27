import { useT } from '@verbaly/react';
import {
  GitMerge,
  LoaderCircle,
  type LucideIcon,
  MessageCircleOff,
  Pencil,
  SquareTerminal,
  Undo2,
} from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Dialog } from '@lacrax/components/ui/Dialog';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Message, type RewindCheck, type Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { fileName, formatMoment, shorten } from '@lacrax/utils/format';
import { explain, type Problem, toProblem } from '@lacrax/utils/problems';
import { isActive, isClosed, pullName } from '@lacrax/utils/tasks';
import { commandsSince, commentsOn } from '@lacrax/utils/turns';
import styles from './RewindDialog.module.css';

const LONGEST = 160;

// What going back to before a message does, and what it leaves as it is. Nothing of it is lost.
export function RewindDialog({
  task,
  message,
  messages,
  rewind,
  onClose,
}: {
  task: Task;
  // The one that the person goes back to.
  message: Message;
  messages: Message[];
  rewind: (turn: string) => Promise<void>;
  onClose: () => void;
}) {
  const app = useApp();
  const t = useT();
  const turn = message.turn!;
  const check = useLoad(`${task.id} ${turn} ${task.since}`, () => api.checkRewind(task.id, turn));
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<Problem>();
  const isAtWork = isActive(task);
  const go = async () => {
    setBusy(true);
    try {
      await rewind(turn);
      onClose();
    } catch (e) {
      setFailed(toProblem(e));
      setBusy(false);
    }
  };
  const problem = failed ?? check.error;
  return (
    <Dialog
      name={t`Go back to before this message?`}
      width={520}
      onClose={onClose}
      actions={
        <>
          <Button variant="quiet" onClick={onClose}>
            {check.error ? t`Close` : t`Cancel`}
          </Button>
          {!check.error && (
            <Button variant="primary" disabled={busy || !check.data} onClick={() => void go()}>
              {failed ? t`Try again` : isAtWork ? t`Stop and go back` : t`Go back`}
            </Button>
          )}
        </>
      }
    >
      <blockquote className={styles.message}>
        <span className="selectable">
          {shorten(message.text, LONGEST) || commentsOn(t, message.comments.length)}
        </span>
        {message.asked_at > 0 && <time>{formatMoment(message.asked_at)}</time>}
      </blockquote>
      {problem && (
        <p className={styles.problem} role="alert">
          {explain(t, problem)}
        </p>
      )}
      {check.data ? (
        <What
          task={task}
          who={whoDoes(app, task)}
          check={check.data}
          commands={commandsSince(messages, message)}
        />
      ) : (
        !check.error && (
          <Skeleton name={t`Looking at what would change…`}>
            <Lines of={5} />
          </Skeleton>
        )
      )}
    </Dialog>
  );
}

const NAMED = 4;

function Names({ of, short = fileName }: { of: string[]; short?: (name: string) => string }) {
  const t = useT();
  const more = of.length - NAMED;
  return (
    <>
      {of.slice(0, NAMED).map((name, i) => (
        <span key={name}>
          {i > 0 && ', '}
          <code>{short(name)}</code>
        </span>
      ))}
      {more > 0 && ` ${t`and ${more} more`}`}
    </>
  );
}

function Row({
  icon: Icon,
  title,
  children,
}: {
  icon: LucideIcon;
  title: string;
  children: ReactNode;
}) {
  return (
    <li>
      <Icon size={16} aria-hidden />
      <div>
        <p className={styles.title}>{title}</p>
        <p className="muted">{children}</p>
      </div>
    </li>
  );
}

function What({
  task,
  who,
  check: { gone, back, own },
  commands,
}: {
  task: Task;
  who: string;
  check: RewindCheck;
  commands: string[];
}) {
  const t = useT();
  const { merged_into, pull_request } = task;
  const [files, pull] = [gone.length + back.length, pullName(pull_request)];
  const ran = commands.length;
  return (
    <ul className={styles.what}>
      {isActive(task) && (
        <Row icon={LoaderCircle} title={t`${who} is at work, and stops`}>
          {t`What it has done of this message is put aside with the rest.`}
        </Row>
      )}
      <Row
        icon={Undo2}
        title={
          files
            ? t`{${files} | one: # file goes back to how it was | other: # files go back to how they were}`
            : t`The files stay as they are`
        }
      >
        {!files && t`None has changed since this message.`}
        {gone.length > 0 && (
          <>
            {t`{${gone.length} | one: Goes away: | other: Go away:}`} <Names of={gone} />.{' '}
          </>
        )}
        {back.length > 0 && (
          <>
            {t`{${back.length} | one: Comes back: | other: Come back:}`} <Names of={back} />.
          </>
        )}
      </Row>
      {own.length > 0 && (
        <Row icon={Pencil} title={t`What you changed is put aside too`}>
          {t`You touched this in the copy after ${who} finished:`} <Names of={own} />.{' '}
          {t`It is kept, and it comes back if you recover it.`}
        </Row>
      )}
      {(merged_into || pull_request) && (
        <Row
          icon={GitMerge}
          title={
            merged_into
              ? t`What you already merged into ${merged_into} stays`
              : t`What you already uploaded stays`
          }
        >
          {merged_into && `${t`Your folder is not touched.`} `}
          {pull_request && t`The PR ${pull} does not change until you press “Upload the new work”.`}
        </Row>
      )}
      <Row
        icon={MessageCircleOff}
        title={
          isClosed(task)
            ? t`The task opens again, and ${who} forgets what came after`
            : t`${who} forgets what came after`
        }
      >
        {t`Your message goes back to the box for you to change it. The rest is put aside in the conversation, and you can recover it.`}
      </Row>
      <Row
        icon={SquareTerminal}
        title={
          ran
            ? t`{${ran} | one: What # command did outside of those files stays | other: What # commands did outside of those files stays}`
            : t`What git ignores stays`
        }
      >
        {ran > 0 && (
          <>
            <Names of={commands} short={(line) => shorten(line, 40)} />.{' '}
          </>
        )}
        {ran > 0
          ? t`What git ignores stays too, such as node_modules and .env.`
          : t`Such as node_modules and .env.`}
      </Row>
    </ul>
  );
}
