import { useT } from '@verbaly/react';
import { Asked } from '@lacrax/components/talk/Asked';
import { Button } from '@lacrax/components/ui/Button';
import type { Message, Status } from '@lacrax/lib/api';
import styles from './WaitingMessage.module.css';

// What the person wrote while it works, until it is read: only then it is part of the chat.
export function WaitingMessage({
  message: { text, images, attached, comments },
  status,
  onTakeBack,
}: {
  message: Message;
  status: Status;
  onTakeBack: () => void;
}) {
  const t = useT();
  // Only with nothing else in it, it is read between two steps.
  const hasMore = images + attached.length + comments.length > 0;
  return (
    <Asked text={text} images={images} attached={attached} comments={comments} waits>
      <small className={styles.when}>
        {status === 'question' || status === 'stopped' || status === 'limit'
          ? t`It goes with the next thing you send`
          : hasMore
            ? t`It reads it when it finishes`
            : t`It reads it when this step ends`}
        <Button variant="faint" onClick={onTakeBack}>
          {t`Remove`}
        </Button>
      </small>
    </Asked>
  );
}
