import { useT } from '@verbaly/react';
import { useMemo, useState } from 'react';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type DiffLine, type FileChange, type Task } from '@lacrax/lib/api';
import { explain } from '@lacrax/utils/problems';
import { isClosed } from '@lacrax/utils/tasks';
import { CodeLines } from './CodeLines';
import { Explorer } from './Explorer';
import { FileTree } from './FileTree';
import { treeOf } from './tree';
import styles from './Files.module.css';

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
  const text = useLoad(`${task.id} ${selected} ${change?.added} ${change?.removed}`, () =>
    selected ? api.read(task.id, selected) : Promise.resolve(''),
  );
  const lines = useMemo<DiffLine[]>(
    () =>
      (text.data ?? '')
        .replace(/\r?\n$/, '')
        .split(/\r?\n/)
        .map((l, i) => ({ sign: ' ', n: i + 1, text: l })),
    [text.data],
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
      path={selected}
      note={t`Read only`}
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
          <Skeleton name={t`Loading…`} className={styles.names}>
            <Lines of={8} />
          </Skeleton>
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
      ) : text.error ? (
        <EmptyState>{explain(t, text.error)}</EmptyState>
      ) : text.data === undefined ? (
        <Skeleton name={t`Loading…`} className={styles.code}>
          <Lines of={9} />
        </Skeleton>
      ) : (
        <CodeLines lines={lines} path={selected} />
      )}
    </Explorer>
  );
}
