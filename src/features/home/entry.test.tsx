import { act, screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import {
  claude,
  codex,
  failure,
  missing,
  program,
  programs,
  project,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { open, side, start } from '@lacrax/test/window';

moveClock();

const none = programs({ claude: missing('claude_missing') });
const empty = (change = {}) => state([], { projects: [], ...change });
const signedOut = { signed_in: false, email: '', plan: '' };
const corner = () => document.querySelector('[data-id="corner"]')!.textContent;
// What it lacks, over the box, and nowhere else
const panel = (name: string | RegExp) => within(start().getByRole('region', { name }));
const NEEDS = 'Which AI do you work with?';

// An answer that comes when the test says so
function later<T>() {
  let end!: (value: T | (() => never)) => void;
  const coming = new Promise<T>((done, fail) => {
    end = (value) => {
      if (typeof value !== 'function') return done(value);
      try {
        (value as () => never)();
      } catch (e) {
        fail(e);
      }
    };
  });
  return { answer: () => coming, end };
}

test('without any AI, one press brings its program and opens the window to sign in', async () => {
  const coming = later<boolean>();
  const signing = later<boolean>();
  const { rust, person } = await open(
    {
      load_state: empty(),
      program_info: none,
      install_program: coming.answer,
      sign_in: signing.answer,
    },
    false,
  );
  await screen.findByRole('heading', { name: NEEDS });
  // What each one needs is said before anybody pays for the wrong plan, and nothing can be sent
  expect(panel(NEEDS).getByText(/The free one does not include it/)).toBeTruthy();
  expect(start().queryByRole('region', { name: 'To begin' })).toBeNull();
  await person.click(panel(NEEDS).getByRole('button', { name: 'Install Claude Code' }));
  expect(rust.asked('install_program')).toEqual([{ ai: 'claude' }]);
  // What was pressed is gone: the keyboard goes on from what took its place
  await waitFor(() =>
    expect(document.activeElement).toBe(
      start().getByRole('region', { name: 'Installing Claude Code' }),
    ),
  );
  // What runs is there to read
  expect(
    await panel('Installing Claude Code').findByText('winget install claude_missing'),
  ).toBeTruthy();
  expect(side().getByRole('button', { name: /^Claude.*Installing/ })).toBeTruthy();
  expect(corner()).toBe('');
  rust.answer('program_info', programs());
  coming.end(false);
  // Its account comes a moment later, and nothing jumps meanwhile
  const waits = await screen.findByRole('heading', { name: 'Sign in, in its window' });
  rust.answer('load_state', empty({ accounts: [claude(signedOut)] }));
  await rust.tell('account');
  expect(rust.asked('sign_in')).toEqual([{ ai: 'claude' }]);
  expect(panel(waits.textContent!).getByRole('button', { name: 'Open it again' })).toBeTruthy();
  // The person signs in and that window closes: it goes on by itself
  rust.answer('refresh_account', async () => {
    rust.answer('load_state', empty({ accounts: [claude()] }));
    await rust.tell('account');
  });
  signing.end(true);
  await waitFor(() => expect(start().queryByRole('region', { name: /Sign in/ })).toBeNull());
  expect(await start().findByRole('region', { name: 'To begin' })).toBeTruthy();
  expect(document.activeElement).toBe(start().getByRole('textbox'));
});

test('one that already had a session is ready without another window', async () => {
  const { rust, person } = await open(
    { load_state: empty(), program_info: none, install_program: true },
    false,
  );
  const install = await start().findByRole('button', { name: 'Install Codex' });
  rust.answer(
    'program_info',
    programs({ claude: missing('claude_missing'), codex: program('0.180.0') }),
  );
  rust.answer('load_state', empty({ accounts: [codex()] }));
  await rust.tell('account');
  await person.click(install);
  expect(await start().findByRole('region', { name: 'To begin' })).toBeTruthy();
  expect(rust.asked('install_program')).toEqual([{ ai: 'codex' }]);
  expect(rust.asked('sign_in')).toEqual([]);
});

test('what could not be brought says why, next to it, and is tried again', async () => {
  const { rust, person } = await open(
    {
      load_state: empty(),
      program_info: none,
      install_program: failure('not_installed', 'No connection'),
    },
    false,
  );
  await person.click(await start().findByRole('button', { name: 'Install Claude Code' }));
  expect((await panel(NEEDS).findByRole('alert')).textContent).toContain('No connection');
  // Whoever cannot do it from here has its page
  await person.click(panel(NEEDS).getByRole('button', { name: 'How to install Claude Code' }));
  expect(rust.asked('open_link')[0]!.url).toContain('claude');
  // Stopping it is not a failure
  const coming = later<boolean>();
  rust.answer('install_program', coming.answer);
  await person.click(panel(NEEDS).getByRole('button', { name: 'Install Claude Code' }));
  await person.click(await panel('Installing Claude Code').findByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_installing')).toEqual([{ ai: 'claude' }]);
  coming.end(failure('stopped_by_person') as () => never);
  await screen.findByRole('heading', { name: NEEDS });
  expect(panel(NEEDS).queryByRole('alert')).toBeNull();
});

test('whoever goes to look at something else is told in the corner, and can come back', async () => {
  const coming = later<boolean>();
  const { rust, person } = await open(
    {
      load_state: state([task('idle')], { accounts: [] }),
      program_info: none,
      install_program: coming.answer,
    },
    false,
  );
  await person.click(await start().findByRole('button', { name: 'Install Claude Code' }));
  await person.click(side().getByText('A task in idle'));
  expect(corner()).toMatch(/^Installing Claude Code/);
  await person.click(screen.getByRole('button', { name: 'See it' }));
  expect(panel('Installing Claude Code')).toBeTruthy();
  expect(corner()).toBe('');
  await person.click(side().getByText('A task in idle'));
  coming.end(failure('not_installed', 'No connection') as () => never);
  // What failed stays there until it is looked at, and only until then
  await waitFor(() => expect(corner()).toMatch(/^Claude Code was not installed.*No connection/));
  await person.click(screen.getByRole('button', { name: 'See it' }));
  expect(panel(NEEDS).getByRole('alert')).toBeTruthy();
  await person.click(side().getByText('A task in idle'));
  expect(corner()).toBe('');
  expect(rust.asked('install_program')).toHaveLength(1);
});

test('one that is already here is found again or, if it is not, the person says where', async () => {
  const { rust, person } = await open({ load_state: empty(), program_info: none }, false);
  const mine = await start().findByRole('button', { name: 'I already have it on this PC' });
  await person.click(mine);
  expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeTruthy();
  await person.click(screen.getByRole('button', { name: 'Close' }));
  // Installed by hand meanwhile, coming back to the window is enough
  rust.answer('program_info', programs());
  rust.answer('load_state', empty({ accounts: [claude()] }));
  await rust.tell('account');
  act(() => void window.dispatchEvent(new Event('focus')));
  expect(await start().findByRole('region', { name: 'To begin' })).toBeTruthy();
});

test('where there is no installer, its page says how', async () => {
  const alone = { ...missing('claude_missing'), installs: null };
  const { rust, person } = await open(
    {
      load_state: empty(),
      program_info: programs({
        claude: alone,
        codex: { ...alone, error: { reason: 'codex_missing', detail: '' } } as typeof alone,
      }),
    },
    false,
  );
  await person.click(await start().findByRole('button', { name: 'How to install Codex' }));
  expect(rust.asked('open_link')[0]!.url).toContain('codex');
  expect(start().queryByRole('button', { name: 'Install Claude Code' })).toBeNull();
  expect(start().queryByText(/you accept its terms/)).toBeNull();
});

test('there are three ways to begin until one of them is used', async () => {
  const accounts = [claude()];
  const { rust, person } = await open({ load_state: empty({ accounts }) }, false);
  const way = (name: RegExp) =>
    within(start().getByRole('region', { name: 'To begin' })).getByRole('button', { name });
  await person.click(way(/^Ask something/));
  await person.keyboard('it is undefined');
  const box = start().getByRole<HTMLTextAreaElement>('textbox');
  expect(box.value).toBe('Explain this error to me, and how it is fixed: it is undefined');
  await person.click(way(/^Get rid of something/));
  expect(await screen.findByRole('main', { name: 'Create an agent' })).toBeTruthy();
  await person.click(screen.getByRole('button', { name: 'New chat' }));
  // With no project yet, its folder is chosen first. Then there is something small to ask for
  rust.answer('plugin:dialog|open', 'C:/blog');
  const blog = project({ id: 'blog', name: 'blog', path: 'C:/blog' });
  rust.answer('add_project', () => {
    rust.answer('load_state', state([], { projects: [blog], accounts }));
    return blog;
  });
  await person.click(way(/^Change something/));
  const page = within(await screen.findByRole('main', { name: 'blog' }));
  const small = within(page.getByRole('region', { name: 'To begin with something small' }));
  await person.click(small.getByRole('button', { name: /^Write a README/ }));
  const asked = () => page.getByRole<HTMLTextAreaElement>('textbox').value;
  expect(asked()).toMatch(/^Write a README/);
  // Another one takes its place, and never the place of what the person wrote
  await person.click(small.getByRole('button', { name: /^Find a small mistake/ }));
  expect(asked()).toMatch(/^Find a small mistake/);
  await person.keyboard(' in the cart');
  await person.click(small.getByRole('button', { name: /^Write a README/ }));
  expect(asked()).toMatch(/^Find a small mistake.* in the cart\nWrite a README/);
  // Once something was asked for, they are gone from both
  rust.answer(
    'load_state',
    state([task('running', { project: 'blog' })], { projects: [blog], accounts }),
  );
  await rust.tell('tasks');
  await waitFor(() => expect(page.queryByRole('region', { name: /^To begin/ })).toBeNull());
  await person.click(screen.getByRole('button', { name: 'New chat' }));
  expect(start().queryByRole('region', { name: 'To begin' })).toBeNull();
});
