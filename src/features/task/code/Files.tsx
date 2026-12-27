import { useT } from '@verbaly/react';
import { useMemo, useState } from 'react';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type FileChange, type Task } from '@lacrax/lib/api';
import { explain } from '@lacrax/utils/problems';
import { isClosed } from '@lacrax/utils/tasks';
import { ComingNames, Explorer } from './Explorer';
import { FileTree } from './FileTree';
import { OpenFile } from './OpenFile';
import { treeOf } from './tree';

// Without the end of the last one, which is not one more.
const linesOf = (text: string) => text.replace(/\r?\n$/, '').split(/\r?\n/);

export function Files({ task, changes }: { task: Task; changes: FileChange[] }) {
  const t = useT();
  const list = useLoad(
    `${task.id} ${task.since} ${changes.length}`,
    () => api.files(task.id),
    'files',
  );
  const [selected, setSelected] = useState('');
  // Only those that the person opened or closed.
  const [turned, setTurned] = useState<Record<string, boolean>>({});
  const touched = useMemo(() => new Set(changes.map((c) => c.path)), [changes]);
  const tree = useMemo(() => treeOf(list.data ?? []), [list.data]);
  // Folders with changed files start open.
  const isOpen = (folder: string) =>
    turned[folder] ?? changes.some(({ path }) => path.startsWith(`${folder}/`));
  const change = changes.find((c) => c.path === selected);
  const file = useLoad(`${task.id} ${selected} ${change?.added} ${change?.removed}`, () =>
    selected ? api.read(task.id, selected).then(linesOf) : Promise.resolve([]),
  );
  if (list.error)
    return (
      <EmptyState title={t`The files could not be read`}>
        <p>{explain(t, list.error)}</p>
      </EmptyState>
    );

  return (
    <Explorer
      listName={t`Project files`}
      name={t`File`}
      bar={
        selected && (
          <>
            <span className="grow code selectable truncate" data-tip={selected}>
              {selected}
            </span>
            <span className="muted">{t`Read only`}</span>
          </>
        )
      }
      list={
        list.data ? (
          <FileTree
            nodes={tree}
            selected={selected}
            touched={touched}
            isOpen={isOpen}
            onTurn={(folder) => setTurned({ ...turned, [folder]: !isOpen(folder) })}
            onSelect={setSelected}
          />
        ) : (
          <ComingNames name={t`Loading…`} of={8} />
        )
      }
    >
      {!selected ? (
        <EmptyState title={t`Choose a file`}>
          <p>
            {isClosed(task)
              ? t`It is shown as the agent left it.`
              : t`It is shown as the agent has it in its working copy.`}
          </p>
        </EmptyState>
      ) : (
        <OpenFile lines={file.data} error={file.error} path={selected} />
      )}
    </Explorer>
  );
}
