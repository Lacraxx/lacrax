import { useT } from '@verbaly/react';
import { ListChecks } from 'lucide-react';
import { use, useEffect, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { Asked } from '@lacrax/components/talk/Asked';
import { CopyButton } from '@lacrax/components/talk/CopyButton';
import { Following } from '@lacrax/components/talk/following';
import type { OpenFile } from '@lacrax/components/talk/Words';
import { IconButton } from '@lacrax/components/ui/IconButton';
import type { FileChange, Status, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { isStill } from '@lacrax/utils/beats';
import { classes } from '@lacrax/utils/classes';
import { formatMoment } from '@lacrax/utils/format';
import { GoBack } from '@lacrax/features/task/rewind/GoBack';
import { waitsForLimit } from '@lacrax/utils/tasks';
import { isChange, listedOf, onlyLooked, partsOf, type Step, type Turn } from '@lacrax/utils/turns';
import { Compacted } from './Compacted';
import { Result } from './Result';
import { Switched } from './Switched';
import { Plan, Steps, Work } from './Work';
import { WorkLine } from './WorkLine';
import styles from './ConversationTurn.module.css';

// What its last piece takes to come, and the line to go with it.
const ENDS = 720;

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
  const { asked, switched, todos, answer, isLast } = turn;
  const { status, changes, openChanges, openFile, goBack } = around;
  const isStarting = status === 'queued' && !waitsForLimit(task);
  const isWorking = isLast && (status === 'running' || isStarting);
  const asks = isLast && status === 'permission';
  const isListed = todos.length > 0;
  const { done, now, words, isWriting } = partsOf(
    turn,
    isWorking ? 'works' : asks ? 'asks' : 'over',
  );
  // Another AI may have the conversation now.
  const who = whoDoes(app, { ...task, ai: asked?.by ?? task.ai });
  const own = { who, changes, openChanges, openFile };

  // The person opens what it did, and it stays so while there is more, and once it is over.
  const [isOpen, setOpen] = useState(false);
  const toggle = () => setOpen(!isOpen);
  const isFollowing = use(Following);
  const isAgent = !!app.agent(task.agent);
  const [wasWorking, setWorking] = useState(isWorking);
  const [isEnding, setEnding] = useState(false);
  if (wasWorking !== isWorking) {
    setWorking(isWorking);
    setEnding(!isWorking && !!answer && !isAgent && !isStill());
    // A list folds once it is done, but never under who went up to read it.
    if (!isWorking && isListed) setOpen(!isFollowing);
  }
  useEffect(() => {
    if (!isEnding) return;
    const i = setTimeout(() => setEnding(false), ENDS);
    return () => clearTimeout(i);
  }, [isEnding]);

  const steps = done.filter((step) => step.kind === 'action').length;
  const { before, parts } = listedOf(done, todos);
  // Summed up in the middle of saying something, and nothing else: that is its own line.
  const isOnlySummed = !isListed && done.every((x) => ['text', 'compacted'].includes(x.kind));
  const isQuiet = !isListed && onlyLooked(done);
  const hasLine = !isWorking && !isQuiet && !isOnlySummed && !(asks && isListed);
  const isLive = isWorking || isEnding;
  const inside = isListed ? before : done;
  const hasChanges = !isWorking && !asks && changes.length > 0 && done.some(isChange);
  const many = t`{${steps} | one: # step | other: # steps}`;
  return (
    <div className={classes(styles.turn, isLast && styles.last)}>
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
      {switched && <Switched task={task} message={switched} />}
      {(done.length > 0 || words || isWorking || isListed) && (
        <h2 className="visually-hidden">{who}</h2>
      )}
      {!isWorking &&
        isOnlySummed &&
        done.map((step) =>
          step.kind === 'compacted' ? (
            <Compacted key={step.at} task={task} message={step} />
          ) : (
            <AgentText key={step.at} className={styles.says}>
              {step.text}
            </AgentText>
          ),
        )}
      {isLive && (
        <WorkLine
          task={task}
          now={now}
          isWriting={isWriting}
          isEnding={isEnding ? { isReplaced: hasLine } : undefined}
          opens={isWorking && inside.length > 0 ? { isOpen, toggle } : undefined}
        />
      )}
      {isWorking && isOpen && <Steps of={inside} className={styles.within} {...own} />}
      {(isWorking || asks) && isListed && (
        <Plan
          parts={parts}
          isOver={false}
          className={classes(styles.plan, isWorking && styles.under)}
          {...own}
        />
      )}
      {hasLine && !isLive && (
        <Work
          steps={done}
          todos={todos}
          // What came of it is told at the end, and not twice.
          brief={hasChanges ? many : undefined}
          isOpen={isOpen}
          toggle={toggle}
          {...own}
        />
      )}
      {words && (
        <div className={styles.says}>
          <AgentText isWriting={isWriting}>{words.text}</AgentText>
        </div>
      )}
      {hasChanges && <Result steps={done} onOpen={() => openChanges()} />}
      {!isWorking && !asks && (answer || (isQuiet && steps > 0)) && (
        <div className={classes(styles.foot, 'appears')}>
          {answer && <CopyButton name={t`Copy`} text={answer.text} />}
          {isQuiet && steps > 0 && (
            <IconButton name={many} aria-expanded={isOpen} onClick={toggle}>
              <ListChecks size={15} />
            </IconButton>
          )}
        </div>
      )}
      {!isWorking && !asks && isQuiet && isOpen && <Steps of={done} {...own} />}
    </div>
  );
}
