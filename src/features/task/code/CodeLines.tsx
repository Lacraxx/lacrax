import { useT } from '@verbaly/react';
import { CodeText } from '@lacrax/components/talk/CodeText';
import { classes } from '@lacrax/utils/classes';
import styles from './CodeLines.module.css';

const MAX_LINES = 4000;

export function CodeLines({ lines, path }: { lines: string[]; path: string }) {
  const t = useT();
  const language = path.split('.').pop()!.toLowerCase();
  return (
    <div
      className={classes(styles.code, 'code selectable')}
      tabIndex={0}
      role="region"
      aria-label={t`Contents of ${path}`}
    >
      {lines.slice(0, MAX_LINES).map((text, i) => (
        <div key={i}>
          <span className={styles.number} aria-hidden>
            {i + 1}
          </span>
          <CodeText text={text} language={language} className={styles.line} />
        </div>
      ))}
      {lines.length > MAX_LINES && (
        <p className={classes(styles.rest, 'muted')}>
          {t`Showing ${MAX_LINES} lines of ${lines.length}. Open the rest in your editor.`}
        </p>
      )}
    </div>
  );
}
