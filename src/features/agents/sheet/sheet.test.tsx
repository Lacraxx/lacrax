import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { configure, goTo, hook, open, page, proposal, sheet, whole } from '@lacrax/test/agents';
import { agent, agentPage, piece, settings, state } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { dialog } from '@lacrax/test/window';

moveClock();

test('how it is, is read in its sheet, and file by file one step away', async () => {
  const skill = piece({
    kind: 'skill',
    name: 'A post',
    file: 'skills/post/SKILL.md',
    when: 'To write',
  });
  const how = piece({
    text: '# Mara\n\nWrites.\n\n- One idea\n  per text.\n- No exclamation marks.',
  });
  const { rust, person } = await open(
    {},
    { agent_page: agentPage({ pieces: [how, skill, hook] }) },
  );
  await configure(person);
  const own = await sheet(person);
  const works = within(own.getByRole('region', { name: 'How it works' }));
  const lines = works.getAllByRole('listitem').map((x) => x.textContent!.trim());
  // All that it says: a line that is not in the list is an order too
  expect(lines).toEqual(['Writes.', 'One idea per text.', 'No exclamation marks.']);
  expect(works.queryByRole('button', { name: 'Read it whole' })).toBeNull();
  expect(own.getByText('To write')).toBeTruthy();
  // What runs on its own is part of how it is: here it is only told
  expect(own.queryByRole('switch')).toBeNull();
  await person.click(own.getByRole('button', { name: 'See its files' }));
  await person.click((await sheet(person, 'Its files')).getByRole('button', { name: 'Spelling' }));
  const spelling = await sheet(person, 'Spelling');
  expect(spelling.getByText('Before it says that it finished')).toBeTruthy();
  await person.click(spelling.getByRole('switch'));
  expect(rust.asked('turn_hook')).toEqual([{ agent: 'mara', hook: hook.hook, on: false }]);
  await person.click(spelling.getByRole('button', { name: 'Edit it by hand' }));
  expect(rust.asked('open_agent_file')).toEqual([{ agent: 'mara', file: 'hooks/hooks.json' }]);
  // One step back each time, and then the keyboard is where it was
  await person.keyboard('{Escape}{Escape}');
  expect(screen.getByRole('complementary', { name: 'How it is' })).toBeTruthy();
  await person.keyboard('{Escape}');
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'How it is' }));
});

test('what is not created yet is read whole, and there is no file to change', async () => {
  const draft = agent({ is_draft: true, is_waiting: true });
  const { person } = await open({ agents: [draft] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  await person.click((await sheet(person)).getByRole('button', { name: 'See its files' }));
  const files = await sheet(person, 'Its files');
  await person.click(files.getByRole('button', { name: 'How it works' }));
  const how = await sheet(person, 'How it works');
  expect(how.getByText('One idea per text.')).toBeTruthy();
  expect(how.queryByRole('button', { name: 'Edit it by hand' })).toBeNull();
});

test('what is left out of its sheet is said, and it is read whole from there', async () => {
  const lines = Array.from({ length: 10 }, (_, i) => `- Line ${i + 1}.`).join('\n');
  const { rust, person } = await open(
    {},
    { agent_page: agentPage({ pieces: [piece({ text: `${lines}\n\nAnd one more.` })] }) },
  );
  await configure(person);
  const own = await sheet(person);
  expect(own.queryByText('Line 9.')).toBeNull();
  expect(own.getByRole('button', { name: '3 lines more' })).toBeTruthy();
  // An example is only in its file, and it is not left out in silence
  const short = piece({ text: '- Short.\n\n```\nnpm run all\n```' });
  rust.answer('agent_page', agentPage({ pieces: [short] }));
  await rust.tell('tasks');
  await person.click(await own.findByRole('button', { name: 'Read it whole' }));
  expect((await sheet(person, 'How it works')).getByText('npm run all')).toBeTruthy();
});

test('what changes in the panel by itself does not take the keyboard from who writes', async () => {
  const post = piece({ kind: 'skill', name: 'A post', file: 'skills/post/SKILL.md' });
  const { rust, person } = await open({}, { agent_page: agentPage({ pieces: [piece(), post] }) });
  await configure(person);
  await person.click((await sheet(person)).getByRole('button', { name: 'See its files' }));
  await person.click((await sheet(person, 'Its files')).getByRole('button', { name: 'A post' }));
  const reads = await sheet(person, 'A post');
  expect(reads).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole('complementary', { name: 'A post' }));
  const box = screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Say how it should be' });
  await person.type(box, 'Without ');
  // Its AI calls it something else meanwhile
  rust.answer('agent_page', agentPage({ pieces: [piece(), { ...post, name: 'An article' }] }));
  await rust.tell('tasks');
  expect(await screen.findByRole('complementary', { name: 'Its files' })).toBeTruthy();
  await person.keyboard('posts');
  expect(box.value).toBe('Without posts');
  await person.clear(box);
});

test('the panel is as wide as it was left, on any page, and never too narrow', async () => {
  const { rust, person } = await open();
  await configure(person);
  await sheet(person);
  const edge = () => screen.getByRole('separator', { name: 'Width of the panel' });
  expect(edge().getAttribute('aria-valuenow')).toBe('324');
  // Its edge is on its left: that is where it grows to
  fireEvent.keyDown(edge(), { key: 'ArrowRight' });
  expect(rust.asked('save_settings')).toEqual([]);
  fireEvent.keyDown(edge(), { key: 'ArrowLeft' });
  const wider = { ...settings, panel_width: 340 };
  expect(rust.asked('save_settings')[0]).toMatchObject({ settings: wider });
  rust.answer('load_state', state([], { settings: wider }));
  await rust.tell('tasks');
  await goTo(person, /^shop/);
  await person.click((await page('shop')).getByRole('button', { name: 'Details' }));
  expect(screen.getByRole('complementary', { name: 'Details' }).style.width).toBe('340px');
});

test('how it works from now on changes in its page, and only on saving it', async () => {
  const { rust, person } = await open();
  await configure(person);
  expect(screen.getByText('You are changing how Mara is.')).toBeTruthy();
  const its = await sheet(person);
  await person.click(its.getByRole('menuitemradio', { name: /^Haiku/ }));
  await person.click(its.getByRole('menuitemradio', { name: /^Auto/ }));
  const told =
    'From Opus 5.5 High, Ask for permission to Haiku 4.5, Auto. The tasks that already started stay the same.';
  expect(its.getByText(told)).toBeTruthy();
  expect(rust.asked('set_agent_options')).toEqual([]);
  await person.click(its.getByRole('button', { name: 'Discard' }));
  expect(its.queryByText(told)).toBeNull();
  await person.click(its.getByRole('menuitemradio', { name: /^Haiku/ }));
  await person.click(its.getByRole('button', { name: 'Save in Mara' }));
  expect(rust.asked('set_agent_options')).toEqual([
    { agent: 'mara', ai: 'claude', model: 'haiku', effort: '', permissions: 'default' },
  ]);
});

test('what does not run with Codex is said where it is chosen, and in its files', async () => {
  const mara = agent({ ai: 'codex', model: 'gpt-6-luna' });
  const { person } = await open({ agents: [mara] }, { agent_page: whole });
  await configure(person);
  const its = await sheet(person);
  const said = 'With Codex, its hooks and its helpers do not run. Everything else, as with Claude.';
  expect(its.getByText(said)).toBeTruthy();
  // Both are offered, and the one that leaves something out says so before it is chosen
  expect(its.getByText('Codex: Without its hooks or its helpers')).toBeTruthy();
  await person.click(its.getByRole('button', { name: 'Claude' }));
  expect(its.getByRole('button', { name: 'Model: Opus 5.5, High' })).toBeTruthy();
  expect(its.queryByText(said)).toBeNull();
  await person.click(its.getByRole('button', { name: 'See its files' }));
  for (const name of [/^Editor/, /^Spelling/]) {
    const one = (await sheet(person, 'Its files')).getByRole('button', { name });
    expect(within(one).getByText('Not with Codex')).toBeTruthy();
    await person.click(one);
    const again = 'Codex does not run it. It is back when Mara works with Claude.';
    expect(screen.getByText(again)).toBeTruthy();
    await person.click(screen.getByRole('button', { name: 'Back' }));
  }
});

test('one with nothing to leave out, or with its hook off, says nothing', async () => {
  const pieces = [piece(), { ...hook, is_on: false }];
  const mara = agent({ ai: 'codex', model: 'gpt-6-luna' });
  const { person } = await open({ agents: [mara] }, { agent_page: agentPage({ pieces }) });
  await configure(person);
  const its = await sheet(person);
  const alone = within(its.getByRole('region', { name: 'Runs on its own, without asking you' }));
  expect(alone.getByRole('listitem').textContent).toBe('SpellingOff');
  expect(its.queryByText(/do not run/)).toBeNull();
  await person.click(its.getByRole('button', { name: 'See its files' }));
  expect(screen.queryByText('Not with Codex')).toBeNull();
});

test('its name, its job and its face are of the person, also before it is created', async () => {
  const draft = agent({ is_draft: true, is_waiting: true });
  const { rust, person } = await open({ agents: [draft] }, { agent_page: proposal });
  await goTo(person, /^Mara/);
  const its = await sheet(person);
  const name = its.getByRole<HTMLInputElement>('textbox', { name: 'Name' });
  // Left blank it is as it was, and Escape is only for what is being written
  await person.clear(name);
  await person.keyboard('{Enter}');
  expect([name.value, rust.asked('set_agent_look')]).toEqual(['Mara', []]);
  await person.type(name, 'x{Escape}');
  expect(name.value).toBe('Mara');
  await person.clear(name);
  await person.type(name, 'Vera{Enter}');
  const first = [{ agent: 'mara', name: 'Vera' }];
  await waitFor(() => expect(rust.asked('set_agent_look')).toEqual(first));
  await person.click(its.getByRole('button', { name: 'Change its face' }));
  const look = dialog('Change its face');
  const faces = within(look.getByRole('group', { name: 'Faces' }));
  expect(faces.getByRole('button', { name: 'Face 1', pressed: true })).toBeTruthy();
  await person.click(faces.getByRole('button', { name: 'Face 3' }));
  // What is stepped goes on from the face that was chosen
  const glasses = look.getByRole('group', { name: 'Glasses' });
  await waitFor(() => expect(glasses.querySelector('output')!.textContent).not.toBe(''));
  for (let i = 0; i < 6 && !/^2 of 5$/.test(glasses.querySelector('output')!.textContent); i++) {
    const before = glasses.querySelector('output')!.textContent;
    await person.click(look.getByRole('button', { name: 'Glasses: the next one' }));
    await waitFor(() => expect(glasses.querySelector('output')!.textContent).not.toBe(before));
  }
  await person.click(look.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(rust.asked('set_agent_look')).toHaveLength(2));
  const saved = rust.asked('set_agent_look')[1]!;
  // Only its face: the window does not know yet of the name it was given a moment ago
  expect(Object.keys(saved).filter((x) => saved[x] !== undefined)).toEqual(['agent', 'face']);
  expect(saved.face).toMatch(/^mara-2 hair=\d+ glasses=2 beard=0$/);
  expect(screen.queryByRole('dialog', { name: 'Change its face' })).toBeNull();
});

test('what is being written stays while its AI gives it a name', async () => {
  const coming = agent({ is_draft: true, name: '', job: '', builder: 'claude' });
  const nameless = agentPage({ name: '', job: '', pieces: [] });
  const { rust, person } = await open({ agents: [coming] }, { agent_page: nameless });
  await goTo(person, /^New agent/);
  const its = await sheet(person);
  const field = (name: string) => its.getByRole<HTMLInputElement>('textbox', { name });
  await person.type(field('What it does'), 'News');
  rust.answer('agent_page', agentPage({ pieces: [] }));
  await rust.tell('conversation', 'mara');
  await waitFor(() => expect(field('Name').value).toBe('Mara'));
  expect(field('What it does').value).toBe('News');
  await person.keyboard('{Enter}');
  await waitFor(() =>
    // The name is still of its AI: nobody chose it
    expect(rust.asked('set_agent_look')).toEqual([{ agent: 'mara', job: 'News' }]),
  );
});
