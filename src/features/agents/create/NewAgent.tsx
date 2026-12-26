import { useT } from '@verbaly/react';
import { CircleQuestionMark, PanelRight } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Composer } from '@lacrax/components/write/Composer';
import { ConnectAi } from '@lacrax/components/page/ConnectAi';
import { Face } from '@lacrax/components/who/Face';
import { Aside } from '@lacrax/components/page/Aside';
import { SheetHeader } from '@lacrax/components/page/SheetHeader';
import { StartPage } from '@lacrax/components/page/StartPage';
import { Button } from '@lacrax/components/ui/Button';
import { BuiltBy } from '@lacrax/features/agents/Builder';
import { Works } from '@lacrax/features/agents/sheet/AgentOptions';
import { AgentSheet } from '@lacrax/features/agents/sheet/AgentSheet';
import { useMedia } from '@lacrax/hooks/useMedia';
import { EXPLAINED, ROOMY } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import { HowItWorks } from './HowItWorks';
import { useNewAgent } from './useNewAgent';
import styles from './NewAgent.module.css';

// What the person wants it for, and how it works if they already know. The rest is up to its AI.
export function NewAgent() {
  const app = useApp();
  const t = useT();
  const { prompt, own, how, change, chooseBuilder, error, ...agent } = useNewAgent();
  const [isOpen, setOpen] = useState(useMedia(ROOMY));
  const button = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const { seen } = app.settings;
  const isKnown = seen.includes(EXPLAINED);
  const [explains, setExplains] = useState(!isKnown && !app.agents.length);
  const toBox = () => box.current?.querySelector('textarea')?.focus();
  // Whoever comes here comes to write.
  useEffect(toBox, []);
  const title = t`Create an agent`;
  return (
    <main className={classes(styles.agent, 'arrives')} aria-label={title}>
      <SheetHeader
        picture={<Face ai={how.ai} seed={own.face} />}
        name={title}
        about={t`You say what you want it for, and your AI builds it`}
      >
        <Button variant="quiet" onClick={() => setExplains(true)}>
          <CircleQuestionMark size={16} aria-hidden />
          {t`How agents work`}
        </Button>
        <Button variant="quiet" disabled={agent.busy} onClick={() => void agent.bring()}>
          {t`Bring a plugin…`}
        </Button>
        <Button ref={button} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          <PanelRight size={16} aria-hidden />
          {t`How it is`}
        </Button>
      </SheetHeader>
      <div className={styles.sheet}>
        <StartPage
          title={t`Which agent do you need?`}
          picture={
            explains && (
              <HowItWorks
                onClose={() => {
                  if (!isKnown) app.updateSettings({ seen: [...seen, EXPLAINED] });
                  setExplains(false);
                  toBox();
                }}
              />
            )
          }
        >
          <ConnectAi />
          <div ref={box} className="panel">
            <Composer
              tall
              folder={t`Only its README, its instructions and the names of its files`}
              prompt={prompt}
              onChange={(next) => change({ prompt: next })}
              send={agent.build}
              label={t`What you want it for`}
              placeholder={t`To answer the questions of customers with what our documentation says`}
              tools={<BuiltBy prompt={prompt} choose={chooseBuilder} />}
              after={
                <Button variant="primary" disabled={!agent.canBuild} onClick={agent.build}>
                  {t`Build the agent`}
                </Button>
              }
            />
          </div>
          {error && (
            <p className={classes(styles.note, 'red selectable')} role="alert">
              {explain(t, error)}
            </p>
          )}
          <p className={classes(styles.note, 'muted')}>
            {t`Attach what helps it: a guide, a screenshot, an example. Nothing is created until you say yes.`}
          </p>
          <Examples
            onChoose={(text) => {
              change({ prompt: { ...prompt, text } });
              toBox();
            }}
          />
        </StartPage>
        {isOpen && (
          <Aside
            title={t`How it is`}
            onClose={() => {
              setOpen(false);
              button.current?.focus();
            }}
          >
            <AgentSheet
              id={own.face}
              ai={how.ai}
              look={own}
              works={
                <Works
                  prompt={how}
                  onChange={({ ai, model, effort, permissions }) =>
                    change({ works: { ai, model, effort, permissions } })
                  }
                />
              }
              onLook={(look) => change({ own: { ...own, ...look } })}
            />
          </Aside>
        )}
      </div>
    </main>
  );
}

// To begin with something written, for who does not know what to ask for.
function Examples({ onChoose }: { onChoose: (text: string) => void }) {
  const t = useT();
  const examples = [
    [t`Support`, t`Answers the questions of customers with what our documentation says`],
    [t`Documentation`, t`Keeps the documentation up to date when the code changes`],
    [t`Tests`, t`Fixes nothing without a test that fails first, and says what it checked`],
  ] as const;
  return (
    <div className={styles.examples}>
      {examples.map(([name, text]) => (
        <Button key={name} onClick={() => onChoose(text)}>
          {name}
        </Button>
      ))}
    </div>
  );
}
