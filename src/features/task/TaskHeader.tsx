import { useT } from '@verbaly/react';
import { CodeXml } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { ItemDots } from '@lacrax/components/page/ItemDots';
import { TaskFace } from '@lacrax/components/who/TaskFace';
import { Button } from '@lacrax/components/ui/Button';
import { api, type Task } from '@lacrax/lib/api';
import { aiNames } from '@lacrax/utils/ais';
import { classes } from '@lacrax/utils/classes';
import { editorName } from '@lacrax/utils/editors';
import { effortNameOf } from '@lacrax/utils/models';
import { isChat, isClosed, modelName, statusLabels } from '@lacrax/utils/tasks';
import { StatusIcon } from './StatusIcon';
import { TaskTitle } from './TaskTitle';
import styles from './TaskHeader.module.css';

// What a task is called, how it is and who does it, with what can be done with it.
export function TaskHeader({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const inChat = isChat(task);
  // A closed one has no copy to open: its work is in its branch.
  const hasCopy = !inChat && !isClosed(task);
  const editor = editorName(app.settings);
  const openIn = t`Open in ${editor}`;
  return (
    <header className={classes(styles.header, inChat && styles.alone)}>
      <TaskFace task={task} />
      <div className="grow">
        <TaskTitle task={task} />
        <p className={styles.about}>
          <span className={styles.status}>
            <StatusIcon status={task.status} />
            {statusLabels(t)[task.status]}
          </span>
          <span className="truncate muted">
            <Who task={task} />
          </span>
        </p>
      </div>
      {hasCopy && (
        <Button
          aria-label={openIn}
          tip={openIn}
          onClick={() => void app.run(() => api.openEditor(task.id))}
        >
          <CodeXml size={16} aria-hidden />
          <span className={styles.editor}>{openIn}</span>
        </Button>
      )}
      <ItemDots
        item={{ kind: 'task', id: task.id, spot: 'page' }}
        name={inChat ? t`More about this chat` : t`More about this task`}
      />
    </header>
  );
}

// An agent or an AI alone, with which model and where, in one line.
function Who({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const agent = app.agent(task.agent);
  const ai = aiNames[task.ai];
  const works = [modelName(t, task), effortNameOf(t, app.ais, task)].filter(Boolean).join(' ');
  const project = app.project(task.project)?.name ?? '';
  if (agent)
    return isChat(task)
      ? t`${agent.name}, your agent, with ${works}, with no project`
      : t`${agent.name}, your agent, with ${works}, in ${project}`;
  return isChat(task)
    ? t`${ai}, without an agent, with ${works}, with no project`
    : t`${ai}, without an agent, with ${works}, in ${project}`;
}
