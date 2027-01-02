import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { useNewWork } from '@lacrax/state/useNewTask';
import { Select } from '@lacrax/components/ui/Select';
import { AiName } from '@lacrax/components/who/AiName';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { EffortChoice } from '@lacrax/components/write/EffortChoice';
import { aiOf, offeredAis, wholeName } from '@lacrax/utils/ais';
import { pointsOf } from '@lacrax/utils/context';
import { formatAmount } from '@lacrax/utils/format';
import { effortFor, effortsOf, modelsOf } from '@lacrax/utils/models';
import { SettingRow } from './SettingRow';
import styles from './ModelSettings.module.css';

export function ModelSettings() {
  const app = useApp();
  const t = useT();
  const { model, effort } = app.settings;
  const { choose } = useNewWork();
  const own = aiOf(app.ais, app.settings.ai);
  const offered = offeredAis(app.ais, own);
  const nearOf = (n: number) => {
    const amount = formatAmount(t, n);
    return t`Near ${amount}`;
  };
  return (
    <>
      <fieldset className={styles.models}>
        <legend>{t`Model for new tasks`}</legend>
        {offered.map((ai) => (
          <div key={ai.id} role="group" aria-label={wholeName(ai)}>
            {offered.length > 1 && (
              <div className={styles.ai} aria-hidden>
                <AiOrb ai={ai.id} />
                <AiName ai={ai} />
              </div>
            )}
            {modelsOf(t, ai).map((x) => (
              <label key={x.id}>
                <input
                  type="radio"
                  name="model"
                  checked={ai === own && model === x.id}
                  onChange={() => {
                    const kept = effortFor(t, ai, x.id, effort);
                    choose({ ai: ai.id, model: x.id, effort: kept });
                  }}
                />
                <span>
                  <b>{x.name}</b>
                  <br />
                  <span className="muted">{x.note}</span>
                </span>
              </label>
            ))}
          </div>
        ))}
      </fieldset>
      {effortsOf(t, own, model).length > 0 && (
        <div className={styles.effort}>
          <EffortChoice
            ai={own}
            model={model}
            effort={effort}
            forEveryTask
            onChange={(next) => choose({ ai: own.id, model, effort: next })}
          />
        </div>
      )}
      <SettingRow
        name={t`Compact long conversations`}
        note={t`The AI goes on with a summary of what was said. Sooner uses less of your plan, and forgets sooner. Each conversation can have its own.`}
      >
        <Select
          aria-label={t`Compact long conversations`}
          options={[[0, t`Automatic`], ...pointsOf(0).map((n) => [n, nearOf(n)] as const)]}
          value={app.settings.compact_at}
          onChange={(e) => app.updateSettings({ compact_at: Number(e.target.value) })}
        />
      </SettingRow>
    </>
  );
}
