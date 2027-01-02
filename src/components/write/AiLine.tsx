import type { ReactNode } from 'react';
import { Choice } from '@lacrax/components/ui/Choice';
import { Meter } from '@lacrax/components/ui/Meter';
import { Face } from '@lacrax/components/who/Face';
import { useUsage } from '@lacrax/hooks/useUsage';
import { type AiInfo, aiName } from '@lacrax/utils/ais';
import styles from './AiLine.module.css';

// One of the AIs to choose from, with what is used of its plan: that is often why it is chosen.
export function AiLine({
  ai,
  note,
  isChosen,
  onChoose,
}: {
  ai: AiInfo;
  note?: ReactNode;
  isChosen: boolean;
  onChoose: () => void;
}) {
  const { words, tone, used } = useUsage(ai);
  return (
    <Choice
      picture={<Face ai={ai.id} size={24} />}
      name={aiName(ai.id)}
      mark={ai.name && <span className={styles.account}>{ai.name}</span>}
      note={note}
      end={
        words && (
          <span className={styles.used}>
            <span className={tone}>{words}</span>
            {used !== undefined && (
              <span aria-hidden>
                <Meter name="" used={used} />
              </span>
            )}
          </span>
        )
      }
      isChosen={isChosen}
      onChoose={onChoose}
    />
  );
}
