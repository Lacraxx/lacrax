import { cleanup, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { AppState } from '@lacrax/lib/api';
import { goTo, open, page, sheet } from '@lacrax/test/agents';
import {
  agent,
  agentPage,
  claude,
  codex,
  failure,
  missing,
  piece,
  program,
  programs,
  settings,
  state,
  talk,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { side, start } from '@lacrax/test/window';

moveClock();

test('an agent starts from what the person wants it for, and is seen while it is built', async () => {
  const known = { ...settings, seen: ['agents-invitation'] };
  const { rust, person } = await open({ agents: [], settings: known }, { build_agent: 'lia' });
  expect(side().getByText('No agents yet.')).toBeTruthy();
  await goTo(person, /^Create an agent/);
  const create = await page('Create an agent');
  const box = create.getByRole('textbox', { name: 'What you want it for' });
  expect(document.activeElement).toBe(box);
  await person.type(box, 'Answers customers');
  // Who builds it is one thing, and with what it will do its tasks, another
  const how = await sheet(person);
  const builder = create.getAllByRole('button', { name: 'Codex' })[0]!;
  expect(how.queryAllByRole('button', { name: 'Codex' })).not.toContain(builder);
  await person.click(builder);
  await person.click(how.getByRole('menuitemradio', { name: /^Haiku/ }));
  await person.click(how.getByRole('menuitemradio', { name: /^Auto/ }));
  await person.type(how.getByRole('textbox', { name: 'Name' }), 'Lia');
  const lia = agent({ id: 'lia', name: '', job: '', about: '', is_draft: true, builder: 'codex' });
  rust.answer('load_state', state([], { agents: [lia], accounts: [claude(), codex()] }));
  const working = talk({
    asked: 'Answers customers',
    answer: '',
    by: 'codex',
    stage: { writing: 'skill' },
    made: [
      { kind: null, name: 'Lia', is_gone: false },
      { kind: 'instructions', name: '', is_gone: false },
    ],
  });
  const half = {
    name: 'Lia',
    job: 'Support',
    pieces: [piece({ text: '# Lia\n\n- Short answers.' })],
  };
  rust.answer('agent_page', agentPage({ ...half, talk: [working] }));
  await person.click(create.getByRole('button', { name: 'Build the agent' }));
  const [asked] = rust.asked('build_agent');
  expect(asked!.prompt).toMatchObject({
    ai: 'codex',
    model: 'gpt-6-luna',
    text: 'Answers customers',
  });
  const works = { ai: 'claude', model: 'haiku', effort: '', permissions: 'auto' };
  expect(asked!.own).toMatchObject({ name: 'Lia', job: '', ...works });
  const draft = await page('Lia');
  expect(draft.getByText('Preparing what it knows how to do')).toBeTruthy();
  const did = within(draft.getByRole('list', { name: 'What it did' }));
  expect(did.getAllByRole('listitem').map((x) => x.textContent)).toEqual([
    'Named it Lia',
    'Wrote how it works',
  ]);
  // What is already whole is in its sheet, and there is nothing to say yes to
  expect((await sheet(person)).getByText('Short answers.')).toBeTruthy();
  expect(draft.queryByRole('region', { name: 'Pending decision' })).toBeNull();
  await person.click(draft.getByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_agent')).toEqual([{ agent: 'lia' }]);
});

test('each thing its AI writes is there without waiting for the rest', async () => {
  const coming = agent({ is_draft: true, builder: 'claude' });
  const stage = 'thinking' as const;
  const { rust, person } = await open(
    { agents: [coming] },
    { agent_page: agentPage({ pieces: [], talk: [talk({ answer: '', stage })] }) },
  );
  await goTo(person, /^Mara/);
  const mara = await page('Mara');
  expect(await mara.findByText('Thinking how it should work')).toBeTruthy();
  const checking = talk({ answer: '', stage: 'checking' });
  rust.answer('agent_page', agentPage({ talk: [checking] }));
  await rust.tell('conversation', 'another');
  expect(mara.getByText('Thinking how it should work')).toBeTruthy();
  await rust.tell('conversation', 'mara');
  expect(await mara.findByText('Checking that nothing acts without asking you')).toBeTruthy();
});

test('what helps to build it goes with what is asked, and of a folder only what it says', async () => {
  const attached = [{ name: 'guide.md', path: 'C:/guide.md', is_folder: false }];
  const looked = { images: [], attached };
  const { rust, person } = await open({}, { look_at: looked, build_agent: 'mara' });
  await goTo(person, /^Create an agent/);
  const create = await page('Create an agent');
  expect(create.getByText(/^Only its README, its instructions/)).toBeTruthy();
  await rust.tell('tauri://drag-drop', { paths: ['C:/guide.md'] });
  expect(await create.findByText('guide.md')).toBeTruthy();
  await person.type(create.getByRole('textbox', { name: 'What you want it for' }), 'Like this');
  await person.click(create.getByRole('button', { name: 'Build the agent' }));
  expect(rust.asked('build_agent')[0]!.prompt).toMatchObject({ attached });
});

test('what cannot start is said there, and what was written stays', async () => {
  const { person } = await open({}, { build_agent: failure('claude_missing') });
  await goTo(person, /^Create an agent/);
  const create = await page('Create an agent');
  await person.click(create.getByRole('button', { name: /^Every Friday/ }));
  await person.click(create.getByRole('button', { name: 'Build the agent' }));
  expect((await create.findByRole('alert')).textContent).toContain('Claude Code is not on this PC');
  const written = () =>
    screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'What you want it for' }).value;
  expect(written()).toContain('Every Friday');
  // Also after leaving to look at something else
  await goTo(person, /^New chat/);
  await goTo(person, /^Create an agent/);
  expect(written()).toContain('Every Friday');
});

test('quitting while an agent is built says that somebody is at work', async () => {
  const { rust } = await open({ tasks: [], agents: [agent({ builder: 'claude' })] });
  await rust.tell('cue', 'leaving');
  expect(await screen.findByRole('dialog', { name: '1 agent is still active' })).toBeTruthy();
});

// With none yet. What is saved in the settings is there the next time they are read.
async function openEmpty(answers: Record<string, unknown> = {}) {
  const accounts = [claude(), codex()];
  const opened = await open({ agents: [], accounts }, answers);
  opened.rust.answer('save_settings', (saved: Pick<AppState, 'settings'>) => {
    opened.rust.answer('load_state', state([], { agents: [], accounts, ...saved }));
  });
  return opened;
}
const guide = () => screen.queryByRole('region', { name: 'How an agent works' });
const press = (person: UserEvent, { getByRole }: Pick<typeof screen, 'getByRole'>, name: string) =>
  person.click(getByRole('button', { name }));

test('it asks what takes time, and what an agent is only for who wants to know', async () => {
  const { rust, person } = await openEmpty();
  await goTo(person, /^See how/);
  const box = () =>
    screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'What you want it for' });
  expect(screen.getByRole('heading', { name: 'What takes up your time?' })).toBeTruthy();
  expect([guide(), document.activeElement]).toEqual([null, box()]);
  // Something to begin with, that is changed in the box
  const examples = within(screen.getByRole('region', { name: 'For example' }));
  await person.click(examples.getByRole('button', { name: /^When a test fails/ }));
  await person.keyboard(', and I am tired of it');
  expect(box().value).toMatch(/^When a test fails.*, and I am tired of it$/);
  await press(person, screen, 'How agents work');
  const steps = within(guide()!).getAllByRole('listitem');
  expect(steps.map((x) => x.querySelector(':scope > b')!.textContent)).toEqual([
    'You say what you want it for',
    'Your AI builds it',
    'You say yes',
  ]);
  await press(person, screen, 'Close the explanation');
  expect([guide(), document.activeElement]).toEqual([null, box()]);
  expect(rust.asked('save_settings')).toEqual([]);
});

test('the sidebar invites to build the first agent until it is put away', async () => {
  const { rust, person } = await openEmpty();
  expect(side().getByText('Create your first agent')).toBeTruthy();
  await press(person, side(), 'Remove this invitation');
  expect(side().getByText('No agents yet.')).toBeTruthy();
  const add = side().getByRole('button', { name: 'Create an agent' });
  expect(document.activeElement).toBe(add);
  expect(rust.asked('save_settings')[0]).toMatchObject({
    settings: { seen: ['agents-invitation'] },
  });
  await person.click(add);
  expect(await page('Create an agent')).toBeTruthy();
});

test('the start offers to build an agent next to who can answer, and keeps what was written', async () => {
  const { person } = await open({ agents: [], accounts: [claude()] }, { program_info: programs() });
  await person.type(start().getByRole('textbox'), 'Write the news');
  await person.click(start().getByRole('menuitem', { name: 'Create an agent' }));
  expect(await page('Create an agent')).toBeTruthy();
  await goTo(person, /^New chat/);
  expect(start().getByRole<HTMLTextAreaElement>('textbox').value).toBe('Write the news');
});

test('nobody is invited to build what they could not use', async () => {
  const none = programs({ claude: missing('claude_missing'), codex: missing('codex_missing') });
  await open({ agents: [], accounts: [] }, { program_info: none });
  await waitFor(() => expect(side().getByText('No agents yet.')).toBeTruthy());
  cleanup();
  // Any of the two is enough
  const only = programs({ claude: missing('claude_missing'), codex: program('0.180.0') });
  await open({ agents: [], accounts: [codex()] }, { program_info: only });
  expect(await side().findByText('Create your first agent')).toBeTruthy();
  cleanup();
  // With one, also if it is not finished, there is nothing left to invite to
  await open({ agents: [agent({ is_draft: true })] });
  expect(side().queryByText('Create your first agent')).toBeNull();
});
