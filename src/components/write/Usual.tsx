import { useT } from '@verbaly/react';
import { Face } from '@lacrax/components/who/Face';
import type { Agent } from '@lacrax/lib/api';
import styles from './Usual.module.css';

// Before anything is chosen: this changes one task, and never the agent.
export function OnlyHere({ agent, inChat }: { agent: Agent; inChat?: boolean }) {
  const t = useT();
  const { name } = agent;
  return (
    <p className={styles.scope}>
      <b>{inChat ? t`Only for this chat.` : t`Only for this task.`}</b>{' '}
      {t`${name} does not change.`}
    </p>
  );
}

// What it is doing now goes on as it began: nobody has to wonder whether it changed.
export function Later() {
  const t = useT();
  return <p className={styles.scope}>{t`From the next message on`}</p>;
}

// Which one is of the agent: choosing it is how to go back to it.
export function Usual({ agent }: { agent: Agent }) {
  const t = useT();
  const { name } = agent;
  return (
    <span className={styles.usual}>
      <Face ai={agent.ai} seed={agent.face} size={16} />
      {t`${name}'s`}
    </span>
  );
}
