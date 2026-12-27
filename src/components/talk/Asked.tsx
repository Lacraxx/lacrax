import { useT } from '@verbaly/react';
import { Image } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import { AttachedList } from '@lacrax/components/write/AttachedList';
import type { Attached, Comment } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { commentsOn, hasColumns } from '@lacrax/utils/turns';
import styles from './Asked.module.css';

const LINES = 10;
const LETTERS = 700;

// What the person said, on their side of a conversation.
export function Asked({
  text,
  images = 0,
  attached = [],
  comments = [],
  openFile,
  waits,
  near,
  children,
}: {
  text: string;
  images?: number;
  attached?: Attached[];
  // What they said of some lines of the changes.
  comments?: Comment[];
  // To where that file is, if it can still be seen.
  openFile?: (path: string) => (() => void) | undefined;
  // Nobody has read it yet.
  waits?: boolean;
  // When it was, and what can be done with it. It shows up with the mouse over it, or the focus.
  near?: ReactNode;
  children?: ReactNode;
}) {
  const t = useT();
  const [isWhole, setWhole] = useState(false);
  const isLong = text.split('\n').length > LINES || text.length > LETTERS;
  return (
    <div className={styles.asked}>
      <h2 className="visually-hidden">{t`You`}</h2>
      {near && <div className={styles.near}>{near}</div>}
      <div className={styles.bubble} data-waits={waits || undefined}>
        {text && (
          <div className={classes(styles.words, 'selectable', isLong && !isWhole && styles.cut)}>
            {text.split(/(\n{2,})/).map((part, i) =>
              hasColumns(part) ? (
                <span key={i} className="code">
                  {part}
                </span>
              ) : (
                part
              ),
            )}
          </div>
        )}
        {isLong && (
          <Button
            variant="faint"
            className={styles.more}
            aria-expanded={isWhole}
            onClick={() => setWhole(!isWhole)}
          >
            {isWhole ? t`See less` : t`See the whole message`}
          </Button>
        )}
        <Said comments={comments} openFile={openFile} />
        {images > 0 && (
          <small className={classes(styles.images, 'row muted')}>
            <Image size={14} aria-hidden />
            {t`{${images} | one: # image attached | other: # images attached}`}
          </small>
        )}
        <AttachedList attached={attached} className={styles.attached} />
        {children}
      </div>
    </div>
  );
}

function Said({
  comments,
  openFile,
}: {
  comments: Comment[];
  openFile?: (path: string) => (() => void) | undefined;
}) {
  const t = useT();
  if (!comments.length) return null;
  return (
    <div className={styles.comments}>
      <p>{commentsOn(t, comments.length)}</p>
      <ul>
        {comments.map(({ id, path, line, words }) => {
          const place = t`${path}, line ${line}`;
          const open = openFile?.(path);
          return (
            <li key={id}>
              {open ? (
                <button type="button" className={classes(styles.place, 'code')} onClick={open}>
                  {place}
                </button>
              ) : (
                <span className="code muted">{place}</span>
              )}
              <p className={classes(styles.words, 'selectable')}>{words}</p>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
