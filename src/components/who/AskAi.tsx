import type { ComponentProps } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import type { Proposer } from '@lacrax/state/useProposer';
import { AiOrb } from './AiOrb';

// What an AI can write for the person. It fills something in, and never sends, runs or publishes.
export function AskAi({
  by,
  disabled,
  children,
  ...rest
}: { by: Proposer } & Omit<ComponentProps<typeof Button>, 'tip'>) {
  return (
    <Button tip={by.cost} disabled={disabled || !by.isReady} {...rest}>
      <AiOrb ai={by.ai} />
      {children}
    </Button>
  );
}
