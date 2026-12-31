import { useState } from 'react';
import { type Problem, toProblem } from '@lacrax/utils/problems';
import { useApp } from './context';

// Makes something new and goes to it. If it cannot be made, what was written stays, and it says so.
export function useCreate(clear: () => void, goTo: (id: string) => void) {
  const { reload } = useApp();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Problem | null>(null);
  const create = async (make: () => Promise<string>) => {
    if (busy) return false;
    setBusy(true);
    setError(null);
    try {
      const id = await make();
      await reload();
      clear();
      goTo(id);
      return true;
    } catch (e) {
      setError(toProblem(e));
      setBusy(false);
      return false;
    }
  };
  return { busy, error, create };
}
