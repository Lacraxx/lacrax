import { useT } from '@verbaly/react';
import { Check, Plus } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useDraft } from '@lacrax/hooks/useDraft';
import type { ToAvoid as Avoided } from '@lacrax/lib/api';
import { hasPhrase, withoutPhrase, withPhrase } from '@lacrax/utils/phrases';
import { Working } from '@lacrax/components/talk/Working';
import { AskIcon } from './AskIcon';
import { useWords } from './useWords';
import { WordsNote } from './WordsNote';
import styles from './ToAvoid.module.css';

// After going back: what that attempt did, for the person to say what they do not want again.
export function ToAvoid({
  task,
  aside,
  text,
  onChange,
}: {
  task: string;
  // Which attempt it is about: another one has its own.
  aside: string;
  // What the person is about to ask for, where what they choose is written.
  text: string;
  onChange: (text: string) => void;
}) {
  const t = useT();
  const [all, keep] = useDraft<Avoided[] | null>(`avoid ${aside}`, null);
  const row = useRef<HTMLDivElement>(null);
  const hadFocus = useRef(false);
  const writing = useWords(
    task,
    'avoid',
    (words) => {
      hadFocus.current = !!row.current?.contains(document.activeElement);
      keep(words.avoid);
    },
    aside,
  );
  // What was pressed is gone. Whoever went on writing in the box is not taken out of it.
  useEffect(() => {
    if (!hadFocus.current) return;
    hadFocus.current = false;
    (row.current?.querySelector('button') ?? row.current)?.focus();
  }, [all]);
  if (all?.length)
    return (
      <div ref={row} className={styles.row} role="group" aria-label={t`I do not want it to:`}>
        <span className="muted" aria-hidden>
          {t`I do not want it to:`}
        </span>
        {all.map(({ did, without }) => {
          const isOn = hasPhrase(text, without);
          const Icon = isOn ? Check : Plus;
          return (
            <button
              key={without}
              type="button"
              className={styles.one}
              aria-pressed={isOn}
              onClick={() => onChange((isOn ? withoutPhrase : withPhrase)(text, without))}
            >
              <Icon size={13} aria-hidden />
              {did}
            </button>
          );
        })}
      </div>
    );
  const { isWriting, since, problem, by } = writing;
  const { name } = by;
  return (
    <div ref={row} tabIndex={-1} className={styles.row}>
      <div className="grow">
        {isWriting ? (
          <Working since={since}>{t`${name} is looking at what it did…`}</Working>
        ) : problem || !by.isReady ? (
          <WordsNote writing={writing} />
        ) : (
          <p className="muted" role="status">
            {all
              ? t`It did nothing that stands out.`
              : t`Anything of the attempt before that you do not want?`}
          </p>
        )}
      </div>
      {!all && <AskIcon name={t`Propose what to avoid`} writing={writing} />}
    </div>
  );
}
