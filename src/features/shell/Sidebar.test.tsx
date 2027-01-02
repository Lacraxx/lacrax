import { act, screen, waitFor, within } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { Status } from '@lacrax/lib/api';
import { agent, permission, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { list, open, openKeeping, opened, projects, sidebar } from '@lacrax/test/window';

moveClock();

test('the sidebar is agents, projects with their tasks, and chats', async () => {
  const chat = task('idle', { id: 'chat', project: '', title: 'About dates' });
  const tasks = [permission(), task('idle', { is_seen: true }), chat];
  const { person, saved } = await openKeeping({ tasks, projects });
  const parts = sidebar().getAllByRole('heading', { level: 2 });
  expect(parts.map((x) => x.textContent)).toEqual(['Agents', 'Projects', 'Chats']);
  // One that waits is told in words too, on its row and on the one of its project
  expect(sidebar().getByRole('button', { name: /^shop, Needs you/ })).toBeTruthy();
  await person.click(
    sidebar().getByRole('button', { name: 'A task in permission Claude. Permission' }),
  );
  expect(opened()).toBe('A task in permission');
  // The arrow only folds it, and it stays so
  await person.click(sidebar().getByRole('button', { name: 'Fold shop' }));
  expect(opened()).toBe('A task in permission');
  expect(sidebar().queryByRole('button', { name: /^A task in/ })).toBeNull();
  expect(saved()).toEqual(['project shop']);
  // Its name leads to its page and unfolds it, and once there it folds it too
  await person.click(sidebar().getByRole('button', { name: /^shop/ }));
  expect(screen.getByRole('main', { name: 'shop' })).toBeTruthy();
  expect(sidebar().getAllByRole('button', { name: /^A task in/ })).toHaveLength(2);
  await person.click(sidebar().getByRole('button', { name: /^shop/ }));
  expect(sidebar().queryByRole('button', { name: /^A task in/ })).toBeNull();
  // With nothing under it, there is nothing to fold
  expect(sidebar().queryByRole('button', { name: /old blog$/ })).toBeNull();
});

test('of many that ended only the last ones are in the sidebar, and all of them in its page', async () => {
  const tasks = Array.from({ length: 8 }, (_, i) =>
    task('idle', { id: `${i}`, title: `Old ${i}`, since: i, created_at: i, is_seen: true }),
  );
  const { person } = await open({ load_state: state(tasks) }, false);
  const names = sidebar().getAllByRole('button', { name: /^Old/ });
  expect(names.map((x) => x.textContent)).toEqual(
    [7, 6, 5, 4, 3].map((i) => `Old ${i}Claude. Finished`),
  );
  await person.click(sidebar().getByRole('button', { name: 'See all 8' }));
  expect(list().getAllByRole('button', { name: /Old/ })).toHaveLength(8);
});

test('every chat is in its own page, and the last ones in the sidebar', async () => {
  const chats = Array.from({ length: 7 }, (_, i) =>
    task('idle', { id: `${i}`, project: '', title: `Chat ${i}`, since: i }),
  );
  const { person } = await open({ load_state: state(chats) }, false);
  expect(sidebar().getAllByRole('button', { name: /^Chat \d/ })).toHaveLength(5);
  await person.click(sidebar().getByRole('button', { name: 'See all of them' }));
  const page = within(screen.getByRole('main', { name: 'Chats' }));
  expect(page.getAllByRole('button')).toHaveLength(7);
  await person.click(page.getByRole('button', { name: /Chat 0/ }));
  expect(opened()).toBe('Chat 0');
});

test('a chat that waits stays in the sidebar, however old it is', async () => {
  const old = permission({ id: 'old', title: 'Chat that waits', project: '', since: 0 });
  const chats = Array.from({ length: 6 }, (_, i) =>
    task('idle', { id: `${i}`, project: '', title: `Chat ${i}`, since: i + 1 }),
  );
  await open({ load_state: state([old, ...chats.map((x) => ({ ...x, is_seen: true }))]) }, false);
  const names = sidebar().getAllByRole('button', { name: /^Chat (\d|that)/ });
  expect(names.map((x) => x.textContent)).toEqual([
    ...[5, 4, 3, 2].map((i) => `Chat ${i}`),
    'Chat that waitsPermission',
  ]);
});

test('an answer that nobody has read is told apart, and only until it is opened', async () => {
  const chat = (is_seen: boolean) =>
    task('idle', { id: 'chat', project: '', title: 'About dates', is_seen });
  const { rust, person } = await open({ load_state: state([chat(false)]) }, false);
  const row = () => sidebar().getByRole('button', { name: /^About dates/ });
  expect(row().textContent).toContain('Not read yet');
  await person.click(row());
  await waitFor(() => expect(rust.asked('see_task')).toEqual([{ task: 'chat' }]));
  rust.answer('load_state', state([chat(true)]));
  await rust.tell('tasks');
  await waitFor(() => expect(row().textContent).not.toContain('Not read yet'));
  // Nor is it said again
  dispatchEvent(new Event('focus'));
  expect(rust.asked('see_task')).toHaveLength(1);
});

test('the title of a row says what goes on with it, and at its end there is only its agent', async () => {
  const chat = (status: Status, title: string, is_seen = true) =>
    task(status, { id: title, project: '', title, is_seen });
  const noa = agent({ id: 'noa', name: 'Noa' });
  const chats = [
    chat('running', 'Works'),
    chat('question', 'Asks'),
    chat('idle', 'Unread', false),
    chat('idle', 'Calm'),
    { ...chat('question', 'Of Noa'), agent: 'noa' },
  ];
  const { person } = await open({ load_state: state(chats, { agents: [noa] }) }, false);
  const row = (name: string) => sidebar().getByRole('button', { name: new RegExp(`^${name}`) });
  const sign = (name: string) => within(row(name)).getByText(name).getAttribute('data-sign') ?? '';
  const signs = ['Works', 'Asks', 'Unread', 'Calm', 'Of Noa'].map(sign);
  expect(signs).toEqual(['works', 'waits', 'unread', '', 'waits']);
  const part = sidebar().getByRole('region', { name: 'Chats' });
  expect(part.querySelector('canvas, .piece')).toBeNull();
  // Her face is the only other thing, and it says nothing that the title does not
  expect(row('Of Noa').querySelectorAll('img, i')).toHaveLength(1);
  expect(row('Of Noa').textContent).toContain('Noa');
  // The one in front calls nobody, unless it asks for something
  await person.click(row('Works'));
  expect(sign('Works')).toBe('');
  expect(row('Works').textContent).toContain('In progress');
  await person.click(row('Asks'));
  expect([sign('Works'), sign('Asks')]).toEqual(['works', 'waits']);
});

test('what waits is said once: in its title, and folded in the one of its project', async () => {
  const noa = agent({ id: 'noa', name: 'Noa' });
  const tasks = [permission({ agent: 'noa' })];
  const { person } = await openKeeping({ tasks, agents: [noa], projects });
  // Folded, what is under it is still there, and nobody reaches it
  const waits = () =>
    [...document.querySelectorAll('aside [data-sign=waits]')]
      .filter((x) => !x.closest('[hidden]'))
      .map((x) => x.textContent);
  expect(waits()).toEqual(['A task in permission']);
  // Neither her row nor the project repeat it with a mark of their own
  expect(document.querySelector('aside .piece')).toBeNull();
  await person.click(sidebar().getByRole('button', { name: 'Fold shop' }));
  expect(waits()).toEqual(['shop']);
  expect(document.querySelector('aside .piece')).toBeNull();
});

test('folded, the chats are one icon with what is most urgent, and it opens their list', async () => {
  const chats = ['About dates', 'About ports'].map((title, i) =>
    task(i ? 'question' : 'running', { id: title, project: '', title }),
  );
  const { person } = await openKeeping({ tasks: chats });
  await person.click(screen.getByRole('button', { name: 'Fold the sidebar' }));
  expect(sidebar().queryByRole('button', { name: /^About/ })).toBeNull();
  const all = sidebar().getByRole('button', { name: 'Chats, Question' });
  expect(all.querySelector('[data-sign]')?.getAttribute('data-sign')).toBe('waits');
  const menu = within(sidebar().getByRole('menu', { name: 'Chats', hidden: true }));
  await person.click(menu.getByRole('menuitem', { name: /^About dates/, hidden: true }));
  expect(opened()).toBe('About dates');
});

test('what ended needs the person until it is opened', async () => {
  const review = (is_seen: boolean) => state([task('idle', { is_seen })]);
  const { rust, person } = await open({ load_state: review(false) }, false);
  const front = vi.spyOn(document, 'hasFocus').mockReturnValue(false);
  await person.click(sidebar().getByRole('button', { name: /^A task in idle/ }));
  // With the window behind another one, nobody has seen anything
  expect(rust.asked('see_task')).toEqual([]);
  expect(sidebar().getByRole('button', { name: /^shop, Needs you/ })).toBeTruthy();
  front.mockReturnValue(true);
  dispatchEvent(new Event('focus'));
  await waitFor(() => expect(rust.asked('see_task')).toEqual([{ task: 'idle' }]));
  rust.answer('load_state', review(true));
  await rust.tell('tasks');
  await waitFor(() =>
    expect(sidebar().queryByRole('button', { name: /^shop, Needs you/ })).toBeNull(),
  );
  // And there is nothing to say yes to
  expect(screen.queryByRole('region', { name: 'Pending decision' })).toBeNull();
});

test('a folded part of the sidebar says that something in it waits', async () => {
  const chat = permission({ id: 'c', title: 'A chat', project: '' });
  const { person } = await openKeeping({ tasks: [permission(), chat], projects });
  for (const name of ['Projects', 'Chats']) {
    // Open, it is said by the row that waits
    expect(sidebar().queryByRole('button', { name: new RegExp(`^${name}.*Needs you`) })).toBeNull();
    await person.click(sidebar().getByRole('button', { name: new RegExp(`^${name}`) }));
    expect(sidebar().getByRole('button', { name: new RegExp(`^${name}.*Needs you`) })).toBeTruthy();
  }
  await person.click(sidebar().getByRole('button', { name: 'Agents' }));
  expect(sidebar().getByRole('button', { name: 'Agents' })).toBeTruthy();
});

test('the sidebar folds with its button or with Ctrl B, and stays as it was left', async () => {
  const { person, saved, rust } = await openKeeping();
  await person.click(screen.getByRole('button', { name: 'Fold the sidebar' }));
  expect(saved()).toContain('sidebar');
  await rust.tell('tasks');
  const show = screen.getByRole('button', { name: 'Show the sidebar' });
  expect(show.getAttribute('aria-expanded')).toBe('false');
  // Folded, everything it leads to is still one click away
  expect(screen.getByRole('button', { name: /^shop/ })).toBeTruthy();
  await person.keyboard('{Control>}b{/Control}');
  expect(saved()).not.toContain('sidebar');
  expect(screen.getByRole('button', { name: 'Fold the sidebar' })).toBeTruthy();
});

test('each section of the sidebar folds on its own', async () => {
  const { person, saved } = await openKeeping();
  await person.click(screen.getByRole('button', { name: 'Projects' }));
  expect(screen.queryByRole('button', { name: /^shop/ })).toBeNull();
  expect(saved()).toEqual(['projects']);
});

test('a narrow window folds the sidebar by itself, without changing what was chosen', async () => {
  const width = (n: number) => act(async () => window.happyDOM.setViewport({ width: n }));
  const { person, rust } = await openKeeping();
  await width(1279);
  await person.click(await screen.findByRole('button', { name: 'Show the sidebar' }));
  expect(screen.getByRole('button', { name: 'Fold the sidebar' })).toBeTruthy();
  await width(1400);
  await width(1279);
  expect(await screen.findByRole('button', { name: 'Show the sidebar' })).toBeTruthy();
  await width(1400);
  expect(await screen.findByRole('button', { name: 'Fold the sidebar' })).toBeTruthy();
  expect(rust.asked('save_settings')).toEqual([]);
});
