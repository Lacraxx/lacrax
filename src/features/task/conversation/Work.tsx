import { useT } from '@verbaly/react';
import { ArrowsToAxisDashedHorizontal, ChevronRight, Merge, MessageCircle } from 'lucide-react';
import { useState } from 'react';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { type OpenFile, Words } from '@lacrax/components/talk/Words';
import type { FileChange, Todo } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { compactedLine } from '@lacrax/utils/context';
import { blocksOf, clashLine, listedOf, marksOf, type Step, summaryOf } from '@lacrax/utils/turns';
import { ConversationAction, LookedAt, Summary } from './ConversationAction';
import { TodoRow } from './TodoRow';
import styles from './Work.module.css';

interface Around {
  // What is live waits for the person to allow it.
  asks: boolean;
  // Who did it, by its name.
  who: string;
  changes: FileChange[];
  openChanges: (path?: string) => void;
  openFile?: OpenFile;
}

// What was done in a turn, in a box. With a list, by the parts of it.
export function Work({
  steps,
  todos,
  startsOpen,
  isOver,
  ...around
}: { steps: Step[]; todos: Todo[]; startsOpen: boolean; isOver: boolean } & Around) {
  const t = useT();
  // Open while it works. When it ends it stays so: nothing folds under who is reading.
  const [isOpen, setOpen] = useState(startsOpen);
  const isListed = todos.length > 0;
  const [many, done] = [todos.length, todos.filter((x) => x.state === 'done').length];
  const { before, parts } = listedOf(steps, todos);
  return (
    <details className={styles.work} open={isOpen} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <ChevronRight size={15} className={styles.chevron} aria-hidden />
        <span className="grow">
          {isListed && (
            <b>
              {isOver && done === many
                ? t`{${many} | one: # task done | other: # tasks done}`
                : t`{${many} | one: ${done} of # task | other: ${done} of # tasks}`}
            </b>
          )}
          {isListed && !isOpen && steps.length > 0 && '. '}
          {(!isListed || !isOpen) && <Summary of={summaryOf(t, steps)} />}
        </span>
        {marksOf(t, steps)
          // Open, its own line already says it.
          .filter(({ isInside }) => !isInside || !isOpen)
          .map(({ text, isBad }) => (
            <span key={text} className={classes(styles.mark, isBad && 'red')}>
              {text}
            </span>
          ))}
      </summary>
      {isOpen && (
        <div className={classes(styles.steps, 'appears')}>
          <Steps of={before} {...around} />
          {isListed && (
            <ul aria-label={t`Its tasks`}>
              {parts.map(({ todo, steps }) => (
                <TodoRow key={todo.id} todo={todo} steps={steps} isOver={isOver}>
                  <Steps of={steps} {...around} />
                </TodoRow>
              ))}
            </ul>
          )}
        </div>
      )}
    </details>
  );
}

// One after another. What it only looked at in a row, in one line.
function Steps({ of: steps, ...around }: { of: Step[] } & Around) {
  const { asks, who, changes, openChanges, openFile } = around;
  const t = useT();
  const row = (step: Step) => {
    if (step.kind === 'text')
      return (
        <AgentText key={step.at} className={styles.said}>
          {step.text}
        </AgentText>
      );
    if (step.kind === 'compacted')
      return (
        <div key={step.at} className={styles.heard}>
          <p className={classes(styles.read, 'muted')}>
            <ArrowsToAxisDashedHorizontal size={15} aria-hidden />
            {compactedLine(t, who, step)}
          </p>
        </div>
      );
    if (step.kind === 'clash')
      return (
        <div key={step.at} className={styles.heard}>
          <p className={classes(styles.read, 'muted')}>
            <Merge size={15} aria-hidden />
            {clashLine(t, step)}
          </p>
        </div>
      );
    if (step.kind === 'said')
      return (
        <div key={step.at} className={styles.heard}>
          <p className={classes(styles.read, 'muted')}>
            <MessageCircle size={15} aria-hidden />
            {step.waiting ? t`It did not read this message` : t`It read your message`}
          </p>
          <p className={classes(styles.words, 'selectable')}>
            <Words text={step.text} openFile={openFile} />
          </p>
        </div>
      );
    const hasDiff = changes.some(({ path }) => path === step.text);
    // Codex asks for several files at once, and each one brings the same answer.
    const next = steps[steps.indexOf(step) + 1];
    const isToldNext = next?.denied === step.denied && next?.result === step.result;
    return (
      <ConversationAction
        key={step.at}
        step={step}
        asks={step.live && asks}
        isToldNext={isToldNext}
        onOpenFile={hasDiff ? () => openChanges(step.text) : undefined}
      />
    );
  };
  return blocksOf(steps).map((block) =>
    block.length > 1 ? (
      <LookedAt key={block[0]!.at} steps={block}>
        {block.map(row)}
      </LookedAt>
    ) : (
      row(block[0]!)
    ),
  );
}
