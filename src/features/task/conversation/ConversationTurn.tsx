import { useT } from '@verbaly/react';
import { Copy, FileDiff } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { Asked } from '@lacrax/components/talk/Asked';
import type { OpenFile } from '@lacrax/components/talk/Words';
import { Button } from '@lacrax/components/ui/Button';
import type { FileChange, Status, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { formatMoment } from '@lacrax/utils/format';
import { GoBack } from '@lacrax/features/task/rewind/GoBack';
import { waitsForLimit } from '@lacrax/utils/tasks';
import { isChange, partsOf, type Step, type Turn } from '@lacrax/utils/turns';
import { Compacted } from './Compacted';
import { Signed } from './Signed';
import { Work } from './Work';
import styles from './ConversationTurn.module.css';

interface Around {
  status: Status;
  changes: FileChange[];
  // To the changes of the task, and of this file if there is one.
  openChanges: (path?: string) => void;
  openFile?: OpenFile;
  // To before one of the messages of the person.
  goBack?: (message: Step) => void;
}

// What the person asked, what the agent did about it, and what it said at the end.
export function ConversationTurn({ turn, task, ...around }: { turn: Turn; task: Task } & Around) {
  const app = useApp();
  const t = useT();
  const { asked, todos, answer, isLast } = turn;
  const { status, changes, openChanges, openFile, goBack } = around;
  const isStarting = status === 'queued' && !waitsForLimit(task);
  const isWorking = isLast && (status === 'running' || isStarting);
  const { done, now, words, isBoxed } = partsOf(turn, isWorking);
  const isTold = isBoxed || done.length > 0;
  return (
    <>
      {asked && (
        <Asked
          {...asked}
          openFile={openFile}
          near={
            (asked.asked_at > 0 || asked.turn) && (
              <>
                {asked.asked_at > 0 && <time>{formatMoment(asked.asked_at)}</time>}
                {asked.turn && goBack && <GoBack onPress={() => goBack(asked)} />}
              </>
            )
          }
        />
      )}
      {(isTold || words.length > 0 || isWorking) && (
        <h2 className="visually-hidden">{whoDoes(app, task)}</h2>
      )}
      {isTold && (
        <div className={styles.done}>
          {isBoxed ? (
            <Work
              steps={done}
              todos={todos}
              startsOpen={isLast && !answer}
              isOver={!isWorking && !(isLast && status === 'permission')}
              asks={status === 'permission'}
              who={whoDoes(app, task)}
              changes={changes}
              openChanges={openChanges}
              openFile={openFile}
            />
          ) : (
            done.map((step) =>
              step.kind === 'compacted' ? (
                <Compacted key={step.at} task={task} message={step} />
              ) : (
                <AgentText key={step.at}>{step.text}</AgentText>
              ),
            )
          )}
        </div>
      )}
      {(isWorking || words.length > 0) && (
        <Signed
          task={task}
          isLast={isLast}
          isWorking={isWorking}
          isWriting={words.length > 0}
          now={now}
        />
      )}
      {words.length > 0 && (
        <div className={styles.says}>
          {words.map((step) => (
            <AgentText key={step.at}>{step.text}</AgentText>
          ))}
          {answer && (
            <div className={classes(styles.foot, 'appears')}>
              <Button
                variant="faint"
                onClick={() =>
                  void app.run(() => navigator.clipboard.writeText(answer.text), t`Copied.`)
                }
              >
                <Copy size={14} aria-hidden />
                {t`Copy`}
              </Button>
              {changes.length > 0 && done.some(isChange) && (
                <Button variant="faint" onClick={() => openChanges()}>
                  <FileDiff size={14} aria-hidden />
                  {t`See the changes`}
                </Button>
              )}
            </div>
          )}
        </div>
      )}
    </>
  );
}
