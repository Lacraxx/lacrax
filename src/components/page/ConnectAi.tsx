import { useT } from '@verbaly/react';
import { LoaderCircle } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { Elapsed } from '@lacrax/components/who/Elapsed';
import { Button } from '@lacrax/components/ui/Button';
import { api } from '@lacrax/lib/api';
import { type AiInfo, aiNames, canWork, companies, lackOf, programNames } from '@lacrax/utils/ais';
import { INSTALL_AI } from '@lacrax/utils/links';
import { explain } from '@lacrax/utils/problems';
import styles from './ConnectAi.module.css';

// Until an AI can answer: the one thing that is missing, and nothing else. Any of them is enough.
export function ConnectAi() {
  const { ais } = useApp();
  const t = useT();
  if (ais.some(canWork)) return null;
  const coming = ais.find((ai) => ai.installing);
  if (coming) return <Installing ai={coming} />;
  // Just installed, its account is still on its way.
  const signedOut = ais.filter((ai) => ai.signing || lackOf(ai) === 'session');
  if (signedOut.length) return <SignIn ais={signedOut} />;
  // Finding them takes a moment.
  if (!ais.every((ai) => ai.program))
    return <p className={styles.looks}>{t`Looking for your AIs…`}</p>;
  return <Choose ais={ais} />;
}

function Panel({
  title,
  about,
  foot,
  children,
}: Record<'title' | 'about', string> & { foot?: ReactNode; children: ReactNode }) {
  const own = useRef<HTMLElement>(null);
  // What was pressed went away with the one before: whoever uses the keyboard goes on from here.
  useEffect(() => {
    if (document.activeElement === document.body) own.current?.focus();
  }, []);
  return (
    <section ref={own} tabIndex={-1} className={styles.connect} aria-labelledby="connect-ai">
      <header>
        <h2 id="connect-ai">{title}</h2>
        <p className="muted">{about}</p>
      </header>
      {children}
      {foot && <footer>{foot}</footer>}
    </section>
  );
}

function Row({
  ai,
  name,
  about,
  isBad,
  children,
}: {
  ai: AiInfo;
  name: string;
  about: ReactNode;
  isBad?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={styles.ai}>
      <AiOrb ai={ai.id} size={32} />
      <div className="grow">
        <b>{name}</b>
        <small className={isBad ? 'red selectable' : 'muted'} role={isBad ? 'alert' : undefined}>
          {about}
        </small>
      </div>
      {children}
    </div>
  );
}

// None is here, or it cannot be used: which one the person works with, brought with one press.
function Choose({ ais }: { ais: AiInfo[] }) {
  const app = useApp();
  const t = useT();
  // The program alone is not enough, and nobody should find that out after installing it.
  const plans = {
    claude: t`With a paid plan of Claude. The free one does not include it.`,
    codex: t`With your account of ChatGPT, also the free one.`,
  };
  const lookAgain = async () => {
    const found = await Promise.all(ais.map((ai) => ai.find()));
    // Not where it usually is: the person says where.
    if (!found.some(Boolean)) app.openDialog('settings');
  };
  return (
    <Panel
      title={t`Which AI do you work with?`}
      about={t`Lacrax does not bring one: it uses yours. One is enough.`}
      foot={
        <>
          <Button variant="faint" onClick={() => void lookAgain()}>
            {t`I already have it on this PC`}
          </Button>
          {ais.some((ai) => ai.program?.installs) && (
            <small className="muted">{t`By installing it you accept its terms.`}</small>
          )}
        </>
      }
    >
      {ais.map((ai, i) => {
        const { id, program, notInstalled, install } = ai;
        const cannot = lackOf(ai) === 'program' ? program!.error : notInstalled;
        const name = programNames[id];
        return (
          <Row
            key={id}
            ai={ai}
            name={aiNames[id]}
            about={cannot ? explain(t, cannot) : plans[id]}
            isBad={!!cannot}
          >
            {(notInstalled || (lackOf(ai) === 'install' && !program?.installs)) && (
              <Button
                variant={notInstalled ? 'quiet' : undefined}
                onClick={() => void app.run(() => api.openLink(INSTALL_AI[id]))}
              >
                {t`How to install ${name}`}
              </Button>
            )}
            {lackOf(ai) === 'program' && (
              <Button onClick={() => app.openDialog('settings')}>{t`Open settings`}</Button>
            )}
            {lackOf(ai) === 'install' && program?.installs && (
              <Button
                variant={i ? undefined : 'primary'}
                aria-label={t`Install ${name}`}
                onClick={() => void install()}
              >
                {notInstalled ? t`Try again` : t`Install`}
              </Button>
            )}
          </Row>
        );
      })}
    </Panel>
  );
}

function Installing({ ai }: { ai: AiInfo }) {
  const t = useT();
  const name = programNames[ai.id];
  return (
    <Panel
      title={t`Installing ${name}`}
      about={t`Then its window opens, for you to sign in.`}
      foot={
        <Button variant="faint" onClick={() => void ai.stopInstalling()}>
          {t`Stop`}
        </Button>
      }
    >
      <Row ai={ai} name={aiNames[ai.id]} about={<Elapsed since={ai.installing} />}>
        <LoaderCircle size={16} className="spin blue" aria-hidden />
      </Row>
      <code className={styles.command}>{ai.program?.installs}</code>
    </Panel>
  );
}

function SignIn({ ais }: { ais: AiInfo[] }) {
  const t = useT();
  const isOpen = ais.some((ai) => ai.signing);
  const [only, isEither] = [ais[0]!.id, ais.length > 1];
  const [name, company] = [aiNames[only], companies[only]];
  return (
    <Panel
      title={
        isOpen
          ? t`Sign in, in its window`
          : isEither
            ? t`Sign in to one of your AIs`
            : t`Sign in to ${name}`
      }
      about={
        isEither
          ? t`Each one has its own window. Lacrax does not see your password, and goes on by itself when you finish.`
          : t`It is the window of ${company}. Lacrax does not see your password, and goes on by itself when you finish.`
      }
    >
      {ais.map((ai) => {
        const [name, program] = [aiNames[ai.id], programNames[ai.id]];
        return (
          <Row
            key={ai.id}
            ai={ai}
            name={name}
            about={ai.error ? explain(t, ai.error) : t`${program} is already on this PC.`}
            isBad={!!ai.error}
          >
            <Button
              variant={ai.signing ? undefined : 'primary'}
              aria-label={isEither && !ai.signing ? t`Sign in to ${name}` : undefined}
              onClick={() => void ai.signIn()}
            >
              {ai.signing ? t`Open it again` : t`Sign in`}
            </Button>
          </Row>
        );
      })}
    </Panel>
  );
}
