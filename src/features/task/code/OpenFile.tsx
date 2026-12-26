import { useT } from '@verbaly/react';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import type { DiffLine } from '@lacrax/lib/api';
import { explain, type Problem } from '@lacrax/utils/problems';
import { CodeLines } from './CodeLines';
import styles from './OpenFile.module.css';

// The file that is open, whole or only what changed in it, and its shape while it is read.
export function OpenFile({
  lines,
  error,
  path,
  diff,
}: {
  lines?: DiffLine[];
  error?: Problem;
  path: string;
  diff?: boolean;
}) {
  const t = useT();
  if (error) return <EmptyState>{explain(t, error)}</EmptyState>;
  if (lines) return <CodeLines lines={lines} path={path} diff={diff} />;
  return (
    <Skeleton name={t`Loading…`} className={styles.coming}>
      <Lines of={9} />
    </Skeleton>
  );
}
