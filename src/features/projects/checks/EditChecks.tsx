import { useT } from '@verbaly/react';
import { Plus, X } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { FormField } from '@lacrax/components/ui/FormField';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { Input } from '@lacrax/components/ui/Input';
import { Select } from '@lacrax/components/ui/Select';
import { api, type Check, type When } from '@lacrax/lib/api';
import { listOfPaths } from '@lacrax/utils/checks';
import styles from './EditChecks.module.css';

interface Line {
  id: number;
  check: Check;
  // As it is being written: a comma at the end is not a place yet.
  places: string;
}

const EMPTY: Check = { name: '', command: '', when: 'always', paths: [], why: '' };
let last = 0;
const lineOf = (check: Check): Line => ({
  id: ++last,
  check,
  places: listOfPaths(check.paths),
});

// The checks of a project written by the person, one by one.
export function EditChecks({
  project,
  list,
  onClose,
}: {
  project: string;
  list: Check[];
  onClose: () => void;
}) {
  const app = useApp();
  const t = useT();
  const [lines, setLines] = useState(() => (list.length ? list : [EMPTY]).map(lineOf));
  const [isSaving, setSaving] = useState(false);
  const change = (id: number, next: Partial<Check>, places?: string) =>
    setLines(
      lines.map((x) =>
        x.id === id ? { ...x, check: { ...x.check, ...next }, places: places ?? x.places } : x,
      ),
    );
  const whens: [When, string][] = [
    ['once', t`Once per copy`],
    ['always', t`Always`],
    ['paths', t`If something changes in…`],
    ['asked', t`Only if I ask`],
  ];
  const written = lines
    .filter(({ check }) => check.command.trim())
    .map(({ check, places }) => ({
      ...check,
      paths: places
        .split(',')
        .map((p) => p.trim())
        .filter(Boolean),
    }));
  return (
    <form
      className={styles.form}
      onSubmit={(e) => {
        e.preventDefault();
        setSaving(true);
        void app
          .run(() => api.saveChecks(project, written), t`Saved.`)
          .then((ok) => (ok ? onClose() : setSaving(false)));
      }}
    >
      {lines.map(({ id, check, places }, i) => {
        const n = i + 1;
        return (
          <fieldset key={id} className={styles.one} aria-label={check.name || t`Check ${n}`}>
            <FormField label={t`What it checks`}>
              <Input
                value={check.name}
                placeholder={t`Tests`}
                onChange={(e) => change(id, { name: e.target.value })}
              />
            </FormField>
            <FormField label={t`Command`}>
              <Input
                className="code"
                value={check.command}
                placeholder="npm test"
                spellCheck={false}
                onChange={(e) => change(id, { command: e.target.value })}
              />
            </FormField>
            <FormField label={t`When`}>
              <Select
                options={whens}
                value={check.when}
                onChange={(e) => change(id, { when: e.target.value as When })}
              />
            </FormField>
            {check.when === 'paths' && (
              <FormField label={t`Folders or files, with commas`}>
                <Input
                  className="code"
                  value={places}
                  placeholder="src/, package.json"
                  spellCheck={false}
                  onChange={(e) => change(id, {}, e.target.value)}
                />
              </FormField>
            )}
            <IconButton
              name={t`Take this one out`}
              className={styles.out}
              onClick={() => setLines(lines.filter((x) => x.id !== id))}
            >
              <X size={15} aria-hidden />
            </IconButton>
          </fieldset>
        );
      })}
      <Button
        variant="quiet"
        className={styles.add}
        onClick={() => setLines([...lines, lineOf(EMPTY)])}
      >
        <Plus size={15} aria-hidden />
        {t`Add another`}
      </Button>
      <div className={styles.actions}>
        <Button
          type="submit"
          variant="primary"
          disabled={isSaving || (!written.length && !list.length)}
        >
          {t`Save`}
        </Button>
        <Button variant="quiet" onClick={onClose}>
          {t`Cancel`}
        </Button>
      </div>
    </form>
  );
}
