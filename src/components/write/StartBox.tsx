import { useT } from '@verbaly/react';
import { type ReactNode, useEffect, useEffectEvent, useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { useCreate } from '@lacrax/state/useCreate';
import { type NewTask, usePossible } from '@lacrax/state/useNewTask';
import { ConnectAi } from '@lacrax/components/page/ConnectAi';
import { StartPage } from '@lacrax/components/page/StartPage';
import { useDraft } from '@lacrax/hooks/useDraft';
import { api } from '@lacrax/lib/api';
import { canWork } from '@lacrax/utils/ais';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import { Composer } from './Composer';
import { HowMenus } from './HowMenus';
import { PlaceMenu } from './PlaceMenu';
import { SendButton } from './SendButton';
import { WhoMenu } from './WhoMenu';
import styles from './StartBox.module.css';

type Start = ReturnType<typeof useStart>;

const isWritten = ({ prompt }: NewTask) =>
  !!prompt.text.trim() || prompt.images.length + prompt.attached.length > 0;

// What is written where something new begins. Each place keeps its own.
export function useStart(place: string, empty: NewTask, keepsChoice = false) {
  // Where the place is already known, a box with nothing written follows its agent or its project.
  const [kept, write, clear] = useDraft<NewTask>(place, empty, keepsChoice ? undefined : isWritten);
  return { draft: usePossible()(kept), write, clear };
}

// The first thing of a page: whom to ask, and under the box what is said of it and what it did.
export function StartBox({
  start,
  isPage,
  picture,
  title,
  about,
  placeholder,
  children,
}: {
  start: Start;
  // It is all there is in the page, and its title is the one of the page.
  isPage?: boolean;
  picture?: ReactNode;
  title: string;
  about?: string;
  placeholder: string;
  children?: ReactNode;
}) {
  const app = useApp();
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const { prompt, project } = start.draft;
  const { busy, error, create } = useCreate(start.clear, app.openTask);
  const canSend = !busy && app.ais.some(canWork) && !!prompt.text.trim();
  const send = () => {
    if (canSend) void create(async () => (await api.create(project, prompt)).id);
  };
  const known = app.project(project);
  const place = known?.name;
  const agent = app.agent(prompt.agent)?.name;
  // Whoever comes here comes to write in it, unless it is to change a name in its header.
  const arrive = useEffectEvent(() => {
    if (!app.naming) box.current?.querySelector('textarea')?.focus();
  });
  useEffect(() => arrive(), []);
  const change = (next: Partial<NewTask>) => start.write({ prompt, project, ...next });
  const chosen = { prompt, onChange: (next: NewTask['prompt']) => change({ prompt: next }) };
  return (
    <StartPage
      isPage={isPage}
      picture={picture && <div className={styles.picture}>{picture}</div>}
      title={title}
      about={about}
    >
      <ConnectAi />
      <div ref={box} className="panel">
        <Composer
          {...chosen}
          tall
          send={send}
          label={t`Your message`}
          placeholder={placeholder}
          files={known && { of: known.id, ask: () => api.projectFiles(known.id) }}
          tools={
            <>
              <PlaceMenu project={project} onChange={(next) => change({ project: next })} />
              <WhoMenu {...chosen} />
              <HowMenus {...chosen} inChat={!project} />
            </>
          }
          after={
            <SendButton
              name={place ? t`Create task` : t`Send`}
              disabled={!canSend}
              onClick={send}
            />
          }
        />
      </div>
      {error && (
        <p className={classes(styles.note, 'red selectable')} role="alert">
          {explain(t, error)}
        </p>
      )}
      <p className={classes(styles.note, 'muted')}>
        {place
          ? t`It works on a separate copy of ${place}: your last commit and your .env files. It will not see what you have not committed.`
          : agent
            ? t`With no project, ${agent} sees no folder of yours.`
            : t`A conversation. It opens no folder of yours and reads no rules of a project.`}
      </p>
      {children}
    </StartPage>
  );
}
