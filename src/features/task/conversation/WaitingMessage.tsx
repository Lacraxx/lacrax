import { useT } from '@verbaly/react';
import { Asked } from '@lacrax/components/talk/Asked';
import type { OpenFile } from '@lacrax/components/talk/Words';
import { Button } from '@lacrax/components/ui/Button';
import type { Message, Status } from '@lacrax/lib/api';
import styles from './WaitingMessage.module.css';

// What the person wrote while it works, until it is read: only then it is part of the chat.
export function WaitingMessage({
  message: { goes_next, ...message },
  status,
  openFile,
  onTakeBack,
}: {
  message: Message;
  status: Status;
  openFile: OpenFile;
  onTakeBack: () => void;
}) {
  const t = useT();
  return (
    <Asked {...message} openFile={openFile} waits>
      <small className={styles.when}>
        {status === 'question' || status === 'stopped' || status === 'limit'
          ? t`It goes with the next thing you send`
          : goes_next
            ? t`It reads it when it finishes`
            : t`It reads it when this step ends`}
        <Button variant="faint" onClick={onTakeBack}>
          {t`Remove`}
        </Button>
      </small>
    </Asked>
  );
}
