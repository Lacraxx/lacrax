import { useT } from '@verbaly/react';
import { ExternalLink, GitMerge, GitPullRequest } from 'lucide-react';
import { Fragment, type ReactNode, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Bone, Skeleton } from '@lacrax/components/ui/Skeleton';
import { api, type Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { emptyPrompt, fileList } from '@lacrax/utils/tasks';
import { CommitMessage } from './CommitMessage';
import { type Offer, offersOf } from './offers';
import { PullDialog } from './PullDialog';
import { useStanding } from './useStanding';
import styles from './MergeOffer.module.css';

// Where the work of a closed task is, and how it gets to the folder of the person or to GitHub.
export function MergeOffer({ task }: { task: Task }) {
  const app = useApp();
  const t = useT();
  const { standing, isConnected, refresh } = useStanding(task);
  const [busy, setBusy] = useState(false);
  const [isPublishing, setPublishing] = useState(false);
  const { pull_request } = task;
  const { line, offers } = offersOf(t, task, standing);
  const run = async (action: () => Promise<unknown>, notice?: string) => {
    if (busy) return;
    setBusy(true);
    await app.run(action, notice);
    await refresh();
    setBusy(false);
  };

  const { into = '', files: found = [] } = standing.check ?? {};
  const askTheAgent = () => {
    const files = fileList(t, found);
    const text = t`${into} changed while you worked, and your branch clashes with it in ${files}. Merge ${into} into your branch, solve it keeping what both sides wanted, and commit it.`;
    return run(() => api.send(task.id, { ...emptyPrompt(task), text }), t`Message sent.`);
  };
  const publish = (what: string) => (
    <Button
      variant={pull_request ? undefined : 'quiet'}
      disabled={busy}
      onClick={() => (isConnected ? setPublishing(true) : app.openDialog('connections'))}
    >
      <GitPullRequest size={14} aria-hidden />
      {isConnected ? what : t`Connect GitHub`}
    </Button>
  );
  const buttons: Record<Offer, ReactNode> = {
    another_pull: publish(t`Create another PR`),
    upload: publish(t`Upload the new work`),
    new_pull: publish(t`Create a PR`),
    merge: (
      <Button
        variant={pull_request ? 'quiet' : undefined}
        disabled={busy}
        onClick={() => void run(() => api.merge(task.id, into))}
      >
        <GitMerge size={14} aria-hidden />
        {t`Merge into ${into}`}
      </Button>
    ),
    solve: (
      <Button disabled={busy} onClick={() => void askTheAgent()}>
        {t`Ask the agent to solve it`}
      </Button>
    ),
    open_folder: (
      <Button variant="quiet" onClick={() => void run(() => api.openProject(task.project))}>
        {t`Open your folder`}
      </Button>
    ),
    see_pull: (
      <Button variant="quiet" onClick={() => void run(() => api.openLink(pull_request))}>
        <ExternalLink size={14} aria-hidden />
        {t`See it on GitHub`}
      </Button>
    ),
  };
  return (
    <div className={styles.offer}>
      <p className={classes(styles.text, 'muted selectable')} role="status">
        {line}
      </p>
      <div className={styles.actions}>
        {!standing.check && !standing.error && (
          <Skeleton name={t`Loading…`}>
            <Bone width={150} height={32} />
          </Skeleton>
        )}
        {offers.map((offer) => (
          <Fragment key={offer}>{buttons[offer]}</Fragment>
        ))}
      </div>
      {standing.check?.fit === 'placed' && <CommitMessage task={task.id} />}
      {isPublishing && (
        <PullDialog
          task={task}
          onClose={() => {
            setPublishing(false);
            void refresh();
          }}
        />
      )}
    </div>
  );
}
