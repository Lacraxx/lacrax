import { useT } from '@verbaly/react';
import { Mic } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { Popover } from '@lacrax/components/ui/Popover';
import { api } from '@lacrax/lib/api';
import { explain } from '@lacrax/utils/problems';
import type { useDictation } from './useDictation';
import styles from './DictateButton.module.css';

const RESTS = 120;

// To speak instead of writing. If it cannot be, it says why right there, and what to do.
export function DictateButton({ dictation }: { dictation: ReturnType<typeof useDictation> }) {
  const app = useApp();
  const t = useT();
  const { lack, prepare, begin } = dictation;
  const panel = useRef<HTMLDivElement>(null);
  // Nobody pressed it to see this: it opens by itself. The tests have no popovers.
  useEffect(() => {
    if (lack) panel.current?.showPopover?.();
  }, [lack]);
  // It weighs too much to open it for who only goes past.
  const stays = useRef<ReturnType<typeof setTimeout>>(undefined);
  const pass = () => clearTimeout(stays.current);
  useEffect(() => pass, []);
  const name = t`Dictate`;
  return (
    <Popover
      ref={panel}
      name={name}
      side="end"
      className={styles.panel}
      button={({ style }) => (
        <IconButton
          name={name}
          tip={t`Dictate (Ctrl M)`}
          style={style}
          // It takes a moment to open: it begins when the person is about to press.
          onPointerEnter={() => (stays.current = setTimeout(prepare, RESTS))}
          onPointerLeave={pass}
          onClick={begin}
        >
          <Mic size={16} aria-hidden />
        </IconButton>
      )}
    >
      {(close) =>
        lack && (
          <>
            <b>
              {lack === 'none'
                ? t`There is no microphone`
                : lack === 'blocked'
                  ? t`Windows does not let Lacrax use the microphone`
                  : t`You cannot dictate right now`}
            </b>
            <p className="muted">
              {lack === 'none'
                ? t`Connect one and try again.`
                : lack === 'blocked'
                  ? t`Turn it on in its settings, in Privacy, Microphone, and try again.`
                  : explain(t, lack)}
            </p>
            <div className={styles.choices}>
              {lack === 'blocked' && (
                <Button onClick={() => void app.run(api.openMicrophoneSettings)}>
                  {t`Open that page`}
                </Button>
              )}
              <Button
                variant={lack === 'blocked' ? 'quiet' : undefined}
                onClick={() => {
                  close();
                  begin();
                }}
              >
                {t`Try again`}
              </Button>
            </div>
          </>
        )
      }
    </Popover>
  );
}
