import { useState } from 'react';
import { type Problem, toProblem } from '@lacrax/utils/problems';
import { useApp } from './context';

// Makes something new and goes to it. If it cannot be made, what was written stays.
export function useCreate(clear: () => void, goTo: (id: string) => void) {
  const { reload } = useApp();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Problem | null>(null);
  const create = async (make: () => Promise<string>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const id = await make();
      await reload();
      clear();
      goTo(id);
    } catch (e) {
      setError(toProblem(e));
      setBusy(false);
    }
  };
  return { busy, error, create };
}
