import { useT } from '@verbaly/react';
import { RefreshCw } from 'lucide-react';
import { useState } from 'react';
import { Face } from '@lacrax/components/who/Face';
import { Button } from '@lacrax/components/ui/Button';
import { Dialog } from '@lacrax/components/ui/Dialog';
import { Stepper } from '@lacrax/components/ui/Stepper';
import type { Ai } from '@lacrax/lib/api';
import { offeredFaces, type Part, PARTS } from '@lacrax/utils/looks';
import { useFace } from './useFace';
import styles from './FaceDialog.module.css';

// Another face for it: one of those that are offered, or made piece by piece.
export function FaceDialog({
  id,
  ai,
  face: before,
  onSave,
  onClose,
}: {
  // What the faces that are offered come from.
  id: string;
  ai: Ai;
  face: string;
  onSave: (face: string) => void;
  onClose: () => void;
}) {
  const t = useT();
  const { face, setFace, known, step } = useFace(before);
  const [page, setPage] = useState(0);
  const names: Record<Part, string> = { hair: t`Hair`, glasses: t`Glasses`, beard: t`Beard` };
  return (
    <Dialog
      name={t`Change its face`}
      width={580}
      close={t`Close`}
      className={styles.look}
      onClose={onClose}
      actions={
        <>
          <Button
            variant="primary"
            onClick={() => {
              if (face !== before) onSave(face);
              onClose();
            }}
          >
            {t`Save`}
          </Button>
          <Button variant="quiet" onClick={onClose}>
            {t`Cancel`}
          </Button>
        </>
      }
    >
      <div className={styles.who}>
        <span key={face} className={styles.now}>
          <Face ai={ai} seed={face} size={92} />
        </span>
      </div>
      <div className={styles.title}>
        <h3 className="grow">{t`Face`}</h3>
        <Button variant="faint" onClick={() => setPage(page + 1)}>
          <RefreshCw size={14} aria-hidden />
          {t`Other faces`}
        </Button>
      </div>
      <div key={page} className={styles.faces} role="group" aria-label={t`Faces`}>
        {offeredFaces(id, before, page).map((one, i) => {
          const n = i + 1;
          return (
            <button
              key={one}
              type="button"
              className={styles.one}
              aria-label={t`Face ${n}`}
              aria-pressed={one === face}
              onClick={() => setFace(one)}
            >
              <Face ai={ai} seed={one} size={52} />
            </button>
          );
        })}
      </div>
      <h3>{t`Or make it yourself`}</h3>
      <div className={styles.parts}>
        {PARTS.map((part) => {
          const [own, n, many] = [names[part], known?.parts[part] ?? 0, known?.many[part] ?? 0];
          return (
            <Stepper
              key={part}
              name={own}
              value={n ? t`${n} of ${many}` : t.id('face.none')`None`}
              before={t`${own}: the one before`}
              next={t`${own}: the next one`}
              onStep={(by) => step(part, by)}
            />
          );
        })}
      </div>
    </Dialog>
  );
}
