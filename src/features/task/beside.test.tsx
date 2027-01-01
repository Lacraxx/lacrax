import { readFileSync } from 'node:fs';
import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';
import { COVERS } from '@lacrax/components/ui/SidePanel';
import type { DiffLine, Task } from '@lacrax/lib/api';
import {
  checkRow,
  fileChange,
  message,
  permission,
  settings,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock, stopClock } from '@lacrax/test/clock';
import {
  box,
  decision,
  details,
  inMain,
  open,
  openBeside,
  openDetails,
  side,
} from '@lacrax/test/window';

moveClock();
afterEach(() => vi.unstubAllGlobals());

const FILES = ['src/a.ts', 'src/b.ts'];
const inside = ({ path }: { path: string }): DiffLine[] => [
  { sign: '+', n: 1, was: null, text: `inside ${path}` },
];
const CHANGED = {
  list_changes: FILES.map((path) => fileChange(path, { added: 4, removed: 1 })),
  file_diff: inside,
  list_files: [...FILES, 'README.md'],
  conversation: [
    message({ kind: 'user', text: 'Do it' }),
    ...FILES.map((text) => message({ kind: 'action', verb: 'edit', text })),
  ],
};
const openTask = (own: Task = task('running'), answers: Record<string, unknown> = {}) =>
  open({ load_state: state([own]), ...CHANGED, ...answers });

const chat = () => screen.queryByRole('region', { name: 'Conversation' });
const panel = () => screen.queryByRole('complementary', { name: 'Changes and files' });
const inPanel = () => within(panel()!);
const button = () => inMain().getByRole('button', { name: /^Details/ });
const openCode = (person: UserEvent) => openBeside(person, 'Changes');
const waits = () => inMain().queryByRole('button', { name: 'An answer waits for you' });
// Without it, a press on nothing would go where the last one went, and prove nothing
const goBack = (person: UserEvent) =>
  person.click(inMain().getByRole('button', { name: 'An answer waits for you' }));
const press = (person: UserEvent, name: string | RegExp) =>
  person.click(inPanel().getByRole('button', { name }));

// How wide the sheet is, as the browser would tell it
function sheetOf(width: number) {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      private readonly tell: ResizeObserverCallback;
      constructor(tell: ResizeObserverCallback) {
        this.tell = tell;
      }
      observe() {
        this.tell([{ contentRect: { width } } as ResizeObserverEntry], this);
      }
      unobserve() {}
      disconnect() {}
    },
  );
}

test('where it works, what it changed and what runs are next to the chat, each thing once', async () => {
  const running = [
    {
      id: 'b1',
      command: 'pnpm dev --open',
      address: 'localhost:5173',
      since: Date.now() - 12 * 60000,
    },
  ];
  const { person, rust } = await openTask(task('idle', { running }));
  expect(screen.queryByRole('complementary', { name: 'Details' })).toBeNull();
  await person.click(await inMain().findByRole('button', { name: 'Details +8 −2' }));
  // In it they are with more room: the button only closes it
  expect(button().textContent).toBe('Details');
  const part = (name: string) => within(details().getByRole('region', { name }));
  const where = part('Where it works');
  expect(await where.findByText('develop')).toBeTruthy();
  await person.click(
    where.getByRole('button', { name: /^shop\s*C:\/repos\/shop\s*Open in VS Code/ }),
  );
  expect(rust.asked('open_editor')).toEqual([{ task: 'idle' }]);
  const changed = part('What it changed');
  expect(changed.getByRole('heading').textContent).toBe('What it changed+8 −2');
  expect(changed.getAllByRole('button').map((x) => x.textContent)).toEqual([
    'a.tssrc+4 −1',
    'b.tssrc+4 −1',
  ]);
  const runs = part('What is running');
  expect(runs.getByText(/localhost:5173/).closest('small')!.textContent).toBe(
    'localhost:5173, for 12 min',
  );
  await person.click(runs.getByRole('button', { name: 'Stop pnpm dev --open' }));
  expect(rust.asked('stop_running')).toEqual([{ task: 'idle', id: 'b1' }]);
  // Nothing goes on, and nothing is said of it
  rust.answer('load_state', state([task('idle')]));
  await rust.tell('tasks');
  await waitFor(() =>
    expect(details().queryByRole('region', { name: 'What is running' })).toBeNull(),
  );
});

test('a file of the details leads to its changes in the same panel, and there is a way back', async () => {
  const { person } = await openTask();
  await openDetails(person);
  expect(document.activeElement).toBe(screen.getByRole('complementary', { name: 'Details' }));
  await person.click(await details().findByRole('button', { name: /^b\.ts/ }));
  const code = await inPanel().findByRole('region', { name: 'Changes in src/b.ts' });
  expect(code.textContent).toContain('inside src/b.ts');
  expect(inPanel().getByRole('region', { name: 'src/b.ts' }).contains(document.activeElement)).toBe(
    true,
  );
  expect(chat()).toBeTruthy();
  await press(person, 'Back to the details');
  expect(panel()).toBeNull();
  expect(details().getByRole('button', { name: /^b\.ts/ })).toBeTruthy();
  // With the keyboard, one step back each time
  await person.click(details().getByRole('button', { name: 'See its files' }));
  expect(inPanel().getByRole('tab', { name: 'Files', selected: true })).toBeTruthy();
  await person.keyboard('{Escape}');
  expect(details()).toBeTruthy();
  await person.keyboard('{Escape}');
  expect(screen.queryByRole('complementary', { name: 'Details' })).toBeNull();
  expect(document.activeElement).toBe(button());
  // The same button that opens it closes it
  await person.click(button());
  await person.click(button());
  expect(screen.queryByRole('complementary', { name: 'Details' })).toBeNull();
});

test('how it was checked is one line of its details', async () => {
  const rows = ['passed', 'passed'].map((state, i) =>
    checkRow({ state: state as 'passed' }, { command: `c${i}` }),
  );
  const task_checks = { is_set: true, rows, moved: [] };
  const { person } = await openTask(task('idle'), { task_checks });
  await openDetails(person);
  await person.click(await details().findByRole('button', { name: 'The 2 checks passed' }));
  expect(await inPanel().findByRole('region', { name: 'Checks' })).toBeTruthy();
});

test('bigger, it takes the place of the chat, and the box stays under it', async () => {
  const { person } = await openTask();
  const said = chat();
  const own = box();
  await person.type(own, 'Halfway');
  await openCode(person);
  // Next to the chat there is no room for the list, nor for two columns
  expect(inPanel().queryByRole('navigation', { name: 'Changed files' })).toBeNull();
  expect(inPanel().queryByRole('radio', { name: 'Two columns' })).toBeNull();
  await press(person, 'Make it bigger');
  expect(chat()).toBeNull();
  expect(inPanel().getByRole('navigation', { name: 'Changed files' })).toBeTruthy();
  expect(inPanel().getByRole('radio', { name: 'Two columns' })).toBeTruthy();
  expect(box()).toBe(own);
  expect(own.value).toBe('Halfway');
  await press(person, 'Back to the chat');
  // The very same one: whoever was reading above is still there
  expect(chat()).toBe(said);
  expect(panel()).toBeTruthy();
  await press(person, 'Make it bigger');
  await person.keyboard('{Escape}');
  expect(chat() && panel()).toBeTruthy();
  // Opened again, it is next to the chat
  await press(person, 'Make it bigger');
  await press(person, 'Close');
  await openCode(person);
  expect(chat()).toBeTruthy();
});

test('opening the task again leaves only its chat', async () => {
  const { person } = await openTask();
  await openCode(person);
  await press(person, 'Make it bigger');
  await person.click(side().getByText('A task in running'));
  expect(panel()).toBeNull();
  expect(chat()).toBeTruthy();
  await openCode(person);
  expect(chat() && panel()).toBeTruthy();
});

test('with nothing changed, its files are one press away, and a chat has none', async () => {
  const talk = task('idle', { id: 'talk', project: '', title: 'Only a chat' });
  const load_state = state([task('running'), talk]);
  const { person } = await openTask(task('running'), { load_state, list_changes: [] });
  expect(button().textContent).toBe('Details');
  await openDetails(person);
  expect(await details().findByText('Nothing yet.')).toBeTruthy();
  await person.click(button());
  await openCode(person);
  expect(await inPanel().findByText('No changes yet')).toBeTruthy();
  await person.click(inPanel().getByRole('tab', { name: 'Files' }));
  expect(await inPanel().findByRole('button', { name: 'README.md' })).toBeTruthy();
  await person.click(side().getByText(talk.title));
  expect(inMain().queryByRole('button', { name: /^Details/ })).toBeNull();
});

test('next to the chat, a file takes the place of the list, and gives it back', async () => {
  const { person } = await openTask(task('running'), { read_file: 'const a = 1;\n' });
  await openCode(person);
  await person.click(inPanel().getByRole('tab', { name: 'Files' }));
  const list = () => inPanel().queryByRole('navigation', { name: 'Project files' });
  await person.click(await inPanel().findByRole('button', { name: 'README.md' }));
  expect(await inPanel().findByRole('region', { name: 'Contents of README.md' })).toBeTruthy();
  expect(list()).toBeNull();
  const back = inPanel().getByRole('button', { name: 'All the files' });
  expect(document.activeElement).toBe(back);
  await person.click(back);
  expect(document.activeElement).toBe(inPanel().getByRole('button', { name: 'README.md' }));
  // With the whole sheet there is room for both
  await person.click(inPanel().getByRole('button', { name: 'README.md' }));
  await press(person, 'Make it bigger');
  expect(list()).toBeTruthy();
  expect(inPanel().getByRole('region', { name: 'Contents of README.md' })).toBeTruthy();
  expect(inPanel().queryByRole('button', { name: 'All the files' })).toBeNull();
});

test('each file that the chat names leads to its changes, as many times as it is pressed', async () => {
  const { rust, person } = await openTask();
  const seen: (string | undefined)[] = [];
  vi.spyOn(HTMLElement.prototype, 'scrollIntoView').mockImplementation(function (
    this: HTMLElement,
  ) {
    seen.push(this.dataset.path);
  });
  const go = (name: RegExp) => person.click(within(chat()!).getByRole('button', { name }));
  await waitFor(() => go(/^(What it has done|Edited )/));
  await go(/^Edited b\.ts/);
  expect(seen).toEqual(['src/b.ts']);
  await go(/^Edited a\.ts/);
  await go(/^Edited b\.ts/);
  await go(/^Edited b\.ts/);
  expect(seen).toEqual(['src/b.ts', 'src/a.ts', 'src/b.ts', 'src/b.ts']);
  // The keyboard goes on from that file
  const file = inPanel().getByRole('region', { name: 'src/b.ts' });
  expect(file.contains(document.activeElement)).toBe(true);
  // Undone and done again by its agent, nobody asked to go there
  box().focus();
  box().blur();
  rust.answer('list_changes', []);
  await rust.tell('checks', 'running');
  expect(await inPanel().findByText('No changes yet')).toBeTruthy();
  rust.answer('list_changes', CHANGED.list_changes);
  await rust.tell('checks', 'running');
  expect(await inPanel().findByRole('region', { name: 'src/b.ts' })).toBeTruthy();
  expect(seen).toHaveLength(4);
  vi.restoreAllMocks();
});

test('what waits in the chat is told only while it is out of sight', async () => {
  const { person } = await openTask(permission());
  await openCode(person);
  expect(waits()).toBeNull();
  await press(person, 'Make it bigger');
  await goBack(person);
  // Next to it, whoever was reviewing does not lose their place
  expect(decision().getByRole('button', { name: 'Allow' })).toBeTruthy();
  expect(panel()).toBeTruthy();
  expect(waits()).toBeNull();
  expect(document.activeElement).toBe(chat());
});

test('in a narrow sheet the panel is over the chat, and what waits there is told too', async () => {
  sheetOf(900);
  const { person } = await openTask(permission());
  expect(waits()).toBeNull();
  await openCode(person);
  await goBack(person);
  expect(panel()).toBeNull();
  expect(decision().getByRole('button', { name: 'Allow' })).toBeTruthy();
  // Next to the chat it would still cover it
  await openCode(person);
  await press(person, 'Make it bigger');
  await goBack(person);
  expect(panel()).toBeNull();
});

test('the width from which the panel covers the chat is one, also in the styles', () => {
  for (const name of ['components/ui/SidePanel', 'features/task/TaskView'])
    expect(readFileSync(`src/${name}.module.css`, 'utf8')).toContain(
      `@container sheet (max-width: ${COVERS}px)`,
    );
});

test('a press on what the panel has just moved does not decide', async () => {
  const clock = stopClock();
  const { rust, person } = await openTask(permission());
  const allow = () => person.click(decision().getByRole('button', { name: 'Allow' }));
  clock.pass(600);
  await openCode(person);
  await allow();
  clock.pass(600);
  await press(person, 'Close');
  await allow();
  expect(rust.asked('answer_permission')).toEqual([]);
  clock.pass(600);
  await allow();
  expect(rust.asked('answer_permission')).toHaveLength(1);
});

test('it is as wide as it was left, apart from the panel of the other pages', async () => {
  const { rust, person } = await openTask();
  await openCode(person);
  const edge = inMain().getByRole('separator', { name: 'Width of the panel' });
  expect(edge.getAttribute('aria-valuenow')).toBe('500');
  edge.focus();
  await person.keyboard('{ArrowLeft}');
  expect(rust.asked('save_settings')).toEqual([{ settings: { ...settings, review_width: 516 } }]);
});

test('the count says it once when it goes up', async () => {
  const { rust } = await openTask();
  const grew = () => button().querySelector('[data-grew]');
  await inMain().findByRole('button', { name: 'Details +8 −2' });
  expect(grew()).toBeNull();
  const now = (added: number) => {
    rust.answer('list_changes', [fileChange('src/a.ts', { added })]);
    return rust.tell('checks', 'running');
  };
  await now(40);
  await inMain().findByRole('button', { name: 'Details +40' });
  const first = grew();
  expect(first).toBeTruthy();
  await now(41);
  await inMain().findByRole('button', { name: 'Details +41' });
  // Another one, for it to be seen again
  expect(grew() !== first && !!grew()).toBe(true);
});

test('Escape leaves the comment that is being written, and not the panel', async () => {
  const { person } = await openTask();
  await openCode(person);
  const code = await inPanel().findByRole('region', { name: 'Changes in src/a.ts' });
  await person.click(within(code).getByRole('button', { name: 'Comment on line 1' }));
  await person.keyboard('Why{Escape}');
  expect(within(code).queryByRole('textbox')).toBeNull();
  await act(async () => {});
  expect(panel()).toBeTruthy();
});
