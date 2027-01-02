import { useT } from '@verbaly/react';
import { open } from '@tauri-apps/plugin-dialog';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { api } from '@lacrax/lib/api';
import { type AiInfo, kindOf, programName } from '@lacrax/utils/ais';
import { explain } from '@lacrax/utils/problems';
import { SettingRow } from './SettingRow';

// Where the program of an AI is: Lacrax looks for it, or the person says it.
export function ProgramSetting({ ai }: { ai: AiInfo }) {
  const app = useApp();
  const t = useT();
  const { version = '', path = '', error } = ai.program ?? {};
  const [name, kind] = [programName(ai.id), kindOf(ai.id)];
  const apply = async (chosen: string) => {
    if (await app.run(() => api.saveSettings({ ...app.settings, [kind]: chosen }))) {
      await app.reload();
      await ai.find();
    }
  };
  const choose = async () => {
    const file = `${kind}.exe`;
    const path = await open({
      title: t`Choose ${file}`,
      filters: [{ name, extensions: ['exe', 'cmd'] }],
    });
    if (path) await apply(path);
  };
  return (
    <SettingRow
      name={name}
      note={
        !ai.program
          ? t`Looking for it…`
          : error
            ? explain(t, error)
            : t`Version ${version}, in ${path}`
      }
    >
      {app.settings[kind] && (
        <Button
          aria-label={t`Find ${name} automatically`}
          onClick={() => void apply('')}
        >{t`Find it automatically`}</Button>
      )}
      <Button
        aria-label={t`Change the location of ${name}`}
        onClick={() => void choose()}
      >{t`Change location`}</Button>
    </SettingRow>
  );
}
