import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Select } from '@lacrax/components/ui/Select';
import { api } from '@lacrax/lib/api';
import { classes } from '@lacrax/utils/classes';
import { modeOf, permissionModes } from '@lacrax/utils/tasks';
import { SettingRow } from './SettingRow';
import styles from './PermissionSettings.module.css';

export function PermissionSettings() {
  const app = useApp();
  const t = useT();
  const hours = [1, 8, 24, 72].map((n) => [n, t`{${n} | one: # hour | other: # hours}`] as const);
  const { id, note, isFree } = modeOf(t, app.settings.permissions);
  return (
    <>
      <SettingRow name={t`New tasks`} note={isFree ? <span className="amber">{note}</span> : note}>
        <Select
          aria-label={t`Permissions of new tasks`}
          options={permissionModes(t).map(([id, name]) => [id, name] as const)}
          value={id}
          onChange={(e) => app.updateSettings({ permissions: e.target.value })}
        />
      </SettingRow>
      <SettingRow
        name={t`If you do not answer`}
        note={t`When the time is up, the permission is denied`}
      >
        <Select
          options={hours}
          value={app.settings.permission_hours}
          onChange={(e) => app.updateSettings({ permission_hours: Number(e.target.value) })}
        />
      </SettingRow>
      {app.allowed.length > 0 && (
        <>
          <h4 className={styles.title}>{t`Commands that are always allowed`}</h4>
          <p className="muted">{t`Only the exact command is allowed, in that project.`}</p>
        </>
      )}
      {app.allowed.map((p) => (
        <div key={p.project + p.command} className={styles.allowed}>
          <span className={classes(styles.command, 'grow code selectable')}>{p.command}</span>
          <span className="muted">{app.project(p.project)?.name}</span>
          <Button
            aria-label={t`Remove ${p.command}`}
            onClick={() => void app.run(() => api.revokeCommand(p).then(app.reload))}
          >
            {t`Remove`}
          </Button>
        </div>
      ))}
    </>
  );
}
