import { useT } from '@verbaly/react';
import { Download, LoaderCircle } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Elapsed } from '@lacrax/components/who/Elapsed';
import { Button } from '@lacrax/components/ui/Button';
import { api } from '@lacrax/lib/api';
import { INSTALL_GIT } from '@lacrax/utils/links';
import { explain } from '@lacrax/utils/problems';
import styles from './MissingGit.module.css';

// Over the box of a project. Its agents work all the same: it stops nobody.
export function MissingGit() {
  const { git, run } = useApp();
  const t = useT();
  if (!git.isMissing) return null;
  const { installs, installing, error, install, stop } = git;
  const title = installing ? t`Installing Git` : t`Git is not on this PC`;
  return (
    <section className={styles.missing} aria-label={title}>
      {installing ? (
        <LoaderCircle size={16} className="spin blue" aria-hidden />
      ) : (
        <Download size={16} className="blue" aria-hidden />
      )}
      <div className="grow">
        <b>{title}</b>
        {installing ? (
          <small className="muted">
            <code>{installs}</code>
            <span className={styles.took}>
              <Elapsed since={installing} />
            </span>
          </small>
        ) : (
          <small className={error ? 'red selectable' : 'muted'} role={error ? 'alert' : undefined}>
            {error
              ? explain(t, error)
              : t`Without it you cannot go back to how your files were, nor make a commit.`}
          </small>
        )}
      </div>
      {installing ? (
        <Button variant="quiet" onClick={stop}>
          {t`Stop`}
        </Button>
      ) : (
        <>
          {(error || !installs) && (
            <Button
              variant={installs ? 'quiet' : undefined}
              onClick={() => void run(() => api.openLink(INSTALL_GIT))}
            >
              {t`How to install Git`}
            </Button>
          )}
          {installs && (
            <Button variant="primary" tip={installs} onClick={() => void install()}>
              {error ? t`Try again` : t`Install Git`}
            </Button>
          )}
        </>
      )}
    </section>
  );
}
