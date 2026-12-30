import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { ConfirmDialog } from '@lacrax/components/page/ConfirmDialog';
import { Button } from '@lacrax/components/ui/Button';
import { Dialog } from '@lacrax/components/ui/Dialog';
import { api, type Project } from '@lacrax/lib/api';
import { isActive } from '@lacrax/utils/tasks';

// Out of Lacrax, and nothing else. With a task at work nobody would see what it does, so it stays.
export function RemoveProjectDialog({
  project: { id, name },
  onClose,
}: {
  project: Project;
  onClose: () => void;
}) {
  const app = useApp();
  const t = useT();
  const own = app.tasks.filter((task) => task.project === id);
  const many = own.filter(isActive).length;
  if (many > 0)
    return (
      <Dialog
        name={t`${name} cannot be removed yet`}
        width={460}
        onClose={onClose}
        actions={
          <>
            <Button
              variant="primary"
              onClick={() => {
                onClose();
                app.openPlace('project', id);
              }}
            >
              {t`See its tasks`}
            </Button>
            <Button onClick={onClose}>{t`Cancel`}</Button>
          </>
        }
      >
        <p>
          {t`{${many} | one: It has # task at work. Stop it first, or wait for it to end. | other: It has # tasks at work. Stop them first, or wait for them to end.}`}
        </p>
      </Dialog>
    );
  const remove = async () => {
    await app.run(() => api.removeProject(id));
    await app.reload();
    onClose();
  };
  return (
    <ConfirmDialog
      name={t`Remove ${name} from Lacrax?`}
      lose={t`Remove`}
      onLose={() => void remove()}
      onClose={onClose}
    >
      <p>{t`Your folder stays as it is.`}</p>
      <p className="muted">
        {own.length
          ? t`Its tasks are no longer seen, and they are back if you add the folder again.`
          : t`You can add it again whenever you want.`}
        {app.allowed.some((x) => x.project === id) &&
          ` ${t`The commands that you always allow in it are forgotten.`}`}
      </p>
    </ConfirmDialog>
  );
}
