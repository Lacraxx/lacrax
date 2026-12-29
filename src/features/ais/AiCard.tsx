import { useT } from '@verbaly/react';
import { LoaderCircle } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { Elapsed } from '@lacrax/components/who/Elapsed';
import { Button } from '@lacrax/components/ui/Button';
import { CheckIcon } from '@lacrax/components/ui/CheckIcon';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { Bone, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useNow } from '@lacrax/hooks/useNow';
import { api } from '@lacrax/lib/api';
import {
  type AiInfo,
  aiNames,
  companies,
  type Lack,
  lackOf,
  programNames,
} from '@lacrax/utils/ais';
import { INSTALL_AI } from '@lacrax/utils/links';
import { explain } from '@lacrax/utils/problems';
import { aiState, planName } from '@lacrax/utils/usage';
import { LimitMeter } from './LimitMeter';
import styles from './AiCard.module.css';

// One account: whose it is, how much of it is used and what it takes to connect it.
export function AiCard({ ai }: { ai: AiInfo }) {
  const app = useApp();
  const t = useT();
  const now = useNow(60000);
  const { id, account, program } = ai;
  const name = aiNames[id];
  const lack = lackOf(ai);
  // One that was never here is not a failure: it can be added.
  const problem = lack === 'install' ? ai.notInstalled : (program?.error ?? ai.error);
  const note =
    lack === 'install'
      ? t`Not connected`
      : lack === 'session'
        ? t`Without a session`
        : account?.email || (account ? t`It pays by use, with a key.` : programNames[id]);
  return (
    <article className={styles.card} aria-label={name}>
      <header>
        <AiOrb ai={id} state={aiState(ai, app.tasks, now)} size={38} />
        <div className="grow">
          <h3>{name}</h3>
          <p className="muted truncate selectable">{note}</p>
        </div>
        {account?.plan && !lack && <span className={styles.plan}>{planName(t, account.plan)}</span>}
      </header>
      <div className={styles.body}>
        {!account && !problem && (
          <Skeleton name={t`Checking…`} className={styles.coming}>
            <Bone width="38%" />
            <Bone width="100%" height={5} />
          </Skeleton>
        )}
        {!lack && ai.limits.map((x) => <LimitMeter key={x.kind + x.scope} limit={x} />)}
        {problem && (
          <p className="red selectable" role="alert">
            {explain(t, problem)}
          </p>
        )}
        {lack && <Connect ai={ai} lack={lack} />}
      </div>
      {!program?.error && <Foot ai={ai} />}
    </article>
  );
}

// What it takes to give it tasks: signing in, or having its program here.
function Connect({ ai, lack }: { ai: AiInfo; lack: Lack }) {
  const app = useApp();
  const t = useT();
  const { id, find, installing, program } = ai;
  const programName = programNames[id];
  if (installing)
    return (
      <>
        <p className={styles.installing}>
          <LoaderCircle size={14} className="spin blue" aria-hidden />
          <span role="status">{t`Installing ${programName}`}</span>
          <Elapsed since={installing} />
        </p>
        <code className={styles.command}>{program?.installs}</code>
        <div className={styles.actions}>
          <Button onClick={() => void ai.stopInstalling()}>{t`Stop`}</Button>
        </div>
      </>
    );
  if (lack === 'session') {
    const company = companies[id];
    return (
      <>
        <p>{t`You sign in with ${programName}, in its own window and on the page of ${company}. Lacrax does not see your password.`}</p>
        <div className={styles.actions}>
          <Button variant="primary" onClick={() => void ai.signIn()}>
            {ai.signing ? t`Open it again` : t`Sign in`}
          </Button>
        </div>
      </>
    );
  }
  const isNew = lack === 'install';
  return (
    <>
      {isNew && (
        <p>{t`Install ${programName} to give it tasks too. If it is already on this PC, say where in Settings.`}</p>
      )}
      {isNew && program?.installs && (
        <>
          <code className={styles.command}>{program.installs}</code>
          <p className="muted">{t`By installing it you accept its terms.`}</p>
        </>
      )}
      <div className={styles.actions}>
        {isNew && program?.installs && (
          <Button variant="primary" onClick={() => void ai.install()}>
            {t`Install`}
          </Button>
        )}
        {isNew && (!program?.installs || ai.notInstalled) && (
          <Button onClick={() => void app.run(() => api.openLink(INSTALL_AI[id]))}>
            {t`How to install ${programName}`}
          </Button>
        )}
        <Button variant={isNew ? undefined : 'primary'} onClick={() => app.openDialog('settings')}>
          {t`Open settings`}
        </Button>
        <Button onClick={() => void find()}>{t`Look for it again`}</Button>
      </div>
    </>
  );
}

// Which program does the work. An old one does not know the newest models.
function Foot({ ai }: { ai: AiInfo }) {
  const t = useT();
  const [name, version, days] = [
    programNames[ai.id],
    ai.program?.version ?? '',
    ai.program?.days ?? 0,
  ];
  return (
    <footer>
      <span className="grow truncate selectable">
        {ai.isOld ? t`${name} ${version}, ${days} days old` : `${name} ${version}`}
      </span>
      {ai.isOld && (
        <Button disabled={ai.updating} onClick={() => void ai.update()}>
          {ai.updating && <LoaderCircle size={14} className="spin brief" aria-hidden />}
          {ai.updating ? t`Updating…` : t`Update`}
        </Button>
      )}
      <IconButton
        name={ai.checking ? t`Checking…` : t`Check now`}
        tip={t`Check now. It spends nothing of your plan.`}
        disabled={ai.checking}
        onClick={() => void ai.refresh()}
      >
        <CheckIcon isOn={ai.checking} isBad={!!ai.error} />
      </IconButton>
    </footer>
  );
}
