import { useT } from '@verbaly/react';
import { ChevronDown, ChevronRight, FileText, FileX, Image, type LucideIcon } from 'lucide-react';
import { type ReactNode, useMemo, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useNear } from '@lacrax/hooks/useNear';
import { api, type FileChange, type PlacedComment, type Task } from '@lacrax/lib/api';
import { whoDoes } from '@lacrax/utils/agents';
import { openInEditor } from '@lacrax/utils/editors';
import { explain } from '@lacrax/utils/problems';
import { isClosed } from '@lacrax/utils/tasks';
import { ChangeCount } from './ChangeCount';
import { ComingLines } from './ComingLines';
import { DiffLines } from './DiffLines';
import { FilePath } from './FilePath';
import { LineComment } from './LineComment';
import type { Review } from './useReview';
import styles from './FileReview.module.css';

// With more than these, almost always a program wrote it.
const LONG = 1000;
const LINE = 20;
const TALLEST = 1200;
const IMAGES = /\.(png|jpe?g|gif|webp|avif|bmp|ico)$/i;

export const iconOf = ({ path, state }: FileChange): LucideIcon =>
  state === 'gone' ? FileX : IMAGES.test(path) ? Image : FileText;

// One of the files that a task changed: what is different in it, and whether the person saw it.
export function FileReview({
  task,
  change,
  review,
  isTwo,
}: {
  task: Task;
  change: FileChange;
  review: Review;
  // In two columns, before and now, if it has something of both.
  isTwo: boolean;
}) {
  const t = useT();
  const { path, state, added, removed } = change;
  const [section, isNear] = useNear<HTMLElement>();
  const isSeen = review.isSeen(change);
  // Said alone: next to the chat there is no room for more than that and its name.
  const isStale = review.isStale(change);
  // Seen, it folds. Whoever opens it again only wants to look at it.
  const [turned, setTurned] = useState<{ seen: boolean; open: boolean }>();
  const isOpen = turned?.seen === isSeen ? turned.open : !isSeen;
  const Chevron = isOpen ? ChevronDown : ChevronRight;
  const comments = useMemo(
    () => review.comments.filter((x) => x.comment.path === path),
    [review, path],
  );
  const height = Math.min((added + removed + 8) * LINE, TALLEST);
  return (
    <section ref={section} className={styles.file} aria-label={path} data-path={path}>
      <header className={styles.header}>
        <button
          type="button"
          className={styles.name}
          aria-expanded={isOpen}
          onClick={() => setTurned({ seen: isSeen, open: !isOpen })}
        >
          <Chevron size={15} className="muted" aria-hidden />
          <FilePath path={path} />
        </button>
        {state === 'new' && !isStale && <span className={styles.tag}>{t`New`}</span>}
        {isStale && (
          <span className={styles.tag} data-news>
            {t`Changed since you saw it`}
          </span>
        )}
        <span className="grow" />
        {added + removed > 0 && (
          <small className={styles.counts}>
            <ChangeCount added={added} removed={removed} />
          </small>
        )}
        <label className={styles.seen}>
          <input
            type="checkbox"
            checked={isSeen}
            onChange={(e) => void review.see(change, e.target.checked)}
          />
          {t`Seen`}
        </label>
      </header>
      {isOpen &&
        (isNear ? (
          <Body
            task={task}
            change={change}
            review={review}
            isTwo={isTwo}
            comments={comments}
            onLeave={() => section.current?.querySelector('button')?.focus()}
          />
        ) : (
          <div style={{ height }} />
        ))}
    </section>
  );
}

function Body({
  task,
  change,
  review,
  isTwo,
  comments,
  onLeave,
}: {
  task: Task;
  change: FileChange;
  review: Review;
  isTwo: boolean;
  comments: PlacedComment[];
  // A comment that goes away leaves the focus in the name of its file.
  onLeave: () => void;
}) {
  const app = useApp();
  const t = useT();
  const { path, state, added, removed, is_binary } = change;
  const [isAsked, setAsked] = useState(false);
  const who = whoDoes(app, task);
  // With no lines to be under, what was said of them goes after it.
  const said = comments.length > 0 && (
    <div className={styles.said}>
      {comments.map((x) => (
        <LineComment
          key={`${x.delivery} ${x.comment.id}`}
          placed={x}
          who={who}
          review={review}
          isAstray
          onLeave={onLeave}
        />
      ))}
    </div>
  );
  const odd = (text: string, button?: ReactNode) => {
    const Icon = iconOf(change);
    return (
      <>
        <div className={styles.odd}>
          <Icon size={16} aria-hidden />
          <p>{text}</p>
          {button}
        </div>
        {said}
      </>
    );
  };
  const show = (text: string) => (
    <Button variant="faint" onClick={() => setAsked(true)}>
      {text}
    </Button>
  );
  if (is_binary)
    return odd(
      IMAGES.test(path)
        ? t`It is an image: it has no lines to compare.`
        : t`It is not text: it has no lines to compare.`,
      state !== 'gone' && !isClosed(task) && (
        <Button variant="faint" onClick={() => void app.run(() => api.openEditor(task.id))}>
          {openInEditor(t, app.settings)}
        </Button>
      ),
    );
  if (state === 'gone' && !isAsked)
    return odd(t`${who} deleted this file.`, show(t`See what it said`));
  if (added + removed > LONG && !isAsked)
    return odd(t`It is very long, and almost always a program writes it.`, show(t`Show it anyway`));
  return (
    <Lines
      task={task}
      change={change}
      review={review}
      isTwo={isTwo}
      comments={comments}
      who={who}
      said={said}
    />
  );
}

// Read when it is about to be seen: a change can have hundreds of files.
function Lines({
  task: { id },
  change: { path, state, version, added, removed },
  review,
  isTwo,
  comments,
  who,
  said,
}: {
  task: Task;
  change: FileChange;
  review: Review;
  isTwo: boolean;
  comments: PlacedComment[];
  who: string;
  // The same comments, for when there are no lines to put them under.
  said: ReactNode;
}) {
  const t = useT();
  const key = `${id} ${path} ${version} ${added} ${removed}`;
  // While the new ones come, the ones of before: who is reading does not lose their place.
  const { last, error } = useLoad(key, () => api.diff(id, path), 'diff');
  if (!last && !error) return <ComingLines />;
  if (!last?.length || error)
    return (
      <>
        <p className={styles.odd}>
          {error ? explain(t, error) : t`It has no lines that are different.`}
        </p>
        {said}
      </>
    );
  return (
    <DiffLines
      lines={last}
      path={path}
      isTwo={isTwo && state === 'changed'}
      comments={comments}
      who={who}
      review={review}
      draft={`comment ${id} ${path}`}
    />
  );
}
