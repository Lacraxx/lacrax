import { useT } from '@verbaly/react';
import { FileText } from 'lucide-react';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { Option } from '@lacrax/components/ui/Option';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type FileChange, type Task } from '@lacrax/lib/api';
import { fileName } from '@lacrax/utils/format';
import { explain, type Problem } from '@lacrax/utils/problems';
import { ChangeCount } from './ChangeCount';
import { ComingNames, Explorer } from './Explorer';
import { OpenFile } from './OpenFile';

export function Changes({
  task,
  changes,
  error,
  selected,
  onSelect,
}: {
  task: Task;
  changes?: FileChange[];
  error?: Problem;
  // The path of the file that is open. The first one, if there is none with it.
  selected: string;
  onSelect: (path: string) => void;
}) {
  const t = useT();
  const current = changes?.find((c) => c.path === selected) ?? changes?.[0];
  const key = current ? `${task.id} ${current.path} ${current.added} ${current.removed}` : '';
  const diff = useLoad(key, () =>
    current ? api.diff(task.id, current.path) : Promise.resolve([]),
  );
  if (error)
    return (
      <EmptyState title={t`The changes could not be read`}>
        <p>{explain(t, error)}</p>
      </EmptyState>
    );
  if (!changes)
    return (
      <Explorer
        listName={t`Changed files`}
        name={t`Changes in the file`}
        note=""
        list={<ComingNames name={t`Looking for changes…`} of={3} />}
      />
    );
  if (!current)
    return (
      <EmptyState title={t`No changes yet`}>
        <p>{t`Each file the agent changes will show up here, compared with where it started.`}</p>
      </EmptyState>
    );
  return (
    <Explorer
      listName={t`Changed files`}
      name={t`Changes in the file`}
      path={current.path}
      note={t`Compared with the start of the task`}
      list={changes.map((c) => (
        <Option
          key={c.path}
          dense
          tip={c.path}
          aria-current={c === current}
          onClick={() => onSelect(c.path)}
        >
          <FileText size={16} aria-hidden />
          <span className="grow truncate">{fileName(c.path)}</span>
          <small>
            <ChangeCount {...c} />
          </small>
        </Option>
      ))}
    >
      <OpenFile lines={diff.data} error={diff.error} path={current.path} diff />
    </Explorer>
  );
}
