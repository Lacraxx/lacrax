import { useT } from '@verbaly/react';
import { open } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { useCreate } from '@lacrax/state/useCreate';
import { nothingAsked, useBuilder } from '@lacrax/features/agents/Builder';
import type { Look } from '@lacrax/features/agents/sheet/AgentLook';
import { useDraft } from '@lacrax/hooks/useDraft';
import { api, type NewAgent, type Prompt } from '@lacrax/lib/api';
import { canWork } from '@lacrax/utils/ais';
import { firstChoice } from '@lacrax/utils/models';

// An agent that is not there yet: what is asked for, how the person dresses it, and building it.
export function useNewAgent() {
  const app = useApp();
  const t = useT();
  const choice = firstChoice(t, app.ais, app.settings);
  const [empty] = useState(() => ({
    prompt: nothingAsked(choice),
    own: { name: '', job: '', face: String(crypto.randomUUID()) },
    // Until it is chosen, as new tasks begin: its account may still be on its way.
    works: undefined as Pick<NewAgent, 'ai' | 'model' | 'effort' | 'permissions'> | undefined,
  }));
  const [draft, write, clear] = useDraft('new agent', empty);
  const { own, works } = draft;
  // Who builds it, and with what it will do its tasks, are two things.
  const builder = useBuilder();
  const prompt = builder.asked(draft.prompt);
  const how: Prompt = { ...nothingAsked(choice), ...works };
  const { busy, error, create } = useCreate(clear, (id) => app.openPlace('agent', id));
  const canBuild = !busy && !!prompt.text.trim() && app.ais.some(canWork);

  const build = () => {
    if (!canBuild) return;
    const { ai, model, effort, permissions } = how;
    void create(() => api.buildAgent(prompt, { ...own, ai, model, effort, permissions }));
  };
  const bring = async () => {
    const path = await open({ directory: true, title: t`Choose the folder of the plugin` });
    if (path) await create(() => api.bringAgent(path));
  };
  return {
    prompt,
    own,
    how,
    ask: (prompt: Prompt) => write({ ...draft, prompt }),
    dress: (look: Partial<Look>) => write({ ...draft, own: { ...own, ...look } }),
    workWith: ({ ai, model, effort, permissions }: Prompt) =>
      write({ ...draft, works: { ai, model, effort, permissions } }),
    chooseBuilder: builder.choose,
    busy,
    error,
    canBuild,
    build,
    bring,
  };
}
