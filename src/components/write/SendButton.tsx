import { useT } from '@verbaly/react';
import { ArrowUp, Square } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import { STILL } from '@lacrax/hooks/useStill';
import styles from './SendButton.module.css';

// The one of every box where something is written. What it does is said by its name.
export function SendButton({
  name,
  disabled,
  onClick,
  onStop,
}: {
  name: string;
  disabled: boolean;
  onClick: () => void;
  // While its AI is at something, and there is nothing that can be sent.
  onStop?: () => void;
}) {
  const t = useT();
  const stops = disabled && onStop;
  // One takes the place of the other under the mouse: that click was for the one before.
  const last = useRef({ isStop: false, until: 0 });
  useLayoutEffect(() => {
    const isStop = !!stops;
    if (last.current.isStop === isStop) return;
    // Unless it is what the person writes that changes it: then they mean to send it.
    const isOwn = !isStop && !!onStop;
    last.current = { isStop, until: isOwn ? 0 : Date.now() + STILL };
  });
  const said = stops ? t`Stop` : name;
  return (
    <Button
      variant="primary"
      className={styles.send}
      aria-label={said}
      tip={said}
      disabled={disabled && !stops}
      // Held since it sent, it is still that same press.
      onKeyDown={(e) => e.repeat && e.preventDefault()}
      onClick={() => {
        if (Date.now() < last.current.until) return;
        if (stops) stops();
        else onClick();
      }}
    >
      {stops ? (
        <Square size={12} fill="currentColor" aria-hidden />
      ) : (
        <ArrowUp size={16} aria-hidden />
      )}
    </Button>
  );
}
