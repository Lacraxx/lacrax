import { useT } from '@verbaly/react';
import { useState } from 'react';
import { type Told, useApp } from '@lacrax/state/context';
import { Elapsed } from '@lacrax/components/who/Elapsed';
import { Button } from '@lacrax/components/ui/Button';
import { type Said, Toast } from '@lacrax/components/ui/Toast';
import { canWork, lackOf, programNames } from '@lacrax/utils/ais';
import { explain, type Problem } from '@lacrax/utils/problems';
import styles from './Corner.module.css';

// What nothing in front of the person says, down on the right.
export function Corner({ told }: { told: Told | null }) {
  return <Toast className={styles.corner} said={useInstalling() ?? told} />;
}

// A program on its way, or why it did not come, for whoever went to look at something else.
function useInstalling(): Said | undefined {
  const app = useApp();
  const t = useT();
  const { ais, view } = app;
  // Without any AI, every page with a box to begin says it over the box.
  const page = ais.some(canWork) ? 'ais' : 'home';
  const isSeen =
    view === 'ais' || (page === 'home' && ['home', 'project', 'new-agent'].includes(view));
  const [read, setRead] = useState<Problem | null>(null);
  const ai = ais.find((x) => x.installing) ?? ais.find((x) => x.notInstalled && lackOf(x));
  const problem = ai?.notInstalled ?? null;
  if (isSeen && problem && problem !== read) setRead(problem);
  if (!ai || isSeen || (problem && problem === read)) return undefined;
  const name = programNames[ai.id];
  const go = page === 'ais' ? () => app.showView('ais') : app.goHome;
  const action = <Button variant="quiet" onClick={go}>{t`See it`}</Button>;
  if (problem)
    return { title: t`${name} was not installed`, about: explain(t, problem), tone: 'bad', action };
  return {
    title: t`Installing ${name}`,
    about: <Elapsed since={ai.installing} />,
    tone: 'busy',
    action,
  };
}
