import { useT } from '@verbaly/react';
import { CopyButton } from '@lacrax/components/talk/CopyButton';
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
        <CopyButton text={text.trim()} disabled={!text.trim()} />
      </div>
      <WordsNote writing={writing} />
    </div>
  );
}
