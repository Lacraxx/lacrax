import { useT } from '@verbaly/react';
import { Check, CircleMinus, UserRound } from 'lucide-react';
import { Fragment } from 'react';
import { PIECE_ICONS } from '@lacrax/components/page/pieceIcons';
import { AgentText } from '@lacrax/components/talk/AgentText';
import { Asked } from '@lacrax/components/talk/Asked';
import { Working } from '@lacrax/components/talk/Working';
import { Face } from '@lacrax/components/who/Face';
import type { Talk } from '@lacrax/lib/api';
import { aiNames } from '@lacrax/utils/ais';
import { madeWords, stageWords } from '@lacrax/utils/pieces';
import styles from './AgentTalk.module.css';

// What the person has asked of it since the first day, and what whoever builds it did and said.
export function AgentTalk({ talk, isDraft }: { talk: Talk[]; isDraft: boolean }) {
  const t = useT();
  return talk.map(({ asked, images, attached, answer, by, made, stage, asked_at }, i) => (
    <Fragment key={i}>
      <Asked text={asked} images={images} attached={attached} />
      {(answer || stage || made.length > 0) && (
        <div className={styles.said}>
          <Face ai={by} size={24} thinks={!!stage} />
          <div>
            <h2 className={styles.author}>{aiNames[by]}</h2>
            {stage && <Working since={asked_at}>{stageWords(t, stage, isDraft)}</Working>}
            {made.length > 0 && (
              <ul className={styles.made} aria-label={t`What it did`}>
                {made.map((one, i) => {
                  const Icon = one.is_gone
                    ? CircleMinus
                    : one.kind
                      ? PIECE_ICONS[one.kind]
                      : UserRound;
                  const [did, what] = madeWords(t, one);
                  return (
                    <li key={i} className="arrives">
                      <Icon size={15} aria-hidden />
                      <span>
                        {did} <b>{what}</b>
                      </span>
                      <Check size={14} aria-hidden />
                    </li>
                  );
                })}
              </ul>
            )}
            {answer && <AgentText>{answer}</AgentText>}
          </div>
        </div>
      )}
    </Fragment>
  ));
}
