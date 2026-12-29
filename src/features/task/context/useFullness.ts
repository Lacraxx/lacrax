import { useApp } from '@lacrax/state/context';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Task } from '@lacrax/lib/api';

// How full the conversation of a task is, read again as its agent goes on.
export function useFullness({ id, since, compact_at, is_compacting }: Task) {
  const { settings } = useApp();
  const { last, refresh } = useLoad(
    `${id} ${since} ${compact_at || settings.compact_at} ${is_compacting}`,
    () => api.context(id, false),
  );
  useBackendEvent<string>('conversation', (of) => void (of === id && refresh()));
  return last;
}
