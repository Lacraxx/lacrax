import { useT } from '@verbaly/react';
import { ChevronDown } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import { Choice } from '@lacrax/components/ui/Choice';
import { Mark } from '@lacrax/components/ui/Mark';
import { Popover } from '@lacrax/components/ui/Popover';
import type { Check, When } from '@lacrax/lib/api';
import { type MarkState, whenWord } from '@lacrax/utils/checks';
import { classes } from '@lacrax/utils/classes';
import { moveFocus } from '@lacrax/utils/focus';
import styles from './CheckLine.module.css';

export function CheckLines({ children }: { children: ReactNode }) {
  return <ul className={styles.lines}>{children}</ul>;
}

// One of the checks: what it is, the command just as it runs, and when.
export function CheckLine({
  check,
  mark,
  note,
  onWhen,
}: {
  check: Check;
  // How it went the last time. Nothing: it is still only a proposal.
  mark?: MarkState;
  note: ReactNode;
  // Nothing: it is only to be read.
  onWhen?: (when: When) => void;
}) {
  return (
    <li>
      {mark && (
        <span className={styles.square}>
          <Mark state={mark} />
        </span>
      )}
      <div className="grow">
        <b>{check.name}</b>
        <code className={classes(styles.command, 'code selectable')}>{check.command}</code>
        <p className={classes(styles.note, 'muted')}>{note}</p>
      </div>
      {onWhen && <WhenMenu check={check} onChange={onWhen} />}
    </li>
  );
}

function WhenMenu({ check, onChange }: { check: Check; onChange: (when: When) => void }) {
  const t = useT();
  const { name, when, paths } = check;
  const word = whenWord(t, when, paths);
  const notes: [When, string][] = [
    ['once', t`Gets a new copy ready for the others.`],
    ['always', t`In every task that changes something.`],
    ['paths', t`Only when it has to do with it.`],
    ['asked', t`You run it with its button.`],
  ];
  return (
    <Popover
      name={t`When ${name} runs`}
      side="end"
      start="[aria-checked=true]"
      button={(opens) => (
        <Button
          variant="faint"
          className={styles.when}
          aria-label={t`When ${name} runs: ${word}`}
          tip={word}
          {...opens}
        >
          <span className="truncate">{word}</span>
          <ChevronDown size={13} aria-hidden />
        </Button>
      )}
    >
      {(close) => (
        <div
          role="menu"
          aria-label={t`When ${name} runs`}
          onKeyDown={(e) => moveFocus(e, '[role=menuitemradio]')}
        >
          {notes
            // Without places there is nothing to look at.
            .filter(([id]) => id !== 'paths' || paths.length)
            .map(([id, note]) => (
              <Choice
                key={id}
                name={whenWord(t, id, paths)}
                note={note}
                isChosen={id === when}
                onChoose={() => {
                  onChange(id);
                  close();
                }}
              />
            ))}
        </div>
      )}
    </Popover>
  );
}
