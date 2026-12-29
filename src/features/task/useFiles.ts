import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type FileChange, type Task } from '@lacrax/lib/api';

// The files of a task as its agent has them. With another count of changes, they may be others.
export const useFiles = (task: Task, changes: FileChange[], isWanted = true) =>
  useLoad(
    isWanted ? `${task.id} ${task.since} ${changes.length}` : '',
    async () => (isWanted ? api.files(task.id) : []),
    'files',
  );
