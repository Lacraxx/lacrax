import { useT } from '@verbaly/react';
import { Pencil } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { NameBox } from '@lacrax/components/page/NameBox';
import { api } from '@lacrax/lib/api';
import { type AiInfo, aiName, LONGEST_NAME, wholeName } from '@lacrax/utils/ais';
import styles from './AccountName.module.css';

// "Claude" and, with more than one of its accounts, which one: pressing that name changes it.
export function AccountName({ ai }: { ai: AiInfo }) {
  const app = useApp();
  const t = useT();
  const [isNaming, setNaming] = useState(false);
  const whole = wholeName(ai);
  const onEnd = (written: string) => {
    setNaming(false);
    const next = written.trim();
    if (next && next !== ai.name) void app.run(() => api.renameAccount(ai.id, next));
  };
  return (
    <span className={styles.whole}>
      {aiName(ai.id)}
      {isNaming ? (
        <span className={styles.naming}>
          <NameBox name={ai.name} longest={LONGEST_NAME} onEnd={onEnd} />
        </span>
      ) : (
        ai.name && (
          <button
            type="button"
            className={styles.name}
            aria-label={t`Change the name of ${whole}`}
            data-tip={t`Change its name`}
            onClick={() => setNaming(true)}
          >
            <span className="truncate">{ai.name}</span>
            <Pencil size={12} aria-hidden />
          </button>
        )
      )}
    </span>
  );
}
