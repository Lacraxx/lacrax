import { useT } from '@verbaly/react';
import { FileText } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { type Proposer, useProposer } from '@lacrax/state/useProposer';
import { Working } from '@lacrax/components/talk/Working';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { AskAi } from '@lacrax/components/who/AskAi';
import { Button } from '@lacrax/components/ui/Button';
import { Mark } from '@lacrax/components/ui/Mark';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type KnownCheck, type Looking as Look, type ProjectChecks } from '@lacrax/lib/api';
import { aiNames } from '@lacrax/utils/ais';
import { isSame, markOf, secondsWord } from '@lacrax/utils/checks';
import { explain, type Problem } from '@lacrax/utils/problems';
import { CheckLine, CheckLines } from './CheckLine';
import { EditChecks } from './EditChecks';
import { Offer } from './Offer';
import { Tell } from './Tell';
import styles from './HowChecked.module.css';

// How the work in a project is checked: an AI proposes it, and the person has the last word.
export function HowChecked({ project, onAsk }: { project: string; onAsk: (text: string) => void }) {
  const t = useT();
  const by = useProposer();
  const { data, error, refresh } = useLoad(project, () => api.projectChecks(project));
  useBackendEvent<string>('checks', (of) => of === project && void refresh());
  const [isEditing, setEditing] = useState(false);
  const [isChanging, setChanging] = useState(false);
  const parts = { project, by, onEdit: () => setEditing(true) };
  const isApplied = !!data?.list.length && !data.looking && !data.proposal && !isEditing;
  return (
    <section>
      <h3 className={styles.title}>
        {t`How it is checked`}
        {isApplied && (
          <Button
            variant="faint"
            aria-expanded={isChanging}
            onClick={() => setChanging(!isChanging)}
          >
            {t`Change`}
          </Button>
        )}
      </h3>
      {error ? (
        <p role="alert">{explain(t, error)}</p>
      ) : !data ? (
        <Skeleton name={t`Loading…`}>
          <Lines of={2} />
        </Skeleton>
      ) : data.looking ? (
        <Looking project={project} look={data.looking} />
      ) : isEditing ? (
        <EditChecks
          project={project}
          list={data.list.map((x) => x.check)}
          onClose={() => setEditing(false)}
        />
      ) : data.proposal ? (
        <Offer
          // Another proposal begins without what was chosen in the one before.
          key={JSON.stringify(data.proposal)}
          {...parts}
          proposal={data.proposal}
          onAsk={onAsk}
        />
      ) : data.list.length ? (
        <Applied {...parts} data={data} isChanging={isChanging} />
      ) : (
        <Empty {...parts} problem={data.problem} />
      )}
    </section>
  );
}

interface Parts {
  project: string;
  by: Proposer;
  onEdit: () => void;
}

function Failed({ problem }: { problem: Problem | null }) {
  const t = useT();
  return (
    problem && (
      <p role="alert" className={styles.problem}>
        {explain(t, problem)}
      </p>
    )
  );
}

function Empty({ project, by, problem, onEdit }: Parts & { problem: Problem | null }) {
  const t = useT();
  const { name, lack } = by;
  return (
    <>
      <Failed problem={problem} />
      <p>{t`Each task will tell you whether what it did works. What to run depends on each project, so your AI looks at it and proposes it.`}</p>
      <div className={styles.buttons}>
        <AskAi by={by} onClick={() => void by.proposeChecks(project)}>
          {t`Let ${name} propose it`}
        </AskAi>
        <Button variant="quiet" onClick={onEdit}>
          {t`Write it myself`}
        </Button>
      </div>
      <p className={`${styles.small} muted`}>
        {by.isReady
          ? t`It reads the names of the files, your CI and your instructions. It runs nothing.`
          : lack
            ? t`${name} has no plan left. ${lack}. Meanwhile, you can write it yourself.`
            : t`${name} is not ready on this PC. Meanwhile, you can write it yourself.`}
      </p>
    </>
  );
}

function Looking({ project, look }: { project: string; look: Look }) {
  const app = useApp();
  const t = useT();
  const name = aiNames[look.by];
  return (
    <div className={styles.looking}>
      <AiOrb ai={look.by} state="working" size={24} />
      <div className="grow">
        <Working since={look.asked_at}>{t`${name} is looking at the project…`}</Working>
        <ul aria-label={t`What it was shown`}>
          {look.read.map((file) => (
            <li key={file}>
              <FileText size={13} aria-hidden />
              <span className="code truncate">{file}</span>
            </li>
          ))}
        </ul>
      </div>
      <Button variant="faint" onClick={() => void app.run(() => api.stopProposing(project))}>
        {t`Stop`}
      </Button>
    </div>
  );
}

function lastTime(t: ReturnType<typeof useT>, { check, last, seconds, gone }: KnownCheck) {
  const time = secondsWord(t, seconds);
  if (gone) return t`It does not run until you look at it.`;
  if (check.when === 'once' && last !== 'failed') return t`What the others need before they begin.`;
  if (last === 'passed')
    return seconds ? t`The last time it passed, in ${time}.` : t`The last time it passed.`;
  if (last === 'failed') return t`The last time it failed.`;
  if (last === 'unfinished') return t`The last time it did not finish.`;
  return last ? t`It is running now.` : t`It has not run yet.`;
}

function Applied({
  project,
  by,
  data: { list, is_alone, problem },
  isChanging,
  onEdit,
}: Parts & { data: ProjectChecks; isChanging: boolean }) {
  const app = useApp();
  const t = useT();
  const { name } = by;
  const missing = list.find((x) => x.gone);
  const [what, gone] = [missing?.check.name ?? '', missing?.gone ?? ''];
  return (
    <>
      <Failed problem={problem} />
      {missing && (
        <div className={styles.missing}>
          <span className={styles.square}>
            <Mark state="wait" />
          </span>
          <div className="grow">
            <b>{t`The script “${gone}” is not in package.json any more.`}</b>{' '}
            <span className="muted">{t`${what} does not run until you look at it.`}</span>
            <div className={styles.buttons}>
              <AskAi
                by={by}
                onClick={() =>
                  void by.proposeChecks(
                    project,
                    t`The script “${gone}” is not in package.json any more. Look for what takes its place, or take that check out.`,
                  )
                }
              >
                {t`Let ${name} look at it`}
              </AskAi>
            </div>
          </div>
        </div>
      )}
      {isChanging && (
        <>
          <Tell by={by} project={project} />
          <div className={styles.buttons}>
            <Button variant="quiet" onClick={onEdit}>
              {t`Edit it by hand`}
            </Button>
          </div>
        </>
      )}
      <CheckLines>
        {list.map((one) => (
          <CheckLine
            key={one.check.command}
            check={one.check}
            mark={one.gone ? 'wait' : markOf(one.last, one.check.when === 'once')}
            note={lastTime(t, one)}
            onWhen={(when) => {
              const next = list.map(({ check }) =>
                isSame(check, one.check) ? { ...check, when } : check,
              );
              void app.run(() => api.saveChecks(project, next));
            }}
          />
        ))}
      </CheckLines>
      <label className={styles.alone}>
        <span className="grow">
          <b>{t`Check by itself when a task ends`}</b>
          <small className="muted">
            {t`It runs code that the agent wrote, without asking you. Off, you have a button when it ends.`}
          </small>
        </span>
        <input
          type="checkbox"
          role="switch"
          checked={is_alone}
          onChange={(e) => {
            const on = e.target.checked;
            void app.run(() => api.checkAlone(project, on));
          }}
        />
      </label>
    </>
  );
}
