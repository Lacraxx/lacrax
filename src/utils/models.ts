import type { Ai, AiKind, Choice, Model, Task } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import { type AiInfo, aiName, aiOf, canWork, kindOf } from './ais';

// Until Claude Code tells its own. Codex chooses for itself when it is asked for none.
const KNOWN: Record<AiKind, Model[]> = {
  claude: ['Opus', 'Sonnet', 'Haiku'].map((name) => ({
    id: name.toLowerCase(),
    name,
    note: '',
    efforts: ['low', 'medium', 'high'],
    default_effort: 'medium',
  })),
  codex: [],
};

const notes = (t: T) =>
  new Map([
    ['opus', t`For long or difficult work`],
    ['sonnet', t`A balance between quality and usage`],
    ['haiku', t`The fastest, for simple tasks`],
    ['fable', t`For the hardest and longest work`],
    ['gpt-6-luna', t`Fast and affordable, for easier tasks`],
    ['gpt-5.6-luna', t`The one before, for simpler tasks`],
  ]);

// The models to choose from, each with what it is good for.
export const modelsOf = (t: T, { id, account }: AiInfo): Model[] =>
  (account?.models.length ? account.models : KNOWN[kindOf(id)]).map((m) => ({
    ...m,
    note: notes(t).get(m.id) ?? m.note,
  }));

// For what takes a moment and little of the plan. The first of them that the account has.
const LIGHT: Record<AiKind, string[]> = {
  claude: ['haiku'],
  codex: ['gpt-6-luna', 'gpt-5.6-luna'],
};

// Empty: the one its app chooses.
export const lightModelOf = (t: T, ai: AiInfo) =>
  LIGHT[kindOf(ai.id)].find((id) => modelsOf(t, ai).some((m) => m.id === id)) ?? '';

interface Effort {
  id: string;
  name: string;
  // What it is good for, or what it costs.
  note: string;
}

// How hard a model tries. Each AI calls it by the name of its own app, and so each of its steps.
export const effortWord = (t: T, ai: Ai) =>
  ({ claude: t`Effort`, codex: t`Reasoning` })[kindOf(ai)];

const scales = (t: T): Record<AiKind, Effort[]> => ({
  claude: [
    { id: 'low', name: t`Low`, note: t`For quick things.` },
    { id: 'medium', name: t`Medium`, note: t`For every day.` },
    { id: 'high', name: t`High`, note: t`When it matters to check it well.` },
    { id: 'xhigh', name: t`Extra`, note: t`It thinks more, and uses more of your plan.` },
    { id: 'max', name: t`Max`, note: t`For the most difficult. It uses much more of your plan.` },
  ],
  codex: [
    { id: 'minimal', name: t`Minimal`, note: t`It answers almost without reasoning.` },
    { id: 'low', name: t.id('effort.light')`Light`, note: t`It answers soon and reasons little.` },
    { id: 'medium', name: t`Medium`, note: t`For every day.` },
    { id: 'high', name: t`High`, note: t`It reasons more, for complex problems.` },
    { id: 'xhigh', name: t`Extra high`, note: t`It reasons more, and uses more of your plan.` },
    { id: 'max', name: t`Max`, note: t`All it can reason. It uses much more of your plan.` },
    {
      id: 'ultra',
      name: t`Ultra`,
      note: t`Several helpers at once. It uses your plan the fastest.`,
    },
  ],
});

const modelOf = (t: T, ai: AiInfo, model: string) => modelsOf(t, ai).find((m) => m.id === model);

// Only the ones this model takes.
export function effortsOf(t: T, ai: AiInfo, model: string) {
  const taken = modelOf(t, ai, model)?.efforts ?? [];
  return scales(t)[kindOf(ai.id)].filter((x) => taken.includes(x.id));
}

// The one it will work with: what was chosen or, without that, the one its app starts with.
export function effortOf(t: T, ai: AiInfo, model: string, effort: string): Effort | undefined {
  const all = effortsOf(t, ai, model);
  const start = modelOf(t, ai, model)?.default_effort;
  return all.find((x) => x.id === effort) ?? all.find((x) => x.id === start) ?? all[0];
}

// By the name of its account. While the AI chooses for itself, its own name.
export const modelNameOf = (t: T, ai: AiInfo, model: string) =>
  modelOf(t, ai, model)?.name ?? (model || aiName(ai.id));

// In a word, for where the model is already said. One that takes none has nothing to say.
export const effortNameOf = (t: T, ais: AiInfo[], by: Choice) =>
  effortOf(t, aiOf(ais, by.ai), by.model, by.effort)?.name;

// Another model may not take the effort of the one before.
export const effortFor = (t: T, ai: AiInfo, model: string, effort: string) =>
  effortsOf(t, ai, model).some(({ id }) => id === effort) ? effort : '';

export type { Choice };

// What a task would be done with by that AI: what was chosen, or the first of its models.
export function choiceFor(t: T, ai: AiInfo, chosen: Choice): Choice {
  // With another account it is the same AI, unless its plan does not have that model.
  const isSame = kindOf(chosen.ai) === kindOf(ai.id) && !!modelOf(t, ai, chosen.model);
  if (chosen.ai === ai.id || isSame)
    return { ai: ai.id, model: chosen.model, effort: chosen.effort };
  return { ai: ai.id, model: modelsOf(t, ai)[0]?.id ?? '', effort: '' };
}

// The same in what has already begun: one that answered in it comes back as it was then.
export function choiceIn(t: T, ai: AiInfo, task: Task, settings: Choice): Choice {
  const was = [task, ...task.before].find((x) => x.ai === ai.id);
  if (was) return { ai: was.ai, model: was.model, effort: was.effort };
  return choiceFor(t, ai, kindOf(task.ai) === kindOf(ai.id) ? task : settings);
}

// The one of the settings, unless it cannot work and another one can.
export function firstChoice(t: T, ais: AiInfo[], settings: Choice): Choice {
  const chosen = ais.find((ai) => ai.id === settings.ai);
  const ready = chosen && canWork(chosen) ? chosen : (ais.find(canWork) ?? chosen);
  return ready ? choiceFor(t, ready, settings) : settings;
}

// "Opus 5.6 Medium": the model and how hard it tries, by the names of its account.
export const worksWith = (t: T, ais: AiInfo[], by: Choice) =>
  [modelNameOf(t, aiOf(ais, by.ai), by.model), effortNameOf(t, ais, by)].filter(Boolean).join(' ');
