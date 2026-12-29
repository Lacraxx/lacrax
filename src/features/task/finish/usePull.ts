import { useT } from '@verbaly/react';
import { useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useDraft } from '@lacrax/hooks/useDraft';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Task } from '@lacrax/lib/api';
import { useWords } from '@lacrax/features/task/propose/useWords';
import { type Problem, toProblem } from '@lacrax/utils/problems';

interface Written {
  title?: string;
  // Its description. Nothing: the person has not asked for one, and it goes without it.
  text?: string;
  // Which AI wrote them, and what there was before.
  by?: string;
  before?: Written;
}

// The words of a PR while they are written, where it would go, and publishing it.
export function usePull(task: Task, onClose: () => void) {
  const app = useApp();
  const t = useT();
  const { data: check, error, refresh } = useLoad(task.id, () => api.checkPull(task.id));
  const [draft, write, clear] = useDraft<Written>(`pull ${task.id}`, {});
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Problem | null>(null);
  const isGone = useRef(false);
  const title = draft.title ?? task.title;
  const { text } = draft;
  const writing = useWords(task.id, 'pull', (words) =>
    write({
      title: words.title,
      text: words.text,
      by: writing.by.name,
      before: { title: draft.title, text, by: draft.by },
    }),
  );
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
    // What goes out is what the person has in front.
    writing.stop();
    try {
      await api.publish(task.id, check.target, title.trim(), text ?? '');
    } catch (e) {
      // With the dialog closed meanwhile, it is said where the rest of the problems are.
      if (isGone.current) return void app.run(() => Promise.reject(e));
      setRefused(toProblem(e));
      await refresh();
      return setBusy(false);
    }
    clear();
    // With its dialog closed the person may be anywhere: this is the only place that says it.
    const told = { title: isOpen ? t`The new work is in the PR` : t`PR created`, about: title };
    await app.run(app.reload, isGone.current ? told : undefined);
    if (!isGone.current) close();
  };
  return {
    check,
    isOpen,
    problem: refused ?? error,
    title,
    text,
    change: (words: Written) => write({ ...draft, ...words }),
    writing,
    writtenBy: draft.by,
    undo: draft.before && (() => write(draft.before!)),
    busy,
    canPublish,
    publish,
    close,
    refresh,
  };
}
