import { useT } from '@verbaly/react';
import { FileText } from 'lucide-react';
import { useEffect } from 'react';
import { Option } from '@lacrax/components/ui/Option';
import { Hints } from '@lacrax/components/ui/Popover';
import { classes } from '@lacrax/utils/classes';
import { fileName } from '@lacrax/utils/format';
import styles from './MentionList.module.css';

// The files that fit what is written after an @, over the box, which keeps the keyboard.
export function MentionList({
  id,
  found,
  chosen,
  anchor,
  onChoose,
}: {
  id: string;
  found: string[];
  // Which one Enter writes.
  chosen: number;
  anchor: string;
  onChoose: (path: string) => void;
}) {
  const t = useT();
  const path = found[chosen];
  // In a low window not all of them fit.
  useEffect(() => {
    if (path) document.getElementById(`${id}-${chosen}`)?.scrollIntoView({ block: 'nearest' });
  }, [id, chosen, path]);
  if (!found.length) return null;
  return (
    <Hints id={id} name={t`Project files`} anchor={anchor}>
      {found.map((path, i) => (
        <Option
          key={path}
          id={`${id}-${i}`}
          role="option"
          tabIndex={-1}
          tip={path}
          aria-selected={i === chosen}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onChoose(path)}
        >
          <FileText size={14} className="muted" aria-hidden />
          <span className={classes(styles.name, 'truncate')}>{fileName(path)}</span>
          <span className={classes(styles.folder, 'code muted truncate')}>
            {path.slice(0, -fileName(path).length - 1)}
          </span>
        </Option>
      ))}
    </Hints>
  );
}
