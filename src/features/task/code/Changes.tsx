import { useT } from '@verbaly/react';
import { Check, MessageSquare } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { Option } from '@lacrax/components/ui/Option';
import { Segments } from '@lacrax/components/ui/Segments';
import type { FileChange, Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { fileName } from '@lacrax/utils/format';
import { explain, type Problem } from '@lacrax/utils/problems';
import { ChangeCount } from './ChangeCount';
import { ComingNames, Explorer } from './Explorer';
import { FileReview, iconOf } from './FileReview';
import { LineComment } from './LineComment';
import type { Review } from './useReview';
import styles from './Changes.module.css';

const sum = (files: FileChange[], what: 'added' | 'removed') =>
  files.reduce((all, file) => all + file[what], 0);

// All that a task changed, one file after another, for the person to go through it.
export function Changes({
  task,
  changes,
  error,
  review,
  start,
}: {
  task: Task;
  changes?: FileChange[];
  error?: Problem;
  review: Review;
  // The path of the file that it opens on. The first one, if there is none with it.
  start: string;
}) {
  const app = useApp();
  const t = useT();
  const all = useRef<HTMLDivElement>(null);
  const [current, setCurrent] = useState(start);
  const chosen = useRef('');
  const sectionOf = (path: string) =>
    [...(all.current?.children ?? [])].find(
      (x): x is HTMLElement => x instanceof HTMLElement && x.dataset.path === path,
    );
  const goTo = (path: string) => {
    chosen.current = path;
    setCurrent(path);
    sectionOf(path)?.scrollIntoView({ block: 'start' });
  };
  const isHere = !!changes?.length;
  useEffect(() => {
    if (isHere && start) sectionOf(start)?.scrollIntoView({ block: 'start' });
  }, [start, isHere]);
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
        name={t`All the changes`}
        list={<ComingNames name={t`Looking for changes…`} of={3} />}
      />
    );
  if (!changes.length && !review.unsent.length)
    return (
      <EmptyState title={t`No changes yet`}>
        <p>{t`Each file the agent changes will show up here, compared with where it started.`}</p>
      </EmptyState>
    );
  // The one at the top is the one that is being read. The last ones may never get there.
  const follow = () => {
    const page = all.current!;
    const top = page.scrollTop;
    const sections = [...page.children].filter((x) => x instanceof HTMLElement);
    const own = sectionOf(chosen.current);
    if (own && own.offsetTop >= top - 1 && own.offsetTop < top + page.clientHeight) return;
    chosen.current = '';
    const read = sections.findLast((x) => x.dataset.path && x.offsetTop <= top + 40);
    setCurrent(read?.dataset.path ?? '');
  };
  const [seen, many] = [changes.filter(review.isSeen).length, changes.length];
  // Until the person goes somewhere, the first one that is left to see.
  const open =
    changes.find((x) => x.path === current) ?? changes.find((x) => !review.isSeen(x)) ?? changes[0];
  const unsent = review.comments.filter((x) => x.delivery === 'unsent');
  // Its file is again as it was at the start, and it still has not been sent.
  const astray = unsent.filter((x) => !changes.some(({ path }) => path === x.comment.path));
  return (
    <Explorer
      listName={t`Changed files`}
      name={t`All the changes`}
      bar={
        <>
          <span className={styles.seen}>
            <b>{t`${seen} of ${many}`}</b> {t`seen`}
          </span>
          <span className={styles.seen}>
            <ChangeCount added={sum(changes, 'added')} removed={sum(changes, 'removed')} />
          </span>
          <span className="muted grow truncate">{t`Compared with the start of the task`}</span>
          <Segments
            name={t`How they are seen`}
            options={[
              ['one', t`Unified`],
              ['two', t`Two columns`],
            ]}
            chosen={app.settings.two_columns ? 'two' : 'one'}
            onChoose={(how) => app.updateSettings({ two_columns: how === 'two' })}
          />
        </>
      }
      list={changes.map((file) => {
        const Icon = iconOf(file);
        const isSeen = review.isSeen(file);
        const talks = unsent.filter((x) => x.comment.path === file.path).length;
        return (
          <Option
            key={file.path}
            dense
            tip={file.path}
            aria-current={file === open}
            onClick={() => goTo(file.path)}
          >
            {isSeen ? (
              <Check size={16} className="green" role="img" aria-label={t`Seen`} />
            ) : (
              <Icon size={16} aria-hidden />
            )}
            <span className={isSeen ? 'grow truncate muted' : 'grow truncate'}>
              {fileName(file.path)}
            </span>
            {talks > 0 && (
              <span
                className={styles.talks}
                role="img"
                aria-label={t`{${talks} | one: # comment | other: # comments}`}
              >
                <MessageSquare size={13} aria-hidden />
                {talks}
              </span>
            )}
            {file.added + file.removed > 0 && (
              <small>
                <ChangeCount added={file.added} removed={file.removed} />
              </small>
            )}
          </Option>
        );
      })}
    >
      <div ref={all} className={styles.all} tabIndex={-1} onScroll={follow}>
        {review.error && (
          <p className="red" role="alert">
            {explain(t, review.error)}
          </p>
        )}
        {astray.map((x) => (
          <div key={x.comment.id} className={styles.astray}>
            <p className="muted">
              <span className="code">{x.comment.path}</span> {t`has no changes any more.`}
            </p>
            <LineComment
              placed={x}
              who={whoDoes(app, task)}
              review={review}
              onLeave={() => all.current?.focus()}
            />
          </div>
        ))}
        {changes.map((file) => (
          <FileReview key={file.path} task={task} change={file} review={review} />
        ))}
      </div>
    </Explorer>
  );
}
