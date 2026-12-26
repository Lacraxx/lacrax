import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api } from '@lacrax/lib/api';

// How an agent is and all that was said to build it, read again as it changes.
export function useAgentPage(id: string) {
  const page = useLoad(id, () => api.agentPage(id), 'agent');
  useBackendEvent('tasks', () => void page.refresh());
  // While its AI writes, each piece is there as soon as it is whole.
  useBackendEvent<string>('conversation', (of) => {
    if (of === id) void page.refresh();
  });
  return page;
}
