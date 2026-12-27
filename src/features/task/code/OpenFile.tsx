import { useT } from '@verbaly/react';
import { EmptyState } from '@lacrax/components/ui/EmptyState';
import { explain, type Problem } from '@lacrax/utils/problems';
import { CodeLines } from './CodeLines';
import { ComingLines } from './ComingLines';

// The file that is open, and its shape while it is read.
export function OpenFile({
  lines,
  error,
  path,
}: {
  lines?: string[];
  error?: Problem;
  path: string;
}) {
  const t = useT();
  if (error) return <EmptyState>{explain(t, error)}</EmptyState>;
  return lines ? <CodeLines lines={lines} path={path} /> : <ComingLines />;
}
