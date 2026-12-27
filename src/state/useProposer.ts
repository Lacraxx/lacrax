import { useT } from '@verbaly/react';
import { useNow } from '@lacrax/hooks/useNow';
import { api, type WordsFor } from '@lacrax/lib/api';
import { currentLocale } from '@lacrax/lib/i18n';
import { aiNames, aiOf, canWork } from '@lacrax/utils/ais';
import { firstChoice, lightModelOf, modelNameOf } from '@lacrax/utils/models';
import { tightest, usageOf, usedOf } from '@lacrax/utils/usage';
import { useApp } from './context';

export type Proposer = ReturnType<typeof useProposer>;

// The AI that proposes when the person presses its button, with the lightest of its models.
export function useProposer() {
  const app = useApp();
  const t = useT();
  const now = useNow(60000);
  const ai = aiOf(app.ais, firstChoice(t, app.ais, app.settings).ai);
  const model = lightModelOf(t, ai);
  const [name, modelName] = [aiNames[ai.id], modelNameOf(t, ai, model)];
  const limit = tightest(ai.limits, now);
  const isOut = !!limit && usedOf(limit, now) >= 1;
  const isReady = canWork(ai) && !isOut;
  // Since when it can.
  const lack = isOut ? usageOf(t, limit, now).words : '';
  const language = () =>
    new Intl.DisplayNames(['en'], { type: 'language' }).of(currentLocale()) ?? 'English';
  return {
    ai: ai.id,
    name,
    cost: t`With ${modelName}. It uses a little of your ${name} plan.`,
    // The same in few words, where only its sphere is seen.
    tip: t`Propose it with ${modelName}`,
    isReady,
    whyNot: isReady
      ? ''
      : lack
        ? t`${name} has no plan left. ${lack}. Meanwhile, you can write it yourself.`
        : t`${name} is not ready on this PC. Meanwhile, you can write it yourself.`,
    // It looks at the project and leaves a proposal in its details. It runs nothing.
    proposeChecks: (project: string, asked = '') =>
      app.run(() => api.proposeChecks(project, ai.id, model, asked, language())),
    // Nothing: it was stopped. Whoever asks says what happened if it fails.
    proposeWords: (task: string, what: WordsFor) =>
      api.proposeWords(task, what, ai.id, model, language()),
  };
}
