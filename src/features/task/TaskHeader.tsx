import { useT } from '@verbaly/react';
import { FileDiff } from 'lucide-react';
import { type RefObject, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { ItemDots } from '@lacrax/components/page/ItemDots';
import { Button } from '@lacrax/components/ui/Button';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import type { FileChange, Task } from '@lacrax/lib/api';
import { isChat } from '@lacrax/utils/tasks';
import { TaskTitle } from './TaskTitle';
import styles from './TaskHeader.module.css';

// Where it is, what it is called and what it changed. How it goes is said where its agent is.
export function TaskHeader({
  task,
  changes,
  opener,
  isOpen,
  onTurn,
}: {
  task: Task;
  changes: FileChange[];
  // The button of what is next to the chat: open or not, and what turns it.
  opener: RefObject<HTMLButtonElement | null>;
  isOpen: boolean;
  onTurn: () => void;
}) {
  const app = useApp();
  const t = useT();
  const inChat = isChat(task);
  const project = app.project(task.project);
  const sum = (of: 'added' | 'removed') => changes.reduce((all, change) => all + change[of], 0);
  const [added, removed] = [sum('added'), sum('removed')];
  const lines = added + removed;
  // How many times it went up since it was first known.
  const [count, setCount] = useState({ lines, grew: 0 });
  if (count.lines !== lines) {
    const isMore = count.lines > 0 && lines > count.lines;
    setCount({ lines, grew: count.grew + (isMore ? 1 : 0) });
  }
  return (
    <header className={styles.header}>
      {project && (
        <>
          <button
            type="button"
            className={styles.project}
            aria-label={t`Project: ${project.name}`}
            onClick={() => app.openPlace('project', project.id)}
          >
            <span className="truncate">{project.name}</span>
          </button>
          <span className={styles.slash} aria-hidden>
            /
          </span>
        </>
      )}
      <TaskTitle task={task} />
      <span className="grow" />
      {!inChat && (
        <Button
          ref={opener}
          variant="quiet"
          className={styles.changes}
          aria-expanded={isOpen}
          onClick={onTurn}
        >
          <FileDiff size={15} aria-hidden />
          <span className={styles.word}>{t`Changes`}</span>
          {changes.length > 0 && changes.length}
          {lines > 0 && (
            <span key={count.grew} className={styles.count} data-grew={count.grew > 0 || undefined}>
              <ChangeCount added={added} removed={removed} />
            </span>
          )}
        </Button>
      )}
      <ItemDots
        item={{ kind: 'task', id: task.id, spot: 'page' }}
        name={inChat ? t`More about this chat` : t`More about this task`}
      />
    </header>
  );
}
