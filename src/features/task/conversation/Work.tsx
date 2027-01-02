import { useT } from '@verbaly/react';
import { ArrowsToAxisDashedHorizontal, ChevronRight, Merge, MessageCircle } from 'lucide-react';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { type OpenFile, Words } from '@lacrax/components/talk/Words';
import type { FileChange, Todo } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { compactedLine } from '@lacrax/utils/context';
import { clashLine, listedOf, marksOf, type Step, summaryOf } from '@lacrax/utils/turns';
import { ConversationAction } from './ConversationAction';
import { TodoRow } from './TodoRow';
import styles from './Work.module.css';

export interface Around {
  // Who did it, by its name.
  who: string;
  changes: FileChange[];
  openChanges: (path?: string) => void;
  openFile?: OpenFile;
}

// What was done in a turn that is over, in one line. It opens to tell each thing.
export function Work({
  steps,
  todos,
  brief,
  isOpen,
  toggle,
  ...around
}: {
  steps: Step[];
  todos: Todo[];
  // Instead of what it did, where that is told somewhere else.
  brief?: string;
  isOpen: boolean;
  toggle: () => void;
} & Around) {
  const t = useT();
  const [many, done] = [todos.length, todos.filter((x) => x.state === 'done').length];
  const counted =
    many > 0 &&
    (done === many
      ? t`{${many} | one: # task done | other: # tasks done}`
      : t`{${many} | one: ${done} of # task | other: ${done} of # tasks}`);
  const summary = brief ?? summaryOf(t, steps);
  const { before, parts } = listedOf(steps, todos);
  return (
    <div className={styles.work}>
      <button type="button" className={styles.line} aria-expanded={isOpen} onClick={toggle}>
        <span>{[counted, summary].filter(Boolean).join('. ')}</span>
        {marksOf(t, steps)
          // Open, its own line already says it.
          .filter(({ isInside }) => !isInside || !isOpen)
          .map(({ text, isBad }) => (
            <span key={text} className={classes(styles.mark, isBad && 'red')}>
              {text}
            </span>
          ))}
        <ChevronRight size={14} aria-hidden />
      </button>
      {isOpen && (
        <div className="appears">
          <Steps of={before} {...around} />
          {many > 0 && <Plan parts={parts} isOver {...around} />}
        </div>
      )}
    </div>
  );
}

// The list that its AI made, with what came of each part.
export function Plan({
  parts,
  isOver,
  className,
  ...around
}: { parts: { todo: Todo; steps: Step[] }[]; isOver: boolean; className?: string } & Around) {
  const t = useT();
  return (
    <ul className={className} aria-label={t`Its tasks`}>
      {parts.map(({ todo, steps }) => (
        <TodoRow key={todo.id} todo={todo} steps={steps} isOver={isOver}>
          <Steps of={steps} {...around} />
        </TodoRow>
      ))}
    </ul>
  );
}

// One after another, each one with its words.
export function Steps({
  of: steps,
  className,
  ...around
}: { of: Step[]; className?: string } & Around) {
  const { who, changes, openChanges, openFile } = around;
  const t = useT();
  const row = (step: Step, i: number) => {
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
    const next = steps[i + 1];
    const isToldNext = next?.denied === step.denied && next?.result === step.result;
    return (
      <ConversationAction
        key={step.at}
        step={step}
        isToldNext={isToldNext}
        onOpenFile={hasDiff ? () => openChanges(step.text) : undefined}
      />
    );
  };
  if (!steps.length) return null;
  return <div className={classes(styles.steps, className)}>{steps.map(row)}</div>;
}
