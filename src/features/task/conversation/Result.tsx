import { useT } from '@verbaly/react';
import { Check, FileDiff, X } from 'lucide-react';
import { Button } from '@lacrax/components/ui/Button';
import { classes } from '@lacrax/utils/classes';
import { outcomeOf, type Step } from '@lacrax/utils/turns';
import { ChangeCount } from '@lacrax/features/task/code/ChangeCount';
import styles from './Result.module.css';

// What is different once it has answered: the files that it changed, and how the tests came out.
export function Result({ steps, onOpen }: { steps: Step[]; onOpen: () => void }) {
  const t = useT();
  const { files, added, removed, tests } = outcomeOf(steps);
  const [many, first] = [files.length, files[0]];
  const passed = tests?.passed ?? 0;
  const Sign = !tests ? FileDiff : tests.hasFailed ? X : Check;
  return (
    <div className={classes(styles.result, 'appears')}>
      <span className={styles.sign} data-tests={tests && (tests.hasFailed ? 'failed' : 'passed')}>
        <Sign size={15} aria-hidden />
      </span>
      <div className="grow">
        <p className={styles.files}>
          <span className="truncate">
            {t`{${many} | one: ${first} changed | other: # files changed}`}
          </span>
          {added + removed > 0 && <ChangeCount added={added} removed={removed} />}
        </p>
        {tests && (
          <small className={tests.hasFailed ? 'red' : 'muted'}>
            {tests.hasFailed
              ? t`The tests failed`
              : passed
                ? t`{${passed} | one: # test passed | other: # tests passed}`
                : t`The tests passed`}
          </small>
        )}
      </div>
      <Button onClick={onOpen}>{t`See the changes`}</Button>
    </div>
  );
}
