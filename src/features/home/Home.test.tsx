import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { permission, project, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { box, list, open, opened, projects, sidebar, start } from '@lacrax/test/window';

moveClock();

test('it opens ready to write, and what is asked with no project is a chat', async () => {
  const chat = task('running', { id: 'new', project: '', title: 'hello', is_named: false });
  const { rust, person } = await open(
    { load_state: state([], { projects: [] }), create_task: chat },
    false,
  );
  await waitFor(() => expect(document.activeElement).toBe(start().getByRole('textbox')));
  expect(start().getByText(/^A conversation\. It opens no folder/)).toBeTruthy();
  await person.keyboard('hello');
  rust.answer('load_state', state([chat], { projects: [] }));
  await person.keyboard('{Enter}');
  expect(rust.asked('create_task')).toMatchObject([{ project: '', prompt: { text: 'hello' } }]);
  // Alone on the sheet, with nothing of a repository in it.
  expect(await screen.findByRole('heading', { level: 1, name: 'New chat' })).toBeTruthy();
  expect(screen.queryByRole('tab')).toBeNull();
  // Its answer asks for nothing: it goes on, and nobody has to close it.
  const answered = { ...chat, status: 'idle' as const, title: 'A greeting', is_named: true };
  rust.answer('load_state', state([answered], { projects: [] }));
  await rust.tell('tasks');
  expect(await screen.findByRole('heading', { level: 1, name: 'A greeting' })).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Pending decision' })).toBeNull();
  await person.type(box(), 'and more{Enter}');
  expect(rust.asked('send_message')).toMatchObject([{ task: 'new', prompt: { text: 'and more' } }]);
});

test('under the box of the start is what waits for the person, and it opens whole', async () => {
  const { person } = await open({ load_state: state([permission(), task('running')]) }, false);
  const waiting = within(start().getByRole('region', { name: 'Need you' }));
  expect(waiting.getAllByRole('button', { name: /A task in/ })).toHaveLength(1);
  await person.click(waiting.getByRole('button', { name: /A task in permission/ }));
  expect(opened()).toBe('A task in permission');
});

test('whoever cannot go on comes before what only ended, and the one that waits longest first', async () => {
  const old = permission({ id: 'old', title: 'Old', since: Date.now() - 9e6 });
  const ended = task('idle', { title: 'Ended', since: Date.now() - 9e7 });
  const tasks = [ended, task('question', { title: 'New' }), old, task('running')];
  await open({ load_state: state(tasks) }, false);
  const rows = within(screen.getByRole('region', { name: 'Need you' })).getAllByRole('button');
  expect(rows.map((row) => row.querySelector('b')!.textContent)).toEqual(['Old', 'New', 'Ended']);
});

test('a project is added from the box, and the work goes to it', async () => {
  const { rust, person } = await open({ load_state: state([], { projects: [] }) }, false);
  const added = project({ id: 'blog', name: 'blog', path: 'C:/blog' });
  rust.answer('plugin:dialog|open', 'C:/blog');
  rust.answer('add_project', () => {
    rust.answer('load_state', state([], { projects: [added] }));
    return added;
  });
  await person.click(start().getByRole('menuitem', { name: 'Add a project…' }));
  expect(await start().findByRole('button', { name: 'Where: blog' })).toBeTruthy();
  expect(start().getByText(/^It works in your folder/)).toBeTruthy();
  expect(start().getByRole('button', { name: 'Create task' })).toBeTruthy();
});

test('under the box is the project, with the branch that the person has open', async () => {
  const on = (branch: string) => ({ pieces: [], branch });
  const answers = { load_state: state([], { projects }), project_page: on('main') };
  const { rust, person } = await open(answers, false);
  expect(start().queryByText('main')).toBeNull();
  await person.click(start().getByRole('menuitemradio', { name: /^shop/ }));
  expect(await start().findByText('main')).toBeTruthy();
  // They change it in another window
  rust.answer('project_page', on('develop'));
  dispatchEvent(new Event('focus'));
  expect(await start().findByText('develop')).toBeTruthy();
  // In a folder with no git there is none to tell
  rust.answer('project_page', on(''));
  dispatchEvent(new Event('focus'));
  await waitFor(() => expect(start().queryByText('develop')).toBeNull());
});

test('a new task keeps what was written until it is created', async () => {
  const { rust, person } = await open({
    load_state: state([permission()], { projects }),
    create_task: task('queued'),
  });
  const go = () => person.click(screen.getByRole('button', { name: 'New chat' }));
  await go();
  await person.click(start().getByRole('menuitemradio', { name: /^blog/ }));
  await person.type(start().getByRole('textbox'), 'Rework the prices');
  await person.click(screen.getByRole('button', { name: /^shop/ }));
  await go();
  expect(start().getByRole<HTMLTextAreaElement>('textbox').value).toBe('Rework the prices');
  rust.answer('load_state', state([permission(), task('queued')], { projects }));
  await person.click(start().getByRole('button', { name: 'Create task' }));
  expect(rust.asked('create_task')[0]).toMatchObject({
    project: 'blog',
    prompt: { text: 'Rework the prices' },
  });
  await waitFor(() => expect(screen.queryByRole('main', { name: 'Start' })).toBeNull());
  await go();
  expect(start().getByRole<HTMLTextAreaElement>('textbox').value).toBe('');
});

test('the page of a project has only its tasks, and first what waits', async () => {
  const tasks = [
    task('idle', { id: 'old', title: 'Ended before', is_seen: true, since: 1 }),
    task('running', { title: 'Working' }),
    permission({ title: 'Waiting' }),
    task('idle', { id: 'seen', title: 'Ended', is_seen: true }),
    task('idle', { project: 'blog' }),
  ];
  const { person } = await open({ load_state: state(tasks, { projects }) }, false);
  await person.click(sidebar().getByRole('button', { name: /^shop/ }));
  const rows = list().getAllByRole('button');
  const names = rows.map((row) => row.querySelector('b')!.textContent);
  expect(names).toEqual(['Waiting', 'Working', 'Ended', 'Ended before']);
  await person.click(sidebar().getByRole('button', { name: /^blog/ }));
  expect(list().getAllByRole('button')).toHaveLength(1);
  expect(list().getByText('A task in idle')).toBeTruthy();
});
