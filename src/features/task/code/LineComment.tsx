import { useT } from '@verbaly/react';
import { useState } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import type { PlacedComment } from '@lacrax/lib/api';
import { formatMoment } from '@lacrax/utils/format';
import { CommentBox } from './CommentBox';
import { CommentCard } from './CommentCard';
import type { Review } from './useReview';
import styles from './LineComment.module.css';

// What the person said of a line, under it, and what became of that line since then.
export function LineComment({
  placed: { comment, delivery, sent_at, now, is_changed },
  who,
  review,
  isAstray,
  onLeave,
}: {
  placed: PlacedComment;
  who: string;
  review: Review;
  // Its line is not among those that are seen: it says which one it was.
  isAstray?: boolean;
  // What was pressed goes away with it.
  onLeave: () => void;
}) {
  const t = useT();
  const [isEditing, setEditing] = useState(false);
  const { id, line, code, words } = comment;
  const moment = formatMoment(sent_at);
  if (isEditing)
    return (
      <CommentBox
        who={who}
        draft={`edit ${id}`}
        words={words}
        save={(next) => review.rewrite(id, next)}
        onClose={() => {
          setEditing(false);
          onLeave();
        }}
      />
    );
  const tag = {
    unsent: t`Not sent`,
    waiting: t`It reads it when it finishes`,
    sent: sent_at ? t`Sent, ${moment}` : t`Sent`,
  }[delivery];
  const title = (
    <>
      <b>{t`You`}</b>
      <span className={styles.tag} data-new={delivery === 'unsent' || undefined}>
        {tag}
      </span>
      <span className="grow" />
      {delivery === 'unsent' && (
        <>
          <Button variant="faint" onClick={() => setEditing(true)}>
            {t`Edit`}
          </Button>
          <Button
            variant="faint"
            onClick={() => {
              onLeave();
              void review.forget([id]);
            }}
          >
            {t`Remove`}
          </Button>
        </>
      )}
    </>
  );
  return (
    <CommentCard title={title} aria-label={t`Comment on line ${line}`}>
      <p className={styles.said}>{words}</p>
      {now === null ? (
        <p className={styles.note}>
          {t`It was about line ${line}, which ${who} has removed:`} <code>{code.trim()}</code>
        </p>
      ) : is_changed ? (
        <p className={styles.note}>{t`${who} changed this line afterwards.`}</p>
      ) : (
        isAstray && (
          <p className={styles.note}>
            {t`It is about line ${now}:`} <code>{code.trim()}</code>
          </p>
        )
      )}
    </CommentCard>
  );
}
