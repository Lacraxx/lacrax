import { useT } from '@verbaly/react';
import { CircleQuestionMark, PanelRight } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Composer } from '@lacrax/components/write/Composer';
import { ConnectAi } from '@lacrax/components/page/ConnectAi';
import { Ideas, Phrases } from '@lacrax/components/page/Ideas';
import { Face } from '@lacrax/components/who/Face';
import { Aside } from '@lacrax/components/page/Aside';
import { SheetHeader } from '@lacrax/components/page/SheetHeader';
import { StartPage } from '@lacrax/components/page/StartPage';
import { useAside } from '@lacrax/components/page/useAside';
import { Button } from '@lacrax/components/ui/Button';
import { BuiltBy } from '@lacrax/features/agents/Builder';
import { Works } from '@lacrax/features/agents/sheet/AgentOptions';
import { AgentSheet } from '@lacrax/features/agents/sheet/AgentSheet';
import { useMedia } from '@lacrax/hooks/useMedia';
import { ROOMY } from '@lacrax/utils/agents';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import { beginWith } from '@lacrax/utils/tasks';
import { HowItWorks } from './HowItWorks';
import { useNewAgent } from './useNewAgent';
import styles from './NewAgent.module.css';

// What the person would like to stop doing, in their words. The rest is up to its AI.
export function NewAgent() {
  const t = useT();
  const making = useNewAgent();
  const { prompt, own, how, ask, build, busy, error } = making;
  const { isOpen, setOpen, button, close } = useAside(useMedia(ROOMY));
  const box = useRef<HTMLDivElement>(null);
  const [explains, setExplains] = useState(false);
  const toBox = () => box.current?.querySelector('textarea')?.focus();
  // Whoever comes here comes to write.
  useEffect(toBox, []);
  const title = t`Create an agent`;
  const examples = [
    t`Every Friday I write by hand what changed in the week`,
    t`When a test fails, I lose the morning looking for why`,
    t`The documentation gets old each time the code changes`,
  ];
  return (
    <main className={classes(styles.agent, 'arrives')} aria-label={title}>
      <SheetHeader
        picture={<Face ai={how.ai} seed={own.face} />}
        name={title}
        about={t`You say what you want it for, and your AI builds it`}
      >
        <Button variant="quiet" aria-expanded={explains} onClick={() => setExplains(!explains)}>
          <CircleQuestionMark size={16} aria-hidden />
          {t`How agents work`}
        </Button>
        <Button variant="quiet" disabled={busy} onClick={() => void making.bring()}>
          {t`Bring a plugin…`}
        </Button>
        <Button ref={button} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          <PanelRight size={16} aria-hidden />
          {t`How it is`}
        </Button>
      </SheetHeader>
      <div className={styles.sheet}>
        <StartPage
          title={t`What takes up your time?`}
          picture={
            explains && (
              <HowItWorks
                onClose={() => {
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
              onChange={ask}
              send={build}
              label={t`What you want it for`}
              placeholder={t`Tell it as you would tell a person`}
              tools={<BuiltBy prompt={prompt} choose={making.chooseBuilder} />}
              after={(send) => (
                <Button variant="primary" disabled={!making.canBuild} onClick={send}>
                  {t`Build the agent`}
                </Button>
              )}
            />
          </div>
          {error && (
            <p className={classes(styles.note, 'red selectable')} role="alert">
              {explain(t, error)}
            </p>
          )}
          <p className={classes(styles.note, 'muted')}>
            {t`Your AI asks you for what is missing, and nothing is created until you say yes.`}
          </p>
          <Ideas title={t`For example`}>
            <Phrases
              all={examples}
              write={(given, all) => {
                ask({ ...prompt, text: beginWith(prompt.text, given, all) });
                toBox();
              }}
            />
          </Ideas>
        </StartPage>
        {isOpen && (
          <Aside title={t`How it is`} onClose={close}>
            <AgentSheet
              id={own.face}
              ai={how.ai}
              look={own}
              works={<Works prompt={how} onChange={making.workWith} />}
              onLook={making.dress}
            />
          </Aside>
        )}
      </div>
    </main>
  );
}
