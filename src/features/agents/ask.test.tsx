import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { choose, goTo, open, whole } from '@lacrax/test/agents';
import {
  agent,
  claude,
  codex,
  fromHeader,
  message,
  permission,
  project,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { side, start } from '@lacrax/test/window';

moveClock();

test('without an agent it is the AI as it comes, and that is what is chosen', async () => {
  const mara = agent({ permissions: 'plan' });
  const { rust, person } = await open({ agents: [mara] }, { create_task: task('queued') });
  await goTo(person, /^New chat/);
  const create = start();
  expect(create.getByRole('menuitemradio', { name: /^Claude/, checked: true })).toBeTruthy();
  await choose(person, /^Mara/);
  await choose(person, /^Codex/);
  await person.type(create.getByRole('textbox'), 'Do it');
  await person.click(create.getByRole('button', { name: 'Send' }));
  expect(rust.asked('create_task')[0]!.prompt).toMatchObject({
    agent: '',
    ai: 'codex',
    model: 'gpt-6-luna',
    permissions: 'default',
  });
});

test('an agent works with the AI that there is, and without any none is offered', async () => {
  const off = claude({ signed_in: false });
  const { rust, person } = await open(
    { accounts: [off, codex()] },
    { create_task: task('queued') },
  );
  await goTo(person, /^New chat/);
  await choose(person, /^Mara/);
  await person.type(start().getByRole('textbox'), 'The news');
  await person.click(start().getByRole('button', { name: 'Send' }));
  // Its model is of Claude: with the other one, the first that it has
  const expected = { agent: 'mara', ai: 'codex', model: 'gpt-6-luna' };
  expect(rust.asked('create_task')[0]!.prompt).toMatchObject(expected);
  cleanup();
  const nobody = await open({ accounts: [off, codex({ signed_in: false })] });
  await goTo(nobody.person, /^New chat/);
  expect(start().queryByRole('menuitemradio', { name: /^Mara/ })).toBeNull();
  expect(start().getByRole('heading', { name: 'Sign in to Claude' })).toBeTruthy();
});

test('a new task says what its agent leaves out, and only with the AI that does', async () => {
  const mara = agent({ ai: 'codex', model: 'gpt-6-luna' });
  const { person } = await open({ agents: [mara] }, { agent_page: whole });
  await goTo(person, /^New chat/);
  const create = start();
  await choose(person, /^Mara/);
  const said = /With Codex, its hooks and its helpers do not run\.$/;
  expect(await create.findByText(said)).toBeTruthy();
  // Without her, there is nothing to leave out.
  await choose(person, /^Claude/);
  expect(create.queryByText(said)).toBeNull();
  expect(create.getByRole('button', { name: 'Model: Opus 5.5, High' })).toBeTruthy();
});

test('who asks is said by its name, also when it was deleted', async () => {
  const tasks = [permission({ agent: 'mara' })];
  const { person } = await open({ tasks, agents: [agent({ is_gone: true })] });
  await goTo(person, /^A task in permission/);
  expect(screen.getByText('Mara wants to run a command')).toBeTruthy();
  expect(screen.getByText('Mara, your agent, with Opus 5.6 High, in shop')).toBeTruthy();
  expect(side().queryByRole('button', { name: /^Mara/ })).toBeNull();
});

test('a task is kept to repeat it, and brings back its words, its project and its agent', async () => {
  const projects = ['shop', 'blog'].map((id) => project({ id, name: id, path: `C:/${id}` }));
  const saved = { id: 's', name: 'The news', instruction: 'The news\nof today', project: 'blog' };
  const first = message({ kind: 'user', text: 'Another one' });
  const { rust, person } = await open(
    { projects, saved: [{ ...saved, ai: 'claude', agent: 'mara' }] },
    { create_task: task('queued'), conversation: [first, message({ text: 'Done' })] },
  );
  await goTo(person, /^A task in running/);
  await fromHeader(person, 'Save it to repeat it');
  await waitFor(() => expect(rust.asked('save_task')).toHaveLength(1));
  expect(rust.asked('save_task')[0]).toMatchObject({
    project: 'shop',
    prompt: { text: 'Another one', agent: '' },
  });

  await goTo(person, /^New chat/);
  const again = start();
  await person.click(again.getByRole('button', { name: 'The news' }));
  expect(again.getByRole<HTMLTextAreaElement>('textbox').value).toBe('The news\nof today');
  expect(again.getByRole('button', { name: 'Who does it: Mara' })).toBeTruthy();
  await person.click(again.getByRole('button', { name: 'Create task' }));
  expect(rust.asked('create_task')[0]).toMatchObject({
    project: 'blog',
    prompt: { agent: 'mara' },
  });
});

test('what is saved can be asked for from the search, and stop being saved', async () => {
  const saved = [
    {
      id: 's',
      name: 'The news',
      instruction: 'Write the news',
      project: 'shop',
      ai: 'claude' as const,
      agent: '',
    },
  ];
  const { rust, person } = await open({ saved });
  await person.keyboard('{Control>}k{/Control}');
  await person.type(
    screen.getByRole('combobox', { name: 'Search tasks or actions' }),
    'the news{Enter}',
  );
  const create = within(await screen.findByRole('main', { name: 'Start' }));
  expect(create.getByRole<HTMLTextAreaElement>('textbox').value).toBe('Write the news');
  await person.click(create.getByRole('button', { name: 'Stop saving it' }));
  expect(rust.asked('forget_saved')).toEqual([{ saved: 's' }]);
});

const forCodex = {
  id: 's',
  name: 'The news',
  instruction: 'Write the news',
  project: 'shop',
  ai: 'codex' as const,
  agent: '',
};
const mayEdit = agent({ permissions: 'acceptEdits' });
const asked = (rust: Awaited<ReturnType<typeof open>>['rust']) =>
  rust.asked('create_task').at(-1)!.prompt;

test('a saved task for an AI takes nothing of the agent that was chosen before', async () => {
  const { rust, person } = await open(
    { agents: [mayEdit], saved: [forCodex] },
    { create_task: task('queued') },
  );
  const expected = { ai: 'codex', model: 'gpt-6-luna', agent: '', permissions: 'default' };
  await goTo(person, /^New chat/);
  let create = start();
  await choose(person, /^Mara/);
  await person.click(create.getByRole('button', { name: 'The news' }));
  await person.click(create.getByRole('button', { name: 'Create task' }));
  expect(asked(rust)).toMatchObject(expected);
  // From the search it is the same one
  await person.keyboard('{Control>}k{/Control}');
  const search = screen.getByRole('combobox', { name: 'Search tasks or actions' });
  await person.type(search, 'the news{Enter}');
  create = within(await screen.findByRole('main', { name: 'Start' }));
  await person.click(create.getByRole('button', { name: 'Create task' }));
  expect(rust.asked('create_task')).toHaveLength(2);
  expect(asked(rust)).toMatchObject(expected);
});

test('what it can do on its own stays as it was chosen when the AI changes', async () => {
  const { rust, person } = await open({ agents: [] }, { create_task: task('queued') });
  await goTo(person, /^New chat/);
  const create = start();
  await choose(person, /^Plan only/);
  await choose(person, /^Codex/);
  await person.type(create.getByRole('textbox'), 'Do it');
  await person.click(create.getByRole('button', { name: 'Send' }));
  expect(asked(rust)).toMatchObject({ ai: 'codex', permissions: 'plan' });
});

test('what was written for an agent that is gone goes to the AI, with its own permissions', async () => {
  const only = { accounts: [claude()] };
  const { rust, person } = await open(
    { ...only, agents: [mayEdit] },
    { create_task: task('queued') },
  );
  await goTo(person, /^New chat/);
  await choose(person, /^Mara/);
  await person.type(start().getByRole('textbox'), 'The news');
  await goTo(person, /^shop/);
  const agents = [{ ...mayEdit, is_gone: true }];
  rust.answer('load_state', state([task('running')], { ...only, agents }));
  await rust.tell('tasks');
  await goTo(person, /^New chat/);
  await person.click(start().getByRole('button', { name: 'Send' }));
  expect(asked(rust)).toMatchObject({ text: 'The news', agent: '', permissions: 'default' });
});
