import { useT } from '@verbaly/react';
import { useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useDraft } from '@lacrax/hooks/useDraft';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Task } from '@lacrax/lib/api';
import { type Problem, toProblem } from '@lacrax/utils/problems';

// The words of a PR while they are written, where it would go, and publishing it.
export function usePull(task: Task, onClose: () => void) {
  const app = useApp();
  const t = useT();
  const { data: check, error, refresh } = useLoad(task.id, () => api.checkPull(task.id));
  const [draft, write, clear] = useDraft<{ title?: string; text?: string }>(`pull ${task.id}`, {});
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Problem | null>(null);
  const isGone = useRef(false);
  const title = draft.title ?? task.title;
  const text = draft.text ?? check?.text ?? '';
  // One that is already open keeps the words it has.
  const isOpen = !!check?.target.url;
  const canPublish = !!check && !busy && (isOpen || !!title.trim());

  const close = () => {
    isGone.current = true;
    onClose();
  };
  const publish = async () => {
    if (!check || !canPublish) return;
    setBusy(true);
    setRefused(null);
    try {
      await api.publish(task.id, check.target, title.trim(), text);
    } catch (e) {
      // With the dialog closed meanwhile, it is said where the rest of the problems are.
      if (isGone.current) return void app.run(() => Promise.reject(e));
      setRefused(toProblem(e));
      await refresh();
      return setBusy(false);
    }
    clear();
    await app.run(app.reload, isOpen ? t`The new work is in the PR.` : t`PR created.`);
    if (!isGone.current) close();
  };
  return {
    check,
    isOpen,
    problem: refused ?? error,
    title,
    text,
    change: (words: typeof draft) => write({ ...draft, ...words }),
    busy,
    canPublish,
    publish,
    close,
    refresh,
  };
}
