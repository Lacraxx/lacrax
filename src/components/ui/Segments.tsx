import { useId } from 'react';
import styles from './Segments.module.css';

// One of a few ways to see something, all of them in sight.
export function Segments<Id extends string>({
  name,
  options,
  chosen,
  onChoose,
}: {
  name: string;
  options: (readonly [id: Id, label: string])[];
  // None of them, when it is another one.
  chosen: Id;
  onChoose: (id: Id) => void;
}) {
  const group = useId();
  return (
    <div role="radiogroup" aria-label={name} className={styles.segments}>
      {options.map(([id, label]) => (
        <label key={id} className={styles.segment}>
          <input
            type="radio"
            name={group}
            className="visually-hidden"
            checked={id === chosen}
            onChange={() => onChoose(id)}
          />
          {label}
        </label>
      ))}
    </div>
  );
}
