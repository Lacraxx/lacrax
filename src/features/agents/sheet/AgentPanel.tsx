import { useT } from '@verbaly/react';
import { FileText } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Aside } from '@lacrax/components/page/Aside';
import { PieceList, PieceText } from '@lacrax/components/page/Pieces';
import { Button } from '@lacrax/components/ui/Button';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { type Agent, type AgentPage, api, type Piece } from '@lacrax/lib/api';
import { agentName } from '@lacrax/utils/agents';
import { aiNames } from '@lacrax/utils/ais';
import { isLeftOut } from '@lacrax/utils/pieces';
import { AgentOptions } from './AgentOptions';
import type { Look } from './AgentLook';
import { AgentSheet } from './AgentSheet';
import { GuideMenu } from './GuideMenu';
import styles from './AgentPanel.module.css';

type Own = Pick<Piece, 'file' | 'hook' | 'name'>;

// How an agent is, next to the conversation where it is built. Its files are read right here.
export function AgentPanel({
  agent,
  page,
  onClose,
}: {
  agent: Agent;
  // Nothing: it is still being read.
  page?: AgentPage;
  onClose: () => void;
}) {
  const app = useApp();
  const t = useT();
  const { id, is_draft } = agent;
  const [at, go] = useState<'sheet' | 'files' | Own>('sheet');
  const pieces = page?.pieces ?? [];
  // By its file, and not by its place: they may change with this open.
  const piece =
    typeof at === 'object' &&
    pieces.find((p) => p.file === at.file && p.hook === at.hook && p.name === at.name);
  const general = t`How it works`;
  // Before it is created it has no files yet: it is read, to know what one says yes to.
  const onTurn = is_draft
    ? undefined
    : (hook: string, on: boolean) => void app.run(() => api.turnHook(id, hook, on));
  const onEdit = is_draft
    ? undefined
    : (file: string) => void app.run(() => api.openAgentFile(id, file));
  const [ai, whole, name] = [aiNames[agent.ai], aiNames.claude, agentName(t, agent)];
  const idle = {
    has: (piece: Piece) => isLeftOut(agent.ai, piece),
    label: t`Not with ${ai}`,
    note: t`${ai} does not run it. It is back when ${name} works with ${whole}.`,
  };
  // One panel for the three: with another one each time, the focus would jump to it.
  const [title, onBack] = piece
    ? [piece.name || general, () => go('files')]
    : at === 'sheet'
      ? [t`How it is`]
      : [t`Its files`, () => go('sheet')];
  return (
    <Aside title={title} onBack={onBack} onClose={onClose}>
      {piece ? (
        <PieceText
          piece={piece}
          general={general}
          isTitled={false}
          idle={idle}
          onEdit={onEdit}
          onTurn={onTurn}
        />
      ) : at !== 'sheet' ? (
        <>
          <div className={styles.files}>
            <PieceList
              pieces={pieces}
              general={general}
              idle={idle}
              onChoose={(i) => go(pieces[i]!)}
            />
          </div>
          <GuideMenu pieces={pieces} />
        </>
      ) : page ? (
        <HowItIs
          agent={agent}
          page={page}
          onOpen={go}
          onFiles={() => go('files')}
          onTurn={onTurn}
        />
      ) : (
        <Skeleton name={t`Loading…`}>
          <Lines of={6} />
        </Skeleton>
      )}
    </Aside>
  );
}

// Its sheet, with what the person changes in it kept at once.
function HowItIs({
  agent,
  page,
  onOpen,
  onFiles,
  onTurn,
}: {
  agent: Agent;
  page: AgentPage;
  onOpen: (piece: Piece) => void;
  onFiles: () => void;
  onTurn?: (hook: string, on: boolean) => void;
}) {
  const app = useApp();
  const t = useT();
  const { id, is_draft } = agent;
  const { pieces } = page;
  const isComing = is_draft && !!agent.builder;
  const isEmpty = is_draft && !isComing && !pieces.length;
  const dress = async (change: Partial<Look>) => {
    // What the person did not touch goes as it was: a name that is still of its AI is not chosen.
    const { name = agent.name, job = agent.job, face = agent.face } = change;
    if (await app.run(() => api.setAgentLook(id, name, job, face), t`Saved.`)) await app.reload();
  };
  return (
    <AgentSheet
      id={id}
      ai={agent.ai}
      look={{ name: page.name, job: page.job, face: agent.face }}
      about={page.about}
      works={<AgentOptions agent={agent} pieces={pieces} />}
      pieces={isEmpty ? undefined : pieces}
      isComing={isComing}
      onLook={dress}
      onOpen={isComing ? undefined : onOpen}
      onTurn={onTurn}
    >
      {!isComing && pieces.length > 0 && (
        <Button className={styles.open} onClick={onFiles}>
          <FileText size={16} aria-hidden />
          {t`See its files`}
        </Button>
      )}
    </AgentSheet>
  );
}
