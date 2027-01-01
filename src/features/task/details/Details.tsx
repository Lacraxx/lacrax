import { useT } from '@verbaly/react';
import { Files, Folder, GitBranch, SquareTerminal } from 'lucide-react';
import type { ReactNode } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Mark } from '@lacrax/components/ui/Mark';
import { Option } from '@lacrax/components/ui/Option';
import type { Checks } from '@lacrax/features/task/check/useTaskChecks';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import { iconOf } from '@lacrax/features/task/code/FileReview';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useNow } from '@lacrax/hooks/useNow';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api, type FileChange, type Task } from '@lacrax/lib/api';
import { saidOf } from '@lacrax/utils/checks';
import { openInEditor } from '@lacrax/utils/editors';
import { fileName, formatDuration } from '@lacrax/utils/format';
import styles from './Details.module.css';

// Where a task works, what it changed and what it left running: each thing once, and here.
export function Details({
  task,
  changes,
  checks,
  openChanges,
  openFiles,
}: {
  task: Task;
  changes?: FileChange[];
  checks: Checks;
  // At this file, or at the top.
  openChanges: (path?: string) => void;
  openFiles: () => void;
}) {
  const app = useApp();
  const t = useT();
  const project = app.project(task.project);
  return (
    <div className={styles.details}>
      <Part name={t`Where it works`}>
        <Option
          tall
          tip={project?.path}
          onClick={() => void app.run(() => api.openEditor(task.id))}
        >
          <Folder size={15} aria-hidden />
          <Two name={project?.name}>{project?.path}</Two>
          <small className="muted">{openInEditor(t, app.settings)}</small>
        </Option>
        <Branch task={task} />
        <Option onClick={openFiles}>
          <Files size={15} aria-hidden />
          <span className="grow">{t`See its files`}</span>
        </Option>
      </Part>
      <Changed {...{ changes, checks, openChanges }} />
      {task.running.length > 0 && (
        <Part name={t`What is running`}>
          <RunningNow task={task} />
        </Part>
      )}
    </div>
  );
}

function Part({ name, end, children }: { name: string; end?: ReactNode; children: ReactNode }) {
  return (
    <section className={styles.part} aria-label={name}>
      <h3>
        <span className="grow">{name}</span>
        {end}
      </h3>
      {children}
    </section>
  );
}

// What something is called, and under it where it is.
const Two = ({ name, children }: { name?: ReactNode; children: ReactNode }) => (
  <span className="grow">
    <span className={styles.line}>{name}</span>
    <small className={styles.line}>{children}</small>
  </span>
);

// The one that the person has open: its agent, or an editor, may go to another one.
function Branch({ task }: { task: Task }) {
  const t = useT();
  const { project } = task;
  const { last, refresh } = useLoad(
    `${project} ${task.since}`,
    async () => (await api.projectPage(project)).branch,
    'branch',
    project,
  );
  useOnFocus(refresh);
  useBackendEvent<string>('checks', (of) => of === task.id && void refresh());
  if (!last) return null;
  return (
    <p className={styles.fact}>
      <GitBranch size={15} aria-hidden />
      <span className="visually-hidden">{t`Branch`}</span>
      <span className="grow truncate selectable">{last}</span>
    </p>
  );
}

function Changed({
  changes,
  checks,
  openChanges,
}: {
  changes?: FileChange[];
  checks: Checks;
  openChanges: (path?: string) => void;
}) {
  const t = useT();
  const sum = (of: 'added' | 'removed') => changes?.reduce((all, x) => all + x[of], 0) ?? 0;
  const [added, removed] = [sum('added'), sum('removed')];
  const said = changes?.length ? saidOf(t, checks) : undefined;
  return (
    <Part
      name={t`What it changed`}
      end={added + removed > 0 && <ChangeCount added={added} removed={removed} />}
    >
      {changes && !changes.length && <p className={styles.none}>{t`Nothing yet.`}</p>}
      {changes?.map((file) => {
        const Icon = iconOf(file);
        const folder = file.path.slice(0, -fileName(file.path).length - 1);
        return (
          <Option key={file.path} tall tip={file.path} onClick={() => openChanges(file.path)}>
            <Icon size={15} aria-hidden />
            <Two name={fileName(file.path)}>{folder}</Two>
            {file.added + file.removed > 0 && (
              <small>
                <ChangeCount added={file.added} removed={file.removed} />
              </small>
            )}
          </Option>
        );
      })}
      {said && (
        <Option onClick={() => openChanges()}>
          <span className={styles.mark}>
            <Mark state={said.mark} />
          </span>
          <span className="grow truncate">{said.words}</span>
        </Option>
      )}
    </Part>
  );
}

// It goes on after its agent has answered, until it ends or the person stops it here.
function RunningNow({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const now = useNow(60000);
  return task.running.map(({ id, command, address, since }) => {
    const line = command.split('\n', 1)[0]!;
    const time = formatDuration(t, now - since);
    return (
      <div key={id} className={styles.fact}>
        <SquareTerminal size={15} aria-hidden />
        <Two
          name={
            <span className="code" data-tip={command}>
              {line}
            </span>
          }
        >
          {address && <span className="selectable">{address}, </span>}
          {now - since < 60000 ? t`just begun` : t`for ${time}`}
        </Two>
        <Button
          variant="faint"
          aria-label={t`Stop ${line}`}
          onClick={() => void app.run(() => api.stopRunning(task.id, id))}
        >
          {t`Stop`}
        </Button>
      </div>
    );
  });
}
