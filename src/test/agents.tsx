import { screen, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import type { AppState } from '@lacrax/lib/api';
import {
  agent,
  agentPage,
  claude,
  codex,
  piece,
  program,
  programs,
  state,
  talk,
  task,
} from './backend';
import { open as openWindow, start } from './window';

// The window with an agent in it, Mara, and what is looked for in her pages

export const hook = piece({
  kind: 'hook',
  name: 'Spelling',
  file: 'hooks/hooks.json',
  when: 'Stop',
  text: 'npx cspell .',
  hook: 'Stop  npx cspell .',
});
const helper = piece({ kind: 'helper', name: 'Editor', file: 'agents/editor.md' });
export const whole = agentPage({ pieces: [piece(), helper, hook] });
export const proposal = agentPage({
  suggestion: {
    id: 'proposal-1',
    edits: [{ file: 'instructions.md', lines: '  One idea.\n+ No exclamation marks.' }],
  },
  to_approve: [hook],
  seen: 'what acts alone',
  talk: [talk({ by: 'codex' })],
});

// With the two AIs signed in, and at the start
export function open(change: Partial<AppState> = {}, answers: Record<string, unknown> = {}) {
  const load_state = state([task('running')], {
    agents: [agent()],
    accounts: [claude(), codex()],
    ...change,
  });
  const program_info = programs({ codex: program('0.180.0') });
  return openWindow({ load_state, program_info, ...answers }, false);
}

export const choose = (person: UserEvent, name: RegExp) =>
  person.click(start().getByRole('menuitemradio', { name }));
// The first one: what is next to a page has its own name
export const side = () => within(screen.getAllByRole('complementary')[0]!);
export const goTo = (person: UserEvent, name: RegExp) =>
  person.click(side().getByRole('button', { name }));
export const page = async (name: string) => within(await screen.findByRole('main', { name }));
// How she is, and not what is asked of her
export const configure = async (person: UserEvent) => {
  await goTo(person, /^Mara/);
  await person.click(await screen.findByRole('button', { name: 'Configure' }));
};
export const card = async () =>
  within(await screen.findByRole('region', { name: 'Pending decision' }));
export const dialog = (name: string) => within(screen.getByRole('dialog', { name }));
// How the agent is, next to the conversation
export const sheet = async (person: UserEvent, name = 'How it is') => {
  if (!screen.queryByRole('complementary', { name }))
    await person.click(await screen.findByRole('button', { name: 'How it is' }));
  return within(await screen.findByRole('complementary', { name }));
};
