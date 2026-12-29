import { createEvent, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import type { Prompt } from '@lacrax/lib/api';
import { failure, fileChange, project, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { box, choose, inMain, open } from '@lacrax/test/window';

moveClock();

const list_files = ['README.md', 'src/lib/list.ts', 'src/orders/list.ts', 'src/list all.ts'];
// Each one in its own task: what is written in a box stays there for the next test
const own = (id: string) => state([task('review', { id })]);
const found = () => screen.queryByRole('listbox', { name: 'Project files' });
const names = () =>
  within(found()!)
    .getAllByRole('option')
    .map((x) => x.textContent);
const chosen = () => within(found()!).getByRole('option', { selected: true }).textContent;

test('an @ brings the files, first what the task changed, and Enter writes the one chosen', async () => {
  const list_changes = [fileChange('src/orders/list.ts')];
  const { rust, person } = await open({ load_state: own('first'), list_files, list_changes });
  await inMain().findByRole('button', { name: /^Changes 1/ });
  await person.type(box(), 'As in ');
  expect(rust.asked('list_files')).toEqual([]);
  await person.type(box(), '@lis');
  await waitFor(() => expect(names()).toHaveLength(3));
  expect(names()).toEqual(['list.tssrc/orders', 'list.tssrc/lib', 'list all.tssrc']);
  expect(chosen()).toBe('list.tssrc/orders');
  // Around, with the arrows, and a screen reader is told which one
  await person.keyboard('{ArrowUp}');
  expect(chosen()).toBe('list all.tssrc');
  const id = box().getAttribute('aria-activedescendant')!;
  expect(document.getElementById(id)!.textContent).toBe('list all.tssrc');
  await person.keyboard('{ArrowDown}{ArrowDown}{Enter}');
  expect(box().value).toBe('As in @src/lib/list.ts ');
  expect(found()).toBeNull();
  expect(rust.asked('send_message')).toEqual([]);
  // The person goes on from there, and then Enter sends it
  await person.keyboard('please{Enter}');
  await waitFor(() => expect(rust.asked('send_message')).toHaveLength(1));
  const sent = rust.asked('send_message')[0]!.prompt as Prompt;
  expect(sent.text).toBe('As in @src/lib/list.ts please');
});

test('with nothing like it nothing comes out, and Enter sends', async () => {
  const { rust, person } = await open({ load_state: own('nothing'), list_files });
  await person.type(box(), 'Ask @li');
  await waitFor(() => expect(found()).toBeTruthy());
  await person.type(box(), 'sa');
  expect(found()).toBeNull();
  await person.keyboard('{Enter}');
  await waitFor(() => expect(rust.asked('send_message')).toHaveLength(1));
});

test('Escape leaves it closed while that name is written, and another @ opens it again', async () => {
  const { person } = await open({ load_state: own('escape'), list_files });
  await person.type(box(), '@l');
  await waitFor(() => expect(found()).toBeTruthy());
  await person.keyboard('{Escape}');
  expect(found()).toBeNull();
  await person.keyboard('is');
  expect(found()).toBeNull();
  await person.keyboard(' @l');
  expect(found()).toBeTruthy();
  // Neither going somewhere else in the text, nor out of the box, leaves it there
  await person.keyboard('{ArrowLeft}');
  expect(found()).toBeNull();
  await person.keyboard('{ArrowRight}i');
  expect(found()).toBeTruthy();
  // Gone to another window, what was being written is still there on coming back
  fireEvent.blur(box());
  expect(found()).toBeTruthy();
  await person.tab({ shift: true });
  expect(document.activeElement).not.toBe(box());
  expect(found()).toBeNull();
});

test('in the middle of a text only the name is changed, and one with a space goes in quotes', async () => {
  const { person } = await open({ load_state: own('middle'), list_files });
  await person.type(box(), 'See  and tell me');
  box().setSelectionRange(4, 4);
  await person.type(box(), '@all', { initialSelectionStart: 4 });
  await waitFor(() => expect(found()).toBeTruthy());
  const file = within(found()!).getByRole('option');
  // Pressing it does not take the keyboard out of the box
  const press = createEvent.mouseDown(file);
  fireEvent(file, press);
  expect(press.defaultPrevented).toBe(true);
  await person.click(file);
  expect(box().value).toBe('See @"src/list all.ts" and tell me');
  expect(document.activeElement).toBe(box());
  expect(box().selectionStart).toBe('See @"src/list all.ts" '.length);
});

test('with no room for all of them, the one that is chosen is always in sight', async () => {
  const { person } = await open({ load_state: own('low'), list_files });
  const seen: (string | null)[] = [];
  vi.spyOn(HTMLElement.prototype, 'scrollIntoView').mockImplementation(function (
    this: HTMLElement,
  ) {
    seen.push(this.textContent);
  });
  await person.type(box(), '@li');
  await waitFor(() => expect(found()).toBeTruthy());
  await person.keyboard('{ArrowDown}{ArrowDown}');
  vi.restoreAllMocks();
  expect(seen.slice(-2)).toEqual(['list.tssrc/orders', 'list all.tssrc']);
});

test('choosing a word in a Japanese or Chinese keyboard does not choose a file', async () => {
  const { person } = await open({ load_state: own('keyboard'), list_files });
  await person.type(box(), '@li');
  await waitFor(() => expect(found()).toBeTruthy());
  fireEvent.keyDown(box(), { key: 'Enter', isComposing: true });
  expect(box().value).toBe('@li');
});

test('the + begins it, after what was already written', async () => {
  const { person } = await open({ load_state: own('plus'), list_files });
  await person.type(box(), 'As in');
  const line = inMain().getByRole('menuitem', { name: /^A file of the project/ });
  expect(line.textContent).toContain('Or write @ and its name');
  await person.click(line);
  expect(box().value).toBe('As in @');
  expect(document.activeElement).toBe(box());
  await waitFor(() => expect(names()).toHaveLength(4));
  await person.keyboard('{Tab}');
  expect(box().value).toBe('As in @README.md ');
});

test('where something new begins, they are those of its project, and a chat has none', async () => {
  const projects = [project({ id: 'shop', name: 'shop' })];
  const { rust, person } = await open(
    { load_state: state([], { projects }), project_files: ['src/shop.ts'] },
    false,
  );
  const line = () => inMain().queryByRole('menuitem', { name: /^A file of the project/ });
  await person.type(box(), '@s');
  expect(line()).toBeNull();
  await person.clear(box());
  await person.click(inMain().getByRole('menuitemradio', { name: /^shop/ }));
  expect(line()).toBeTruthy();
  expect(rust.asked('project_files')).toEqual([]);
  await person.type(box(), '@s');
  await waitFor(() => expect(names()).toEqual(['shop.tssrc']));
  expect(rust.asked('project_files')).toEqual([{ project: 'shop' }]);
  expect(rust.asked('list_files')).toEqual([]);
});

test('a chat that has begun has no files to name, and neither has what cannot be read', async () => {
  const talk = task('idle', { id: 'talk', project: '', title: 'Only a chat' });
  const { rust, person } = await open({
    load_state: state([task('review'), talk]),
    list_files: failure('work_discarded'),
  });
  await person.type(box(), '@l');
  await waitFor(() => expect(rust.asked('list_files')).toHaveLength(1));
  expect(found()).toBeNull();
  await choose(person, talk.title);
  await person.type(box(), '@l');
  expect(found()).toBeNull();
  expect(rust.asked('list_files')).toHaveLength(1);
  expect(inMain().queryByRole('menuitem', { name: /^A file of the project/ })).toBeNull();
});
