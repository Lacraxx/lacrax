import { useT } from '@verbaly/react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Fold } from '@lacrax/components/ui/Fold';
import { useSettled } from '@lacrax/hooks/useSettled';
import { useStill } from '@lacrax/hooks/useStill';
import { api, type Check, type CheckProposal, type When } from '@lacrax/lib/api';
import type { Proposer } from '@lacrax/state/useProposer';
import { aiNames } from '@lacrax/utils/ais';
import { changesOf } from '@lacrax/utils/checks';
import { classes } from '@lacrax/utils/classes';
import { fileName } from '@lacrax/utils/format';
import { CheckLine, CheckLines } from './CheckLine';
import { Tell } from './Tell';
import styles from './Offer.module.css';

// What an AI proposes to check a project with. What is on screen when the person applies it runs.
export function Offer({
  project,
  by,
  proposal,
  onEdit,
  onAsk,
}: {
  project: string;
  by: Proposer;
  proposal: CheckProposal;
  onEdit: () => void;
  onAsk: (text: string) => void;
}) {
  const app = useApp();
  const t = useT();
  const { asked, before, note, has_tests, read } = proposal;
  const [list, setList] = useState(proposal.checks);
  const [showsAll, setShowsAll] = useState(false);
  const shown = JSON.stringify(proposal);
  const { busy, settle } = useSettled(shown, app.run);
  const { thread, isStill } = useStill(shown);
  // By what was proposed, so that a line does not leave its place when its moment is changed.
  const { changed, same, gone } = changesOf(asked ? before : [], proposal.checks);
  const [many, others, lost] = [changed.length + gone.length, same.length, gone.length];
  const who = aiNames[proposal.by];
  const files = read.slice(0, 4).map(fileName).join(', ');
  const line = (check: Check) => {
    const now = list.find((x) => x.command === check.command) ?? check;
    return (
      <CheckLine
        key={check.command}
        check={now}
        note={check.why}
        onWhen={(when: When) =>
          setList(list.map((x) => (x.command === check.command ? { ...x, when } : x)))
        }
      />
    );
  };
  const title = asked
    ? many
      ? t`{${many} | one: With what you asked, one changes | other: With what you asked, # change}`
      : t`With what you asked, nothing changes`
    : has_tests
      ? t`This is how I would check this project`
      : t`This project has no tests`;
  return (
    <div ref={thread} className={classes(styles.offer, 'appears')} role="group" aria-label={title}>
      <i className={classes('piece', styles.corner)} aria-hidden />
      <h4>{title}</h4>
      {asked && <blockquote>{asked}</blockquote>}
      {note && <p className="muted">{note}</p>}
      <CheckLines>
        {changed.map(line)}
        {gone.map((check) => (
          <CheckLine key={check.command} check={check} note={t`It goes away.`} />
        ))}
      </CheckLines>
      {asked && others > 0 && (
        <>
          <Button
            variant="faint"
            className={styles.same}
            aria-expanded={showsAll}
            onClick={() => setShowsAll(!showsAll)}
          >
            {t`{${others} | one: The other one stays the same | other: The other # stay the same}`}
          </Button>
          <Fold isOpen={showsAll}>
            <CheckLines>{same.map(line)}</CheckLines>
          </Fold>
        </>
      )}
      {list.length > 0 && (
        <p className={classes(styles.small, 'muted')}>
          {files
            ? t`${who} proposed it, with what it saw in ${files}. It runs just as it is written here.`
            : t`${who} proposed it. It runs just as it is written here.`}
        </p>
      )}
      <div
        className={styles.actions}
        // With the keyboard there is no place to miss: that click has no count.
        onClickCapture={(e) => {
          if (e.detail > 0 && !isStill()) e.stopPropagation();
        }}
      >
        {(list.length > 0 || lost > 0) && (
          <Button
            variant="decide"
            disabled={busy}
            onClick={() =>
              void settle(
                () => api.saveChecks(project, list),
                t`Applied. When a task ends, you can check it.`,
                () => {},
              )
            }
          >
            {t`Apply`}
          </Button>
        )}
        {!has_tests && !asked && (
          <Button
            onClick={() =>
              onAsk(
                t`Write the first tests of this project, for what matters the most in it, and tell me how to run them.`,
              )
            }
          >
            {t`Ask for the first tests`}
          </Button>
        )}
        <Button
          variant="quiet"
          disabled={busy}
          onClick={() =>
            void settle(
              () => api.discardChecks(project),
              '',
              () => {},
            )
          }
        >
          {t`Discard`}
        </Button>
        {!list.length && (
          <Button variant="quiet" onClick={onEdit}>
            {t`Write it myself`}
          </Button>
        )}
      </div>
      {list.length > 0 && <Tell by={by} project={project} />}
    </div>
  );
}
