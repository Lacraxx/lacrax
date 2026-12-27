import { useT } from '@verbaly/react';
import { Copy } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Input } from '@lacrax/components/ui/Input';
import { useDraft } from '@lacrax/hooks/useDraft';
import { AskIcon } from '@lacrax/features/task/propose/AskIcon';
import { useWords } from '@lacrax/features/task/propose/useWords';
import { WordsNote } from '@lacrax/features/task/propose/WordsNote';
import styles from './CommitMessage.module.css';

interface Written {
  text: string;
  // What there was when an AI filled it in.
  before?: string;
}

// For the commit that the person makes in their editor. Lacrax never makes it.
export function CommitMessage({ task }: { task: string }) {
  const app = useApp();
  const t = useT();
  const [{ text, before }, write] = useDraft<Written>(`commit ${task}`, { text: '' });
  const writing = useWords(task, 'commit', ({ title }) => write({ text: title, before: text }));
  return (
    <div className={styles.message}>
      <div className={styles.line}>
        <Input
          aria-label={t`Commit message`}
          placeholder={t`Commit message`}
          className="code"
          value={text}
          onChange={(e) => write({ text: e.target.value, before })}
          end={
            <AskIcon
              name={t`Propose the message`}
              writing={writing}
              undo={before === undefined ? undefined : () => write({ text: before })}
            />
          }
        />
        <Button
          disabled={!text.trim()}
          onClick={() => void app.run(() => navigator.clipboard.writeText(text.trim()), t`Copied.`)}
        >
          <Copy size={14} aria-hidden />
          {t`Copy`}
        </Button>
      </div>
      <WordsNote writing={writing} />
    </div>
  );
}
