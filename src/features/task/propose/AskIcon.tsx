import { useT } from '@verbaly/react';
import { Undo2 } from 'lucide-react';
import { useRef } from 'react';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { IconButton } from '@lacrax/components/ui/IconButton';
import type { Writing } from './useToAvoid';
import styles from './AskIcon.module.css';

// At the end of the box that an AI can fill in: its sphere, and the way back to what there was.
export function AskIcon({
  name,
  writing: { by, isWriting, ask, stop },
  undo,
}: {
  name: string;
  writing: Writing;
  undo?: () => void;
}) {
  const t = useT();
  const sphere = useRef<HTMLButtonElement>(null);
  return (
    <>
      {undo && !isWriting && (
        <IconButton
          name={t`Put back what there was`}
          className={styles.icon}
          onClick={() => {
            undo();
            // This one goes away, and the keyboard goes on from the one next to it.
            sphere.current?.focus();
          }}
        >
          <Undo2 size={15} aria-hidden />
        </IconButton>
      )}
      <IconButton
        ref={sphere}
        name={isWriting ? t`Stop` : name}
        tip={isWriting ? t`Stop` : by.tip}
        className={styles.icon}
        disabled={!isWriting && !by.isReady}
        onClick={isWriting ? stop : ask}
      >
        <AiOrb ai={by.ai} state={isWriting ? 'working' : by.isReady ? 'rest' : 'spent'} />
      </IconButton>
    </>
  );
}
