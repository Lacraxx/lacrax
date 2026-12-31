import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { ConfirmDialog } from '@lacrax/components/page/ConfirmDialog';
import { forgetLoaded, useLoad } from '@lacrax/hooks/useLoad';
import { api, type Task } from '@lacrax/lib/api';
import { programNames } from '@lacrax/utils/ais';
import { isChat, titleOf } from '@lacrax/utils/tasks';

// A conversation goes away for good. What was done in a project is of the person, and stays there.
export function DeleteTaskDialog({ task, onClose }: { task: Task; onClose: () => void }) {
  const app = useApp();
  const t = useT();
  const [title, program] = [titleOf(t, task), programNames[task.ai]];
  const name = t`Delete “${title}”?`;
  const said = useLoad(task.id, () => api.conversation(task.id));
  const hasAside = said.data?.some((m) => m.aside);
  const remove = async () => {
    const isGone = await app.run(() => api.deleteTask(task.id));
    if (isGone) {
      forgetLoaded();
      await app.reload();
    }
    onClose();
  };
  return (
    <ConfirmDialog
      name={name}
      isReady={!!(said.data || said.error)}
      lose={t`Delete`}
      onLose={() => void remove()}
      onClose={onClose}
    >
      <p>
        {isChat(task)
          ? t`What was said, what was attached and the files it wrote are deleted from Lacrax.`
          : t`What was said and what was attached are deleted from Lacrax. Your project stays as it is.`}
      </p>
      {task.is_apart && <p>{t`What it did is not in your project yet, and it is lost too.`}</p>}
      {hasAside && <p>{t`What you put aside on going back is lost too: it is nowhere else.`}</p>}
      <p className="muted">
        {t`It cannot be undone. ${program} keeps its own history, which Lacrax does not touch.`}
      </p>
    </ConfirmDialog>
  );
}
