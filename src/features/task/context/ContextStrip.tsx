import { useT } from '@verbaly/react';
import { useState } from 'react';
import { Fold } from '@lacrax/components/ui/Fold';
import { Bone } from '@lacrax/components/ui/Skeleton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Context, type Task } from '@lacrax/lib/api';
import { aiName, kindOf } from '@lacrax/utils/ais';
import { KINDS, partName, partsNow, shareOf, TELLS_PARTS } from '@lacrax/utils/context';
import { formatAmount } from '@lacrax/utils/format';
import styles from './ContextStrip.module.css';

// What fills a conversation, under what is being written. Folded, nobody asks for it.
export function ContextStrip({
  task,
  full,
  isOpen,
}: {
  task: Task;
  full: Context;
  isOpen: boolean;
}) {
  // While it is summed up nothing is asked: it is about to be something else.
  const [asked, setAsked] = useState('');
  const now = `${task.id} ${task.since}`;
  if (isOpen && asked !== now && !(asked && task.is_compacting)) setAsked(now);
  return <Fold isOpen={isOpen}>{asked && <Parts asked={asked} task={task} full={full} />}</Fold>;
}

function Parts({ asked, task, full }: { asked: string; task: Task; full: Context }) {
  const t = useT();
  // Its AI opens to say it, and that takes a second: until then, what it said the last time.
  const { last, error } = useLoad(asked, () => api.context(task.id, true), 'context', task.id);
  const used = full.used || last?.used || 0;
  const limit = full.limit || last?.limit || 0;
  const parts = partsNow(used, last?.parts ?? []);
  const tellsParts = TELLS_PARTS[kindOf(task.ai)];
  const isComing = tellsParts && !last && !error;
  const ai = aiName(task.ai);
  const share = shareOf(used, limit);
  const known = new Map(parts.map(({ kind, tokens }) => [kind, tokens]));
  const listed = isComing ? KINDS : KINDS.filter((kind) => known.has(kind));
  const bars = parts.length ? parts : [{ kind: undefined, tokens: used }];
  return (
    <div className={styles.strip}>
      <div className={styles.bar} aria-hidden>
        {bars.map(({ kind, tokens }) => (
          <i
            key={kind ?? 'all'}
            data-kind={kind}
            style={{ width: `${shareOf(tokens, limit) * 100}%` }}
          />
        ))}
      </div>
      <ul className={styles.parts} aria-busy={isComing}>
        {listed.map((kind) => (
          <li key={kind}>
            <i data-kind={isComing ? undefined : kind} aria-hidden />
            {partName(t, kind)}
            {isComing ? <Bone width={34} /> : <b>{formatAmount(t, known.get(kind)!)}</b>}
          </li>
        ))}
        {!tellsParts && <li>{t`${ai} does not say what fills it`}</li>}
        {share > 0 && (
          <li className={styles.all}>
            {t`Context`}
            <b>{t`{${share}:percent} full`}</b>
          </li>
        )}
      </ul>
    </div>
  );
}
