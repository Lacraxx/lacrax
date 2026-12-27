import { useT } from '@verbaly/react';
import { MessageSquare, X } from 'lucide-react';
import { useState } from 'react';
import { ConfirmDialog } from '@lacrax/components/page/ConfirmDialog';
import { IconButton } from '@lacrax/components/ui/IconButton';
import styles from './Comments.module.css';

// What the person said of the changes, which goes with the next message.
export function Comments({ many, forget }: { many: number; forget: () => void }) {
  const t = useT();
  const [isAsking, setAsking] = useState(false);
  return (
    <>
      <span className={styles.comments}>
        <MessageSquare size={14} className="muted" aria-hidden />
        {t`{${many} | one: # comment | other: # comments}`}
        <IconButton
          name={t`Remove the comments`}
          className={styles.remove}
          // One alone is written again. Several are not lost with a single press.
          onClick={() => (many > 1 ? setAsking(true) : forget())}
        >
          <X size={12} />
        </IconButton>
      </span>
      {isAsking && (
        <ConfirmDialog
          name={t`Remove the ${many} comments?`}
          lose={t`Remove them`}
          onLose={() => {
            setAsking(false);
            forget();
          }}
          onClose={() => setAsking(false)}
        >
          <p>{t`They were not sent, and they cannot be recovered.`}</p>
        </ConfirmDialog>
      )}
    </>
  );
}
