import { screen, waitFor } from '@testing-library/react';
import { expect, test } from 'vitest';
import { card, goTo, hook, open, proposal } from '@lacrax/test/agents';
import { agent, agentPage, state, talk, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';

moveClock();

test('what got no answer can be asked for again as it was', async () => {
  const stopped = agentPage({
    pieces: [],
    problem: { reason: 'stopped_by_person', detail: '' },
    talk: [talk({ asked: 'Answers customers', answer: '', by: 'codex' })],
  });
  const waits = agent({ is_draft: true, is_waiting: true });
  const { rust, person } = await open({ agents: [waits] }, { agent_page: stopped });
  await goTo(person, /^Mara/);
  const why = await card();
  expect(why.getByRole('alert').textContent).toBe('You stopped it. Nothing of this was kept.');
  await person.dblClick(why.getByRole('button', { name: 'Ask for it again' }));
  // Once, and by whoever built it. What went with it is brought back from what was kept
  expect(rust.asked('ask_agent_again')).toMatchObject([{ agent: 'mara', prompt: { ai: 'codex' } }]);
});

test('a change is read before it is applied, with all that would run on its own', async () => {
  const waits = agent({ is_waiting: true });
  const { rust, person } = await open({ agents: [waits] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  const change = await card();
  expect(change.getByText('1 change for Mara. Are they right?')).toBeTruthy();
  // By the name that the person knows, and not by the one of its file
  expect(change.getByText('How it works')).toBeTruthy();
  expect(change.getByText('+ No exclamation marks.')).toBeTruthy();
  expect(change.getByText('npx cspell .')).toBeTruthy();
  // No key says yes, and a double click says it once
  await person.keyboard('yYaA{Enter}');
  expect(rust.asked('approve_agent')).toEqual([]);
  await person.dblClick((await card()).getByRole('button', { name: 'Apply' }));
  expect(rust.asked('approve_agent')).toEqual([
    { agent: 'mara', proposal: 'proposal-1', seen: 'what acts alone' },
  ]);
});

test('instead of a yes, it can be asked for something else or be left as it was', async () => {
  const waits = agent({ is_waiting: true });
  const { rust, person } = await open({ agents: [waits] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  const change = await card();
  const box = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Say how it should be' });
  await person.type(box, 'Only in the titles{Enter}');
  // By the same AI that proposed it
  expect(rust.asked('tell_agent')[0]).toMatchObject({
    agent: 'mara',
    prompt: { ai: 'codex', text: 'Only in the titles' },
  });
  await waitFor(() => expect(box.value).toBe(''));
  await person.click(change.getByRole('button', { name: 'Discard' }));
  expect(rust.asked('discard_proposal')).toEqual([{ agent: 'mara' }]);
});

test('a proposal that is discarded leaves its page', async () => {
  const draft = agent({ is_draft: true, is_waiting: true });
  const { rust, person } = await open({ agents: [draft] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  const ask = await card();
  expect(ask.getByText('Do we create Mara?')).toBeTruthy();
  rust.answer('load_state', state([task('running')]));
  await person.click(ask.getByRole('button', { name: 'Discard' }));
  await rust.tell('tasks');
  expect(await screen.findByRole('main', { name: 'Start' })).toBeTruthy();
});

test('once created, it is ready to be asked for something', async () => {
  const draft = agent({ is_draft: true, is_waiting: true });
  const { rust, person } = await open({ agents: [draft] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  const create = await (await card()).findByRole('button', { name: 'Create Mara' });
  rust.answer('load_state', state([], { agents: [agent()] }));
  await person.click(create);
  await rust.tell('tasks');
  expect(await screen.findByRole('heading', { name: 'What do you ask of Mara?' })).toBeTruthy();
  expect(screen.getByText('Mara can take tasks now.')).toBeTruthy();
});

test('what somebody changed by hand is approved again before it takes tasks', async () => {
  const changed = agentPage({ is_changed: true, to_approve: [hook], seen: 'changed' });
  const waits = agent({ is_waiting: true });
  const { rust, person } = await open({ agents: [waits] }, { agent_page: changed });
  await goTo(person, /^Mara/);
  const change = await card();
  expect(change.getByText('Until you approve it, it takes no tasks.')).toBeTruthy();
  await person.click(change.getByRole('button', { name: 'Approve' }));
  expect(rust.asked('approve_agent')).toEqual([{ agent: 'mara', proposal: '', seen: 'changed' }]);
});

test('stopping and sending are two buttons, and none takes the place of the other', async () => {
  const waits = agent({ is_waiting: true });
  const { rust, person } = await open({ agents: [waits] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  await card();
  const send = () => screen.getByRole<HTMLButtonElement>('button', { name: 'Send' });
  await person.type(screen.getByRole('textbox', { name: 'Say how it should be' }), 'Shorter');
  expect(send().disabled).toBe(false);
  rust.answer('load_state', state([], { agents: [agent({ builder: 'claude' })] }));
  await rust.tell('tasks');
  expect(screen.getByRole('button', { name: 'Stop' })).toBeTruthy();
  expect(send().disabled).toBe(true);
  await person.clear(screen.getByRole('textbox', { name: 'Say how it should be' }));
});
