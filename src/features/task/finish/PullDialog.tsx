import { useT } from '@verbaly/react';
import { ArrowRight, GitPullRequest, Plus, TriangleAlert } from 'lucide-react';
import { useId, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Dialog } from '@lacrax/components/ui/Dialog';
import { FormField } from '@lacrax/components/ui/FormField';
import { Input } from '@lacrax/components/ui/Input';
import { Bone, Lines, Skeleton } from '@lacrax/components/ui/Skeleton';
import { TextArea } from '@lacrax/components/ui/TextArea';
import type { PullCheck, PullTarget, Task } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { explain } from '@lacrax/utils/problems';
import { pullName } from '@lacrax/utils/tasks';
import { AskIcon } from '@lacrax/features/task/propose/AskIcon';
import { WordsNote } from '@lacrax/features/task/propose/WordsNote';
import { usePull } from './usePull';
import styles from './PullDialog.module.css';

// The only thing that leaves this PC: where it goes, with what words and who can read it.
export function PullDialog({ task, onClose }: { task: Task; onClose: () => void }) {
  const app = useApp();
  const t = useT();
  const pull = usePull(task, onClose);
  const { check, isOpen, problem, title, text, change, busy, close, writing, writtenBy } = pull;
  const about = useId();
  // The one who opened it by hand is about to write in it.
  const [isAdding, setAdding] = useState(false);
  const isUnconnected =
    problem?.reason === 'github_missing' || problem?.reason === 'github_signed_out';
  // Once it goes up nothing takes it back: closing is not cancelling.
  const canCancel = !busy;
  return (
    <Dialog
      name={isOpen ? t`Upload the new work` : t`Create a PR`}
      width={620}
      close={t`Close`}
      className={styles.pull}
      onClose={close}
      actions={
        <>
          {isUnconnected ? (
            <Button
              variant="primary"
              onClick={() => {
                close();
                app.openDialog('connections');
              }}
            >
              {t`Connect GitHub`}
            </Button>
          ) : check ? (
            <Button
              variant="primary"
              disabled={!pull.canPublish}
              aria-describedby={about}
              onClick={() => void pull.publish()}
            >
              {busy ? t`Uploading…` : isOpen ? t`Upload` : t`Create PR`}
            </Button>
          ) : (
            problem && <Button onClick={() => void pull.refresh()}>{t`Try again`}</Button>
          )}
          {canCancel && (
            <Button variant="quiet" onClick={close}>
              {t`Cancel`}
            </Button>
          )}
        </>
      }
    >
      {check && (
        <>
          <Route from={task.branch} to={check.target} />
          {!isOpen && (
            <>
              <FormField label={t`Title`}>
                <Input
                  autoFocus
                  aria-label={t`Title`}
                  maxLength={256}
                  value={title}
                  onChange={(e) => change({ title: e.target.value })}
                  end={
                    <AskIcon
                      name={t`Propose the title and the description`}
                      writing={writing}
                      undo={pull.undo}
                    />
                  }
                />
              </FormField>
              <WordsNote writing={writing} />
              {text === undefined ? (
                <Button
                  variant="faint"
                  className={styles.add}
                  onClick={() => {
                    setAdding(true);
                    change({ text: '' });
                  }}
                >
                  <Plus size={14} aria-hidden />
                  {t`Add a description`}
                </Button>
              ) : (
                <FormField
                  label={writtenBy ? t`Description, proposed by ${writtenBy}` : t`Description`}
                >
                  <TextArea
                    autoFocus={isAdding}
                    rows={8}
                    value={text}
                    onChange={(e) => change({ text: e.target.value })}
                  />
                </FormField>
              )}
            </>
          )}
          <About id={about} check={check} />
        </>
      )}
      {problem ? (
        <p className="red selectable" role="alert">
          {explain(t, problem)}
        </p>
      ) : (
        !check && (
          <Skeleton name={t`Asking GitHub…`} className={styles.coming}>
            <Bone width="64%" />
            {!task.pull_request && <Bone width="100%" height={32} />}
            <Lines of={2} />
          </Skeleton>
        )
      )}
    </Dialog>
  );
}

function Route({ from, to: { repo, is_public, base } }: { from: string; to: PullTarget }) {
  const t = useT();
  return (
    <p className={classes(styles.route, 'selectable')}>
      <GitPullRequest size={16} className="muted" aria-hidden />
      <b>{repo}</b>
      <span className="muted">{is_public ? t`Public` : t`Private`}</span>
      <code>{from}</code>
      <ArrowRight size={14} className="muted" role="img" aria-label={t`into`} />
      <code>{base}</code>
    </p>
  );
}

// What happens on pressing, and what the person may not count on. Once out, it is out.
function About({ id, check }: { id: string; check: PullCheck }) {
  const t = useT();
  const { target, own_commits, skips_hook } = check;
  const { url, login } = target;
  const openPull = pullName(url);
  const surprises = [
    target.is_public && t`The repository is public: anyone can read the code and the text.`,
    own_commits > 0 &&
      t`{${own_commits} | one: # commit of yours goes with it, because GitHub does not have it yet. | other: # commits of yours go with it, because GitHub does not have them yet.}`,
    skips_hook &&
      t`This project checks something before each push (pre-push), and Lacrax does not run it.`,
  ].filter((text) => !!text) as string[];
  return (
    <div id={id} className={styles.about}>
      <p className="muted">
        {url
          ? t`It goes to ${openPull}, which is already open, with your account ${login}.`
          : t`When you press the button, the branch is uploaded and the PR is published with your account ${login}. Until then, nothing leaves your PC.`}
      </p>
      {surprises.length > 0 && (
        <ul>
          {surprises.map((text) => (
            <li key={text}>
              <TriangleAlert size={14} className="amber" aria-hidden />
              {text}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
