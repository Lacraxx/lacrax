import { useT } from '@verbaly/react';
import { Image } from 'lucide-react';
import { Bone } from '@lacrax/components/ui/Skeleton';
import { useLoad } from '@lacrax/hooks/useLoad';
import { useNear } from '@lacrax/hooks/useNear';
import { api } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import styles from './Pictures.module.css';

const threadOf = (el: HTMLElement) => el.closest('[data-scrolls]');

// The images that went with a message, small. Each can be large: they are read on getting near.
export function Pictures({
  many,
  turn,
  waiting = null,
}: {
  many: number;
  turn: string;
  waiting?: string | null;
}) {
  const t = useT();
  const [place, isNear] = useNear<HTMLDivElement>(600, threadOf);
  const { data, error } = useLoad(`${turn} ${waiting} ${isNear}`, async () =>
    isNear ? api.pictures(turn, waiting) : undefined,
  );
  // They are not there any more: it is still said that there were some.
  if (error || data?.length === 0)
    return (
      <small className={classes(styles.gone, 'row muted')}>
        <Image size={14} aria-hidden />
        {t`{${many} | one: # image attached | other: # images attached}`}
      </small>
    );
  return (
    <div ref={place} className={styles.pictures}>
      {data
        ? data.map(({ mime, data }, i) => {
            const n = i + 1;
            return (
              <img
                key={i}
                className="appears"
                src={`data:${mime};base64,${data}`}
                alt={t`Attached image ${n}`}
              />
            );
          })
        : Array.from({ length: many }, (_, i) => <Bone key={i} width={168} height={96} />)}
    </div>
  );
}
