import { useT } from '@verbaly/react';
import { ArrowsToAxisDashedHorizontal, Check } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { useStill } from '@lacrax/hooks/useStill';
import { api, type Task } from '@lacrax/lib/api';
import { isActive } from '@lacrax/utils/tasks';
import styles from './CompactNow.module.css';

// Summing it up cannot be undone: it is asked first, right there. At work, it waits for its end.
export function CompactNow({ task, close }: { task: Task; close: () => void }) {
  const app = useApp();
  const t = useT();
  const [isAsking, setAsking] = useState(false);
  const { id, compacts_next, is_compacting } = task;
  // With no plan left it could not either.
  const isLater = isActive(task) || task.status === 'limit';
  const shown = compacts_next ? 'waits' : isAsking && !isLater ? 'asks' : 'offers';
  const { thread: foot, isStill } = useStill(shown);
  // What was pressed is gone: whoever uses the keyboard goes on in what came in its place.
  const before = useRef(shown);
  useEffect(() => {
    if (before.current === shown) return;
    before.current = shown;
    if (document.activeElement === document.body) foot.current?.querySelector('button')?.focus();
  }, [shown, foot]);
  const compact = (wanted: boolean) => void app.run(() => api.compact(id, wanted));
  return (
    <div
      ref={foot}
      className={styles.foot}
      // With the keyboard there is no place to miss: that click has no count.
      onClickCapture={(e) => {
        if (e.detail > 0 && shown === 'asks' && !isStill()) e.stopPropagation();
      }}
    >
      {shown === 'waits' && (
        <p className={styles.waits}>
          <Check size={15} aria-hidden />
          <span className="grow">{t`It compacts when it ends`}</span>
          <Button variant="faint" onClick={() => compact(false)}>{t`Remove`}</Button>
        </p>
      )}
      {shown === 'asks' && (
        <>
          <p>
            <b>{t`Compact the conversation?`}</b>
            {t`It goes on with a summary, and may forget details.`}
          </p>
          <div className={styles.both}>
            <Button onClick={() => setAsking(false)}>{t`Not now`}</Button>
            <Button
              variant="primary"
              onClick={() => {
                close();
                setAsking(false);
                compact(true);
              }}
            >
              {t.id('context.compact')`Compact`}
            </Button>
          </div>
        </>
      )}
      {shown === 'offers' && (
        <Button
          className={styles.whole}
          disabled={is_compacting}
          onClick={() => (isLater ? compact(true) : setAsking(true))}
        >
          <ArrowsToAxisDashedHorizontal size={15} aria-hidden />
          {isLater ? t`Compact when it ends` : t`Compact now`}
        </Button>
      )}
    </div>
  );
}
