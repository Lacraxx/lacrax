import { useT } from '@verbaly/react';
import { useState } from 'react';
import { Input } from '@lacrax/components/ui/Input';
import { AskAi } from '@lacrax/components/who/AskAi';
import type { Proposer } from '@lacrax/state/useProposer';
import styles from './Tell.module.css';

// What the person wants to be different, in their words. The AI proposes it, and nothing changes.
export function Tell({ by, project }: { by: Proposer; project: string }) {
  const t = useT();
  const [text, setText] = useState('');
  const [isSending, setSending] = useState(false);
  const asked = text.trim();
  return (
    <form
      className={styles.tell}
      onSubmit={(e) => {
        e.preventDefault();
        if (!asked || !by.isReady || isSending) return;
        setSending(true);
        void by.proposeChecks(project, asked).then(() => setSending(false));
      }}
    >
      <Input
        value={text}
        aria-label={t`Ask for a change`}
        placeholder={t`Ask for a change: “never the slow ones”`}
        onChange={(e) => setText(e.target.value)}
      />
      <AskAi
        by={by}
        type="submit"
        variant="quiet"
        className={styles.send}
        disabled={!asked || isSending}
        aria-label={t`Ask for it`}
      />
    </form>
  );
}
