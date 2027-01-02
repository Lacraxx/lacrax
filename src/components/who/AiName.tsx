import { type AiInfo, aiName } from '@lacrax/utils/ais';

// "Claude" and, with more than one of its accounts, which one it is, in gray.
export function AiName({ ai }: { ai: Pick<AiInfo, 'id' | 'name'> }) {
  return (
    <>
      {aiName(ai.id)}
      {ai.name && <span className="muted"> {ai.name}</span>}
    </>
  );
}
