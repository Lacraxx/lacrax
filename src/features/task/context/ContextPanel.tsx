import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Segments } from '@lacrax/components/ui/Segments';
import { Bone, Skeleton } from '@lacrax/components/ui/Skeleton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Context, type Task } from '@lacrax/lib/api';
import { partName, pointsOf, TELLS_PARTS } from '@lacrax/utils/context';
import { formatAmount } from '@lacrax/utils/format';
import { isActive } from '@lacrax/utils/tasks';
import { CompactNow } from './CompactNow';
import styles from './ContextPanel.module.css';

// What fills a conversation, near where it is summed up by itself, and summing it up now.
export function ContextPanel({
  task,
  full,
  close,
}: {
  task: Task;
  full: Context;
  close: () => void;
}) {
  const app = useApp();
  const t = useT();
  const { data, last, error } = useLoad(`${task.id} ${task.since} ${task.is_compacting}`, () =>
    api.context(task.id, true),
  );
  const used = full.used || data?.used || 0;
  const limit = full.limit || data?.limit || 0;
  const parts = last?.parts ?? [];
  const isComing = TELLS_PARTS[task.ai] && !last && !error;
  const near = formatAmount(t, limit);
  const bars = parts.length ? parts : [{ kind: 'talk' as const, tokens: used }];
  const byItself = t`It compacts by itself near`;
  return (
    <>
      <div className={styles.inside}>
        <p className={styles.top}>
          <b>{t`Context`}</b>
          <span>
            {used > 0 && <b>{formatAmount(t, used)}</b>} {limit > 0 && t`of ${near}`}
          </span>
        </p>
        <div className={styles.bar} aria-hidden>
          {bars.map(({ kind, tokens }) => (
            <i
              key={kind}
              data-kind={kind}
              style={{ width: `${limit ? (tokens / limit) * 100 : 0}%` }}
            />
          ))}
        </div>
        {isComing && (
          <Skeleton name={t`Asking what fills it…`} className={styles.coming}>
            <Bone width="58%" />
            <Bone width="46%" />
            <Bone width="50%" />
          </Skeleton>
        )}
        {parts.length > 0 && (
          <ul className={styles.parts}>
            {parts.map(({ kind, tokens }) => (
              <li key={kind}>
                <i data-kind={kind} aria-hidden />
                <span>{partName(t, kind)}</span>
                <span>{formatAmount(t, tokens)}</span>
              </li>
            ))}
          </ul>
        )}
        <h4 aria-hidden>{byItself}</h4>
        <Segments
          name={byItself}
          isWide
          options={pointsOf(full.most).map((n) => [String(n), formatAmount(t, n)] as const)}
          chosen={String(limit)}
          onChoose={(n) => void app.run(() => api.setCompactAt(task.id, Number(n)))}
        />
        {isActive(task) && <p className={styles.later}>{t`From the next message on`}</p>}
      </div>
      <CompactNow task={task} close={close} />
    </>
  );
}
