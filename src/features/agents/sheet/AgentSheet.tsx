import { useT } from '@verbaly/react';
import { Check, Plug, Sparkles, UserRound, Zap } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { Button } from '@lacrax/components/ui/Button';
import { Lines } from '@lacrax/components/ui/Skeleton';
import type { Ai, Piece, PieceKind } from '@lacrax/lib/api';
import { sentencesOf, whenRuns } from '@lacrax/utils/pieces';
import { AgentLook, type Look, type OnLook } from './AgentLook';
import { FaceDialog } from './FaceDialog';
import styles from './AgentSheet.module.css';

// Of how it works, as much as is read at a glance. The rest is in its file.
const SHOWN = 8;

// How an agent is, in the words of who uses it. What it is made of, file by file, is a step away.
export function AgentSheet({
  id,
  ai,
  look,
  about,
  works,
  pieces,
  isComing = false,
  onLook,
  onOpen,
  onTurn,
  children,
}: {
  id: string;
  ai: Ai;
  look: Look;
  about?: string;
  // With what it does its tasks.
  works: ReactNode;
  // Nothing: nobody has asked for it yet.
  pieces?: Piece[];
  // Its AI is still writing: what is missing is on its way.
  isComing?: boolean;
  onLook: OnLook;
  // To read all that one of them says.
  onOpen?: (piece: Piece) => void;
  onTurn?: (hook: string, on: boolean) => void;
  children?: ReactNode;
}) {
  const t = useT();
  const [isDressing, setDressing] = useState(false);
  const of = (...kinds: PieceKind[]) =>
    kinds.flatMap((kind) => pieces?.filter((p) => p.kind === kind) ?? []);
  return (
    <div className={styles.sheet}>
      <AgentLook
        ai={ai}
        look={look}
        isNamed={!!pieces}
        onFace={() => setDressing(true)}
        onLook={onLook}
      />
      {about && <p className="muted selectable">{about}</p>}
      <section>
        <h3>{t`What it does its tasks with`}</h3>
        {works}
        <p className={styles.hint}>
          {t`It is for all of them. In one task you can change it without touching this.`}
        </p>
      </section>
      {pieces ? (
        <>
          <HowItWorks instructions={of('instructions')[0]} isComing={isComing} onOpen={onOpen} />
          <WhatItKnows pieces={of('skill', 'helper')} isComing={isComing} />
          {!isComing && <OnItsOwn pieces={of('hook', 'server')} onTurn={onTurn} />}
        </>
      ) : (
        <section>
          <h3>{t`It fills in by itself`}</h3>
          <p className="muted">
            {t`How it works and what it knows how to do appear here while your AI builds it.`}
          </p>
        </section>
      )}
      {children}
      {isDressing && (
        <FaceDialog
          id={id}
          ai={ai}
          face={look.face}
          onSave={(face) => void onLook({ face })}
          onClose={() => setDressing(false)}
        />
      )}
    </div>
  );
}

function HowItWorks({
  instructions,
  isComing,
  onOpen,
}: {
  instructions?: Piece;
  isComing: boolean;
  onOpen?: (piece: Piece) => void;
}) {
  const t = useT();
  const { lines, hasMore } = sentencesOf(instructions?.text ?? '');
  const more = lines.length - SHOWN;
  return (
    <section aria-label={t`How it works`}>
      <h3>{t`How it works`}</h3>
      {lines.length > 0 ? (
        <ul className={styles.list}>
          {lines.slice(0, SHOWN).map((line) => (
            <li key={line} className="arrives">
              <Check size={15} aria-hidden />
              <AgentText className={styles.line}>{line}</AgentText>
            </li>
          ))}
        </ul>
      ) : isComing ? (
        <Lines of={3} />
      ) : (
        <p className="muted">{t`It says nothing yet.`}</p>
      )}
      {instructions && (more > 0 || hasMore) && onOpen && (
        <Button variant="faint" className={styles.more} onClick={() => onOpen(instructions)}>
          {more > 0 ? t`{${more} | one: # line | other: # lines} more` : t`Read it whole`}
        </Button>
      )}
    </section>
  );
}

function WhatItKnows({ pieces, isComing }: { pieces: Piece[]; isComing: boolean }) {
  const t = useT();
  if (!pieces.length && !isComing) return null;
  return (
    <section aria-label={t`What it knows how to do`}>
      <h3>{t`What it knows how to do`}</h3>
      <ul className={styles.list}>
        {pieces.map(({ file, kind, name, when }) => (
          <li key={file} className="arrives">
            {kind === 'skill' ? (
              <Sparkles size={15} aria-hidden />
            ) : (
              <UserRound size={15} aria-hidden />
            )}
            <span className="selectable">
              <b>{name}</b>
              {when && <small className="muted">{when}</small>}
            </span>
          </li>
        ))}
      </ul>
      {!pieces.length && <Lines of={2} />}
    </section>
  );
}

function OnItsOwn({
  pieces,
  onTurn,
}: {
  pieces: Piece[];
  onTurn?: (hook: string, on: boolean) => void;
}) {
  const t = useT();
  return (
    <section aria-label={t`Runs on its own, without asking you`}>
      <h3>{t`Runs on its own, without asking you`}</h3>
      {pieces.length ? (
        <ul className={styles.list}>
          {pieces.map((piece) => (
            <li key={piece.hook || piece.name}>
              {piece.kind === 'hook' ? (
                <Zap size={15} aria-hidden />
              ) : (
                <Plug size={15} aria-hidden />
              )}
              <span className="selectable">
                <b>{piece.name}</b>
                <small className="muted">
                  {piece.kind === 'hook' ? whenRuns(t, piece) : t`Connection`}
                </small>
              </span>
              {piece.kind === 'hook' && onTurn && (
                <input
                  type="checkbox"
                  role="switch"
                  aria-label={piece.name}
                  checked={piece.is_on}
                  onChange={(e) => onTurn(piece.hook, e.target.checked)}
                />
              )}
            </li>
          ))}
        </ul>
      ) : (
        <p>{t`Nothing. If you ask for it one day, you will have to approve it.`}</p>
      )}
    </section>
  );
}
