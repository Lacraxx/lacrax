import { useT } from '@verbaly/react';
import { Square } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { MicrophoneMenu } from './MicrophoneMenu';
import type { useDictation } from './useDictation';
import { Wave } from './Wave';
import styles from './DictationBar.module.css';

// In the place of the menus while the person speaks: that they are heard, and how to stop.
export function DictationBar({ dictation }: { dictation: ReturnType<typeof useDictation> }) {
  const t = useT();
  const { stage, isSilent, loud, share, stop } = dictation;
  const button = useRef<HTMLButtonElement>(null);
  // The field is not there while the person speaks. Here the space bar stops, and Enter sends.
  useEffect(() => button.current?.focus({ preventScroll: true }), []);
  return (
    <>
      <div className={styles.bar} data-silent={isSilent || undefined}>
        {stage === 'listening' && (
          <>
            <span role="status" className="visually-hidden">{t`Listening`}</span>
            <Wave loud={loud} />
            {isSilent && (
              <>
                <span role="status" className="muted">{t`I cannot hear you.`}</span>
                <MicrophoneMenu />
              </>
            )}
          </>
        )}
        {stage === 'waiting' && (
          <span role="status" className="muted">
            {t`Getting the voice ready, {${share}:percent}…`}
          </span>
        )}
        {stage === 'reading' && <span role="status" className="muted">{t`Reading it again…`}</span>}
      </div>
      {stage !== 'reading' && (
        <IconButton
          ref={button}
          data-stop
          name={t`Stop dictating`}
          tip={t`Stop dictating (Ctrl M)`}
          className={styles.stop}
          onClick={() => void stop()}
        >
          <Square size={13} fill="currentColor" aria-hidden />
        </IconButton>
      )}
    </>
  );
}
