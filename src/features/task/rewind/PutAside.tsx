import { useT } from '@verbaly/react';
import { ChevronRight, Undo2 } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '@lacrax/components/ui/Button';
import type { Aside } from '@lacrax/lib/api';
import { currentLocale } from '@lacrax/lib/i18n';
import { formatMoment } from '@lacrax/utils/format';
import styles from './PutAside.module.css';

// What came after the message that the person went back to, folded where it happened.
export function PutAside({
  aside: { at, files, messages },
  recover,
  isAtWork,
  children,
}: {
  aside: Aside;
  // Nothing: it was put aside itself, or there is nothing left to bring back.
  recover?: () => void;
  isAtWork: boolean;
  children: ReactNode;
}) {
  const t = useT();
  const [isOpen, setOpen] = useState(false);
  const said = messages.filter((m) => m.kind === 'user').length;
  const parts = [
    said > 0 && t`{${said} | one: # message | other: # messages}`,
    files > 0 && t`{${files} | one: # file | other: # files}`,
  ].filter((part) => part !== false);
  const many = said + files;
  const what = new Intl.ListFormat(currentLocale()).format(parts);
  return (
    <div className={styles.aside}>
      <details
        className={styles.folded}
        open={isOpen}
        onToggle={(e) => setOpen(e.currentTarget.open)}
      >
        <summary className={styles.line}>
          <Undo2 size={14} aria-hidden />
          <span className="grow">
            {t`You went back.`}{' '}
            {t`{${many} | one: ${what} was put aside | other: ${what} were put aside}`}
          </span>
          <time>{formatMoment(at)}</time>
          <ChevronRight size={15} className={styles.chevron} aria-hidden />
        </summary>
        {isOpen && <div className={styles.inside}>{children}</div>}
      </details>
      {recover && (
        <Button
          variant="faint"
          className={styles.recover}
          disabled={isAtWork}
          tip={isAtWork ? t`Stop it first` : t`Everything as it was before you went back`}
          onClick={recover}
        >
          {t`Recover`}
        </Button>
      )}
    </div>
  );
}
