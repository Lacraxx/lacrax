import { useT } from '@verbaly/react';
import { useNow } from '@lacrax/hooks/useNow';
import { formatSeconds } from '@lacrax/utils/format';

// For how long it has been at it. Out of what is read aloud: it would be said every second.
export function Elapsed({
  since,
  from = 0,
}: {
  since: number;
  // In seconds: before that, nobody is waiting yet.
  from?: number;
}) {
  const t = useT();
  const seconds = Math.max(0, Math.floor((useNow(1000) - since) / 1000));
  if (seconds < from) return null;
  return <time aria-hidden>{formatSeconds(t, seconds)}</time>;
}
