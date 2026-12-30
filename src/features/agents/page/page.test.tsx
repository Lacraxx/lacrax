import { act, fireEvent, screen, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { configure, goTo, open, page, sheet } from '@lacrax/test/agents';
import { agent, agentPage, fromHeader, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { dialog } from '@lacrax/test/window';

moveClock();

test('an agent opens in the box to ask it, with its model, what it can do and where it was', async () => {
  const mara = agent({ model: 'haiku', permissions: 'plan' });
  const own = { agent: 'mara', project: 'shop' };
  const tasks = [
    task('idle', { ...own, id: 'first', since: 1, is_seen: true, title: 'The first news' }),
    task('idle', { ...own, created_at: 2, title: 'The last news' }),
    task('running'),
  ];
  const { rust, person } = await open({ agents: [mara], tasks }, { create_task: task('queued') });
  await goTo(person, /^Mara/);
  const its = await page('Mara');
  expect(its.getByRole('heading', { name: 'What do you ask of Mara?' })).toBeTruthy();
  expect(its.getByText('Texts, with Haiku 4.5')).toBeTruthy();
  const box = its.getByRole('textbox');
  expect(document.activeElement).toBe(box);
  // Under it, only what she did, and first what waits
  const did = within(its.getByRole('region', { name: 'What it has done' }));
  const names = did.getAllByRole('button').map((x) => x.querySelector('b')!.textContent);
  expect(names).toEqual(['The last news', 'The first news']);
  await person.type(box, 'The news{Enter}');
  const [asked] = rust.asked('create_task');
  expect(asked!.project).toBe('shop');
  expect(asked!.prompt).toMatchObject({
    agent: 'mara',
    ai: 'claude',
    model: 'haiku',
    permissions: 'plan',
  });
});

test('another model is only for that task, and the one of the agent is one press away', async () => {
  const mara = agent({ effort: 'high' });
  const { rust, person } = await open({ agents: [mara] });
  await goTo(person, /^Mara/);
  const its = await page('Mara');
  // Said before anything is chosen, for the model and for what it can do
  expect(its.getAllByText('Only for this chat.')).toHaveLength(2);
  const own = its.getByRole('menuitemradio', { name: /^Opus 5.5/ });
  expect(within(own).getByText("Mara's")).toBeTruthy();
  const effort = its.getByRole('slider', { name: 'Effort' });
  expect(its.getByText(/It is Mara's\.$/)).toBeTruthy();
  fireEvent.change(effort, { target: { value: '0' } });
  expect(its.getByText(/Mara uses High\.$/)).toBeTruthy();
  await person.click(its.getByRole('menuitemradio', { name: /^Haiku/ }));
  expect(its.getByRole('button', { name: 'Model: Haiku 4.5' })).toBeTruthy();
  // Back to hers, it tries as hard as she always does
  await person.click(own);
  expect(its.getByRole('button', { name: 'Model: Opus 5.5, High' })).toBeTruthy();
  expect(rust.asked('set_agent_options')).toEqual([]);
});

test('what is written to ask her and to change her are two boxes', async () => {
  const { person } = await open();
  await goTo(person, /^Mara/);
  await person.type((await page('Mara')).getByRole('textbox'), 'The news');
  await person.click(screen.getByRole('button', { name: 'Configure' }));
  const setup = await page('Mara');
  const how = setup.getByRole<HTMLTextAreaElement>('textbox', { name: 'Say how it should be' });
  expect(how.value).toBe('');
  await person.type(how, 'Shorter');
  await person.click(setup.getByRole('button', { name: 'Back to the chat' }));
  expect((await page('Mara')).getByRole<HTMLTextAreaElement>('textbox').value).toBe('The news');
});

test('while it is read, nobody says that an agent or a project has nothing', async () => {
  let answer: (value: unknown) => void = () => {};
  const late = () => new Promise((done) => (answer = done));
  const { person } = await open({}, { agent_page: late, project_page: late });
  await configure(person);
  const its = await sheet(person);
  const nothing = 'You have not asked anything of it yet.';
  expect(screen.getByText('Loading the conversation…')).toBeTruthy();
  expect([its.getByText('Loading…'), screen.queryByText(nothing)]).toEqual([
    expect.anything(),
    null,
  ]);
  await act(async () => answer(agentPage({ pieces: [] })));
  expect(await screen.findByText(nothing)).toBeTruthy();
  expect(its.getByText('It says nothing yet.')).toBeTruthy();
  await goTo(person, /^shop/);
  const shop = await page('shop');
  await person.click(shop.getByRole('button', { name: 'Details' }));
  expect(shop.getByText('Loading…')).toBeTruthy();
  await act(async () => answer({ pieces: [], branch: 'develop' }));
  expect(await shop.findByText(/^Nothing yet\. With a file of instructions/)).toBeTruthy();
});

test('deleting an agent says what stays, and at first keeps it', async () => {
  const { rust, person } = await open();
  await goTo(person, /^Mara/);
  await fromHeader(person, 'Delete the agent…');
  const ask = dialog('Delete Mara');
  expect(ask.getByText(/The tasks it did stay in their projects/)).toBeTruthy();
  await person.click(ask.getByRole('button', { name: 'Keep it' }));
  expect(rust.asked('delete_agent')).toEqual([]);
  await fromHeader(person, 'Delete the agent…');
  await person.click(dialog('Delete Mara').getByRole('button', { name: 'Delete' }));
  expect(rust.asked('delete_agent')).toEqual([{ agent: 'mara' }]);
});
