import { useT } from '@verbaly/react';
import { useState } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import { TextArea } from '@lacrax/components/ui/TextArea';
import { useDraft } from '@lacrax/hooks/useDraft';
import { CommentCard } from './CommentCard';
import styles from './CommentBox.module.css';

// Where the person says something of a line. What is written stays until it is saved or left.
export function CommentBox({
  who,
  draft,
  words = '',
  save,
  onClose,
}: {
  who: string;
  // Where it is kept meanwhile.
  draft: string;
  // Those that it has already.
  words?: string;
  // False: it could not be, and it is still here to try again.
  save: (words: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const t = useT();
  const [text, write, clear] = useDraft(draft, words);
  const [busy, setBusy] = useState(false);
  const name = t`Comment for ${who}`;
  const isEmpty = !text.trim();
  const leave = () => {
    clear();
    onClose();
  };
  const keep = async () => {
    if (busy || isEmpty) return;
    setBusy(true);
    if (await save(text)) leave();
    else setBusy(false);
  };
  return (
    <CommentCard title={<b>{name}</b>}>
      <TextArea
        className={styles.words}
        aria-label={name}
        autoFocus
        rows={2}
        value={text}
        onChange={(e) => write(e.target.value)}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === 'Escape') {
            // It is for this box, and not for the panel that it is in.
            e.stopPropagation();
            leave();
          } else if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault();
            void keep();
          }
        }}
      />
      <div className={styles.foot}>
        <Button variant="quiet" onClick={leave}>
          {t`Cancel`}
        </Button>
        <Button variant="primary" disabled={busy || isEmpty} onClick={() => void keep()}>
          {t`Save`}
        </Button>
      </div>
    </CommentCard>
  );
}
