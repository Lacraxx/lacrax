import { useT } from '@verbaly/react';
import { Pencil } from 'lucide-react';
import { useState } from 'react';
import { Face } from '@lacrax/components/who/Face';
import { Input } from '@lacrax/components/ui/Input';
import type { Ai, NewAgent } from '@lacrax/lib/api';
import styles from './AgentLook.module.css';

const LONGEST = 40;

export type Look = Pick<NewAgent, 'name' | 'job' | 'face'>;
export type OnLook = (change: Partial<Look>) => Promise<unknown> | void;

// Its face, its name and what it does: they are of the person, who changes them right here.
export function AgentLook({
  ai,
  look,
  isNameNeeded,
  onFace,
  onLook,
}: {
  ai: Ai;
  look: Look;
  // Once it was asked for, it is not left without a name.
  isNameNeeded: boolean;
  // To choose another face.
  onFace: () => void;
  onLook: OnLook;
}) {
  const t = useT();
  const face = t`Change its face`;
  return (
    <div className={styles.look}>
      <button
        type="button"
        className={styles.face}
        aria-label={face}
        data-tip={face}
        onClick={onFace}
      >
        <Face ai={ai} seed={look.face} size={72} />
        <span aria-hidden>
          <Pencil size={12} />
        </span>
      </button>
      <div className={styles.fields}>
        <Field
          label={t`Name`}
          placeholder={t`Name: its AI gives it one`}
          value={look.name}
          isNeeded={isNameNeeded}
          onSave={(name) => onLook({ name })}
        />
        <Field
          label={t`What it does`}
          placeholder={t`What it does`}
          value={look.job}
          onSave={(job) => onLook({ job })}
        />
      </div>
    </div>
  );
}

// What is written is kept on leaving it, or with Enter.
function Field({
  label,
  placeholder,
  value,
  isNeeded,
  onSave,
}: {
  label: string;
  placeholder: string;
  value: string;
  // Left blank, it goes back to what it was.
  isNeeded?: boolean;
  onSave: (value: string) => Promise<unknown> | void;
}) {
  // Only what the person writes: its AI may give it one with this open.
  const [written, write] = useState<string>();
  const save = async () => {
    const next = written?.trim();
    if (next !== undefined && next !== value && (next || !isNeeded)) await onSave(next);
    write(undefined);
  };
  return (
    <Input
      aria-label={label}
      placeholder={placeholder}
      maxLength={LONGEST}
      value={written ?? value}
      onChange={(e) => write(e.target.value)}
      onBlur={() => void save()}
      onKeyDown={(e) => {
        if (e.key === 'Enter' && !e.nativeEvent.isComposing) e.currentTarget.blur();
        // It is of the field: the panel stays open.
        if (e.key === 'Escape' && written !== undefined) {
          e.stopPropagation();
          write(undefined);
        }
      }}
    />
  );
}
