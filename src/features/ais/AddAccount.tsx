import { useT } from '@verbaly/react';
import { ChevronRight, LoaderCircle } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { Button } from '@lacrax/components/ui/Button';
import { Dialog } from '@lacrax/components/ui/Dialog';
import { type Ai, type AiKind, api } from '@lacrax/lib/api';
import {
  type AiInfo,
  aiName,
  canWork,
  isFirst,
  isTwin,
  kindOf,
  lackOf,
  needsOf,
  programName,
  wholeName,
} from '@lacrax/utils/ais';
import { explain } from '@lacrax/utils/problems';
import { planName } from '@lacrax/utils/usage';
import { AccountName } from './AccountName';
import styles from './AddAccount.module.css';

// Another plan to work with: of which AI, its window to sign in, and how each one is called.
export function AddAccount({ onClose }: { onClose: () => void }) {
  const app = useApp();
  const t = useT();
  const [kind, setKind] = useState<AiKind>();
  // The one the person signs in to. `isNew`: it was added for this, and goes if they leave it.
  const [chosen, setChosen] = useState<{ id: Ai; isNew: boolean }>();
  const [busy, setBusy] = useState(false);
  const all = app.ais.filter((ai) => kindOf(ai.id) === kind);
  const own = all.find((ai) => ai.id === chosen?.id);
  const open = async () => {
    // One that is still without a session goes first: it may be the only one.
    const empty = all.find((ai) => lackOf(ai) === 'session');
    if (empty) {
      setChosen({ id: empty.id, isNew: false });
      return void empty.signIn();
    }
    setBusy(true);
    await app.run(async () => setChosen({ id: await app.addAccount(kind!), isNew: true }));
    setBusy(false);
  };
  const cancel = async () => {
    if (chosen?.isNew && own) await app.run(() => api.removeAccount(own.id));
    onClose();
  };
  const choose = (ai: AiInfo) => {
    const lack = lackOf(ai);
    if (lack !== 'install' && lack !== 'program') return setKind(kindOf(ai.id));
    // Its card says what it takes to have it here.
    app.showView('ais');
    onClose();
  };
  const [name, program] = [kind && aiName(kind), kind && programName(kind)];
  const isAnother = all.some(canWork);
  const many = all.length;
  // The browser may still have the first one open, and sign in with it without asking.
  const twin = own && all.find((ai) => isTwin(ai, own));
  const isIn = own?.account?.signed_in && !(twin && own.signing);
  const at = !kind ? 'which' : !chosen ? 'ready' : !isIn ? 'window' : twin ? 'twin' : 'done';
  const steps = {
    which: {
      name: t`Add account`,
      actions: <Button onClick={onClose}>{t`Cancel`}</Button>,
      about: <Which choose={choose} />,
    },
    ready: {
      name: isAnother ? t`Add another ${name} account` : t`Sign in to ${name}`,
      actions: (
        <>
          <Button variant="primary" disabled={busy} onClick={() => void open()}>
            {t`Open its window`}
          </Button>
          <Button onClick={() => setKind(undefined)}>{t`Back`}</Button>
        </>
      ),
      about: <Ready program={program} stays={isAnother ? kind : undefined} />,
    },
    window: {
      name: t`Sign in, in its window`,
      actions: (
        <>
          <Button onClick={() => void own?.signIn()}>{t`Open it again`}</Button>
          <Button variant="quiet" onClick={() => void cancel()}>{t`Cancel`}</Button>
        </>
      ),
      about: <Waiting ai={own} program={program} />,
    },
    twin: {
      name: t`It is the one you already had`,
      actions: (
        <>
          <Button variant="primary" onClick={() => void own?.signIn()}>
            {t`Sign in with another one`}
          </Button>
          <Button onClick={() => void cancel()}>{t`Cancel`}</Button>
        </>
      ),
      about: <Twin own={own} twin={twin} />,
    },
    done: {
      name: many > 1 ? t`You have ${many} accounts of ${name}` : t`${name} is ready`,
      actions: (
        <Button variant="primary" onClick={onClose}>
          {t`Done`}
        </Button>
      ),
      about: <Names ais={all} />,
    },
  };
  const step = steps[at];
  // What was pressed went away with its step: whoever uses the keyboard goes on from the next one.
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const dialog = body.current!.closest('dialog')!;
    const on = document.activeElement;
    if (on !== dialog && dialog.contains(on)) return;
    dialog.querySelector<HTMLElement>('[data-variant=primary], button')?.focus();
  }, [at]);
  return (
    <Dialog name={step.name} width={460} onClose={onClose} actions={step.actions}>
      <div ref={body} className={styles.step}>
        {step.about}
      </div>
    </Dialog>
  );
}

function Which({ choose }: { choose: (ai: AiInfo) => void }) {
  const app = useApp();
  const t = useT();
  return (
    <>
      <p className="muted">{t`Of which AI?`}</p>
      <div className={styles.which}>
        {app.ais.filter(isFirst).map((ai) => {
          const many = app.ais.filter((x) => kindOf(x.id) === ai.id && canWork(x)).length;
          return (
            <button key={ai.id} type="button" onClick={() => choose(ai)}>
              <AiOrb ai={ai.id} size={34} />
              <span className="grow">
                <b>{aiName(ai.id)}</b>
                <small className="muted">{needsOf(t, ai.id)}</small>
              </span>
              <span className="muted">
                {lackOf(ai) === 'install' ? t`Not installed` : many > 0 && t`You have ${many}`}
              </span>
              <ChevronRight size={16} aria-hidden />
            </button>
          );
        })}
      </div>
    </>
  );
}

// `stays`: of which AI there is another one already, and what is only of that one.
function Ready({ program, stays }: { program?: string; stays?: AiKind }) {
  const t = useT();
  return (
    <>
      <p>
        {stays
          ? t`The window of ${program} opens, and you sign in there with your other account. Lacrax does not see your password.`
          : t`The window of ${program} opens, and you sign in there. Lacrax does not see your password.`}
      </p>
      {stays && (
        <p className="muted">
          {
            {
              claude: t`It brings the connectors of that account. The instructions and skills of your Claude Code on this PC stay with the first one.`,
              codex: t`It starts clean: what you have set up in your Codex on this PC stays with the first one.`,
            }[stays]
          }
        </p>
      )}
    </>
  );
}

function Waiting({ ai, program }: { ai?: AiInfo; program?: string }) {
  const t = useT();
  const isOver = ai && !ai.signing && !ai.checking;
  return (
    <>
      <p role="status" className={styles.waits}>
        {ai?.error ? (
          <span className="red selectable">{explain(t, ai.error)}</span>
        ) : isOver ? (
          t`That window is closed, and there is no session yet.`
        ) : (
          <>
            <LoaderCircle size={16} className="spin blue" aria-hidden />
            {t`Waiting for you to finish in the window of ${program}.`}
          </>
        )}
      </p>
      <p className="muted">{t`It closes by itself, and this goes on alone.`}</p>
    </>
  );
}

function Twin({ own, twin }: { own?: AiInfo; twin?: AiInfo }) {
  const t = useT();
  const [email, name] = [own?.account?.email ?? '', twin ? wholeName(twin) : ''];
  return (
    <>
      <p role="status">{t`You signed in as ${email}, which is already in Lacrax as ${name}.`}</p>
      <p className="muted">{t`Your browser still has it open. Sign out of it there, or choose another account when it asks.`}</p>
    </>
  );
}

function Names({ ais }: { ais: AiInfo[] }) {
  const t = useT();
  return (
    <>
      {ais.length > 1 && (
        <p>{t`They are named after their email, to tell them apart. Press a name to change it, now or later in Your AIs.`}</p>
      )}
      <ul className={styles.all}>
        {ais.map((ai) => (
          <li key={ai.id}>
            <AiOrb ai={ai.id} size={32} />
            <div className="grow">
              <AccountName ai={ai} />
              <small className="muted truncate">
                {[ai.account?.email, ai.account?.plan && planName(t, ai.account.plan)]
                  .filter(Boolean)
                  .join(', ')}
              </small>
            </div>
          </li>
        ))}
      </ul>
    </>
  );
}
