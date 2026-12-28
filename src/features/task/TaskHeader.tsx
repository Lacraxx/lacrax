import { useT } from '@verbaly/react';
import { FileDiff } from 'lucide-react';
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
  openChanges,
}: {
  task: Task;
  changes: FileChange[];
  openChanges: () => void;
}) {
  const app = useApp();
  const t = useT();
  const inChat = isChat(task);
  const project = app.project(task.project);
  const sum = (of: 'added' | 'removed') => changes.reduce((all, change) => all + change[of], 0);
  const [added, removed] = [sum('added'), sum('removed')];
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
      {changes.length > 0 && (
        <Button variant="quiet" className={styles.changes} onClick={openChanges}>
          <FileDiff size={15} aria-hidden />
          <span className={styles.word}>{t`Changes`}</span>
          {changes.length}
          {(added > 0 || removed > 0) && <ChangeCount added={added} removed={removed} />}
        </Button>
      )}
      <ItemDots
        item={{ kind: 'task', id: task.id, spot: 'page' }}
        name={inChat ? t`More about this chat` : t`More about this task`}
      />
    </header>
  );
}
