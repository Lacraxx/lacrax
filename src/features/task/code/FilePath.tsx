import { classes } from '@lacrax/utils/classes';
import styles from './FilePath.module.css';

// Where a file is, and its name, which is what it is known by.
export function FilePath({ path, className }: { path: string; className?: string }) {
  const cut = path.lastIndexOf('/') + 1;
  return (
    <span className={classes(styles.path, 'code', className)} data-tip={path}>
      <span className={classes(styles.folder, 'truncate')}>{path.slice(0, cut)}</span>
      <span className={classes(styles.name, 'truncate')}>{path.slice(cut)}</span>
    </span>
  );
}
