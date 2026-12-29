import { useT } from '@verbaly/react';
import { ArrowLeft } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type FileChange, type Task } from '@lacrax/lib/api';
import { explain } from '@lacrax/utils/problems';
import { isClosed } from '@lacrax/utils/tasks';
import { useFiles } from '@lacrax/features/task/useFiles';
import { ComingNames, Explorer } from './Explorer';
import { FilePath } from './FilePath';
import { FileTree } from './FileTree';
import { OpenFile } from './OpenFile';
import { treeOf } from './tree';

// Without the end of the last one, which is not one more.
const linesOf = (text: string) => text.replace(/\r?\n$/, '').split(/\r?\n/);

export function Files({
  task,
  changes,
  start,
  isWide,
}: {
  task: Task;
  changes: FileChange[];
  // The file that is read when there is another one. With no path, the list.
  start: { path: string };
  // With room for the list and for the file. If not, one takes the place of the other.
  isWide: boolean;
}) {
  const t = useT();
  const list = useFiles(task, changes);
  const [selected, setSelected] = useState(start.path);
  const [isReading, setReading] = useState(!!start.path);
  const [gone, setGone] = useState(start);
  if (gone !== start) {
    setGone(start);
    setSelected(start.path);
    setReading(!!start.path);
  }
  const back = useRef<HTMLButtonElement>(null);
  const names = useRef<HTMLElement>(null);
  // Only those that the person opened or closed.
  const [turned, setTurned] = useState<Record<string, boolean>>({});
  const touched = useMemo(() => new Set(changes.map((c) => c.path)), [changes]);
  const tree = useMemo(() => treeOf(list.data ?? []), [list.data]);
  // The folders of what changed start open, and those of where it begins.
  const isOpen = (folder: string) =>
    turned[folder] ?? [start, ...changes].some(({ path }) => path.startsWith(`${folder}/`));
  const change = changes.find((c) => c.path === selected);
  const file = useLoad(`${task.id} ${selected} ${change?.added} ${change?.removed}`, () =>
    selected ? api.read(task.id, selected).then(linesOf) : Promise.resolve([]),
  );
  // What was pressed leaves with its list, or with its file: the keyboard goes on in the other.
  const read = (path: string) => {
    flushSync(() => {
      setSelected(path);
      setReading(true);
    });
    back.current?.focus();
  };
  const leave = () => {
    flushSync(() => setReading(false));
    names.current?.querySelector<HTMLElement>('[aria-current="true"]')?.focus();
  };
  if (list.error)
    return (
      <EmptyState title={t`The files could not be read`}>
        <p>{explain(t, list.error)}</p>
      </EmptyState>
    );

  return (
    <Explorer
      listName={t`Project files`}
      listRef={names}
      name={t`File`}
      bar={
        selected && (
          <>
            {!isWide && (
              <IconButton ref={back} name={t`All the files`} onClick={leave}>
                <ArrowLeft size={16} />
              </IconButton>
            )}
            <FilePath path={selected} className="grow selectable" />
            <span className="muted">{t`Read only`}</span>
          </>
        )
      }
      list={
        (isWide || !isReading) &&
        (list.data ? (
          <FileTree
            nodes={tree}
            selected={selected}
            touched={touched}
            isOpen={isOpen}
            onTurn={(folder) => setTurned({ ...turned, [folder]: !isOpen(folder) })}
            onSelect={read}
          />
        ) : (
          <ComingNames name={t`Loading…`} of={8} />
        ))
      }
    >
      {selected
        ? (isWide || isReading) && <OpenFile lines={file.data} error={file.error} path={selected} />
        : isWide && (
            <EmptyState title={t`Choose a file`}>
              <p>
                {isClosed(task)
                  ? t`It is shown as the agent left it.`
                  : t`It is shown as the agent has it in its working copy.`}
              </p>
            </EmptyState>
          )}
    </Explorer>
  );
}
