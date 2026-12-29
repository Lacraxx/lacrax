import { useT } from '@verbaly/react';
import { Check, Copy } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { IconButton } from '@lacrax/components/ui/IconButton';
import styles from './CopyButton.module.css';

const SHOWN = 1500;

// It copies a text and says so itself, for a moment: nothing else has to.
export function CopyButton({
  text,
  name,
  variant,
  disabled,
}: {
  text: string;
  // Only its icon, for where there is no room: what it copies.
  name?: string;
  variant?: 'faint';
  disabled?: boolean;
}) {
  const { run } = useApp();
  const t = useT();
  const [isCopied, setCopied] = useState(false);
  useEffect(() => {
    if (!isCopied) return;
    const i = setTimeout(() => setCopied(false), SHOWN);
    return () => clearTimeout(i);
  }, [isCopied]);
  const copy = async () => setCopied(await run(() => navigator.clipboard.writeText(text)));
  const icon = isCopied ? <Check size={14} aria-hidden /> : <Copy size={14} aria-hidden />;
  // Both take their place in the button, so that what is next to it does not move.
  const [copies, copied] = [t`Copy`, t`Copied`];
  if (name)
    return (
      <IconButton name={isCopied ? copied : name} disabled={disabled} onClick={() => void copy()}>
        {icon}
      </IconButton>
    );
  return (
    <Button variant={variant} disabled={disabled} onClick={() => void copy()}>
      {icon}
      <span className={styles.words} aria-live="polite">
        <span aria-hidden={isCopied}>{copies}</span>
        <span aria-hidden={!isCopied}>{copied}</span>
      </span>
    </Button>
  );
}
