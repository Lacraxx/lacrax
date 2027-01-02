import { useT } from '@verbaly/react';
import { Plus } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { canWork } from '@lacrax/utils/ais';
import { classes } from '@lacrax/utils/classes';
import { AiCard } from './AiCard';
import styles from './AiView.module.css';

// The accounts the agents work with: what is used of each, and with which one new work starts.
export function AiView() {
  const app = useApp();
  const t = useT();
  return (
    <section className={styles.ais} aria-labelledby="ais">
      <div className={classes(styles.page, 'arrives')}>
        <header>
          <div className="grow">
            <h1 id="ais">{t`Your AIs`}</h1>
            <p className="muted">{t`The accounts your agents work with, and how much of each one you have used.`}</p>
          </div>
          {app.ais.some(canWork) && (
            <Button aria-haspopup="dialog" onClick={() => app.openDialog('account')}>
              <Plus size={16} aria-hidden />
              {t`Add account`}
            </Button>
          )}
        </header>
        <div className={styles.cards}>
          {app.ais.map((ai) => (
            <AiCard key={ai.id} ai={ai} />
          ))}
        </div>
      </div>
    </section>
  );
}
