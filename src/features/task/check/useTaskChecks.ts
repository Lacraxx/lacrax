import { useT } from '@verbaly/react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api, type CheckRow, type Task, type TaskChecks } from '@lacrax/lib/api';
import { endOf, standingOf } from '@lacrax/utils/checks';
import { isChat } from '@lacrax/utils/tasks';

export type Checks = ReturnType<typeof useTaskChecks>;

const NONE: TaskChecks = { is_set: false, rows: [], moved: [] };

// How the work of a task is checked, read again as it runs and as its files change.
export function useTaskChecks(task: Task) {
  const { id, project, since } = task;
  const app = useApp();
  const t = useT();
  const { data, error, refresh } = useLoad(`${id} ${since}`, async () =>
    isChat(task) ? NONE : api.taskChecks(id),
  );
  useBackendEvent<string>('checks', (of) => (of === id || of === project) && void refresh());
  // An editor may have changed a file, and then what was checked is not what there is.
  useOnFocus(refresh);
  const standing = standingOf(data?.rows ?? []);
  // Before the first one begins, every file of the folder is looked at: that takes a moment.
  const [isStarting, setStarting] = useState(false);
  const run = (rows: CheckRow[]) => {
    const commands = rows.map((r) => r.check.command);
    setStarting(true);
    void app
      .run(() => api.checkTask(id, commands))
      .then(refresh)
      .then(() => setStarting(false));
  };
  // What the agent has to know, in the words of the person: the command and what it said.
  const toFix = async () => {
    const all = standing.failed.map(async ({ check: { command } }) => {
      const said = endOf(await api.checkOutput(id, command));
      return `${t`This check fails: ${command}`}\n\n\`\`\`\n${said}\n\`\`\``;
    });
    const said = await Promise.all(all);
    return [...said, t`Fix what causes it, and leave the check itself as it is.`].join('\n\n');
  };
  return {
    ...standing,
    data,
    error,
    isStarting,
    run,
    stop: () => void app.run(() => api.stopChecks(id)),
    toFix,
  };
}
