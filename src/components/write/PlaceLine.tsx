import { useT } from '@verbaly/react';
import { GitBranch } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useOnFocus } from '@lacrax/hooks/useOnFocus';
import { api } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { PlaceMenu } from './PlaceMenu';
import styles from './PlaceLine.module.css';

// Under the box: where it works, on which branch, and what that means for the files there.
export function PlaceLine({
  project,
  agent,
  onChange,
}: {
  // Empty: a chat.
  project: string;
  agent?: string;
  onChange: (project: string) => void;
}) {
  const app = useApp();
  const t = useT();
  const isThere = !!app.project(project);
  return (
    <div className={classes(styles.line, 'muted')}>
      <PlaceMenu project={project} onChange={onChange} />
      {isThere && <Branch key={project} project={project} />}
      <p className={styles.note}>
        {isThere
          ? t`It works in your folder, with everything as you have it now.`
          : agent
            ? t`With no project, ${agent} sees no folder of yours.`
            : t`A conversation. It opens no folder of yours.`}
      </p>
    </div>
  );
}

// The one that the person has open. They change it in another window.
function Branch({ project }: { project: string }) {
  const t = useT();
  const { data, refresh } = useLoad(project, () => api.projectPage(project), 'project');
  useOnFocus(refresh);
  if (!data?.branch) return null;
  return (
    <span className={styles.branch} data-tip={t`The branch you have open`}>
      <GitBranch size={14} aria-hidden />
      <span className="visually-hidden">{t`Branch`} </span>
      <span className="truncate">{data.branch}</span>
    </span>
  );
}
