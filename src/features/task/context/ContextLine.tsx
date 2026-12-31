import { useT } from '@verbaly/react';
import { Check, ChevronDown } from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { useStill } from '@lacrax/hooks/useStill';
import { api, type Context, type Task } from '@lacrax/lib/api';
import { aiNames } from '@lacrax/utils/ais';
import { pointsOf } from '@lacrax/utils/context';
import { formatAmount } from '@lacrax/utils/format';
import { isActive } from '@lacrax/utils/tasks';
import styles from './ContextLine.module.css';

// Near where a conversation is summed up by itself, and doing it now, which is asked first.
export function ContextLine({
  task,
  full,
  onDone,
}: {
  task: Task;
  full: Context;
  // It was summed up: there is nothing else to see here.
  onDone: () => void;
}) {
  const app = useApp();
  const t = useT();
  const { id, compacts_next, is_compacting } = task;
  const [step, setStep] = useState<'offers' | 'points' | 'asks' | 'works'>('offers');
  const [hasFailed, setFailed] = useState(false);
  // At work it waits for its end, and with no plan left it could not either.
  const isLater = isActive(task) || task.status === 'limit';
  const isAtIt = is_compacting || step === 'works';
  const shown = isAtIt
    ? 'works'
    : compacts_next
      ? 'waits'
      : isLater && step === 'asks'
        ? 'offers'
        : step;
  const { thread: line, isStill } = useStill(shown);

  // What was pressed is gone: whoever uses the keyboard goes on in what came in its place.
  const before = useRef(shown);
  useEffect(() => {
    const [was, there] = [before.current, line.current!];
    before.current = shown;
    if (was === shown || document.activeElement !== document.body) return;
    const all = [...there.querySelectorAll('button')];
    const chosen = there.querySelector<HTMLElement>('[aria-pressed=true]');
    (chosen ?? (was === 'asks' ? all.at(-1) : all[0]))?.focus();
  }, [shown, line]);

  const end = useEffectEvent(() => {
    if (!hasFailed && shown !== 'waits') onDone();
  });
  const wasAtIt = useRef(isAtIt);
  useEffect(() => {
    if (wasAtIt.current && !isAtIt) end();
    wasAtIt.current = isAtIt;
  }, [isAtIt]);

  const compact = async () => {
    setStep('works');
    setFailed(false);
    const isOn = await app.run(() => api.compact(id, true));
    // From here on its task says it. One so short that it is over already is not at it any more.
    if (isOn) await app.reload();
    setFailed(!isOn);
    setStep('offers');
  };
  const later = (wanted: boolean) => void app.run(() => api.compact(id, wanted));
  const byItself = t`It compacts by itself near`;
  const who = aiNames[task.ai];
  return (
    <div
      ref={line}
      className={styles.line}
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || (shown !== 'points' && shown !== 'asks')) return;
        // One step back. Again, it closes.
        e.preventDefault();
        setStep('offers');
      }}
      // With the keyboard there is no place to miss: that click has no count.
      onClickCapture={(e) => {
        if (e.detail > 0 && shown === 'asks' && !isStill()) e.stopPropagation();
      }}
    >
      {shown === 'works' && <span role="status">{t`Compacting the conversation…`}</span>}
      {shown === 'waits' && (
        <>
          <Check size={15} aria-hidden />
          <span className="grow">{t`It compacts when it ends`}</span>
          <Button variant="faint" onClick={() => later(false)}>{t`Remove`}</Button>
        </>
      )}
      {shown === 'asks' && (
        <>
          <span className="grow">{t`${who} sums up what was said, and may forget details.`}</span>
          <Button onClick={() => setStep('offers')}>{t`Cancel`}</Button>
          <Button variant="primary" onClick={() => void compact()}>
            {t.id('context.compact')`Compact`}
          </Button>
        </>
      )}
      {shown === 'points' && (
        <>
          <span>{byItself}</span>
          <span role="group" aria-label={byItself} className={styles.points}>
            {pointsOf(full.most).map((n) => (
              <Button
                key={n}
                variant="quiet"
                className={styles.point}
                aria-pressed={formatAmount(t, n) === formatAmount(t, full.limit)}
                onClick={() => {
                  setStep('offers');
                  void app.run(() => api.setCompactAt(id, n));
                }}
              >
                {formatAmount(t, n)}
              </Button>
            ))}
          </span>
          {isActive(task) && <span className="muted">{t`From the next message on`}</span>}
        </>
      )}
      {shown === 'offers' && (
        <>
          <span>{byItself}</span>
          <Button variant="quiet" className={styles.point} onClick={() => setStep('points')}>
            {formatAmount(t, full.limit)}
            <ChevronDown size={13} aria-hidden />
          </Button>
          <span className="grow" />
          <Button onClick={() => (isLater ? later(true) : setStep('asks'))}>
            {isLater ? t`Compact when it ends` : t`Compact now`}
          </Button>
        </>
      )}
    </div>
  );
}
