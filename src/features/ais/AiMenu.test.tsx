import { waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { AiAccount, Settings } from '@lacrax/lib/api';
import { claude, codex, program, programs, state } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { dialog, open as openWindow, side } from '@lacrax/test/window';

moveClock();

const soon = () => Date.now() + 3600000;
const limit = (used: number, resets_at = soon()) => [
  { kind: 'session', scope: '', used, resets_at, days: 0 },
];
const program_info = programs({ codex: program('0.180.0') });
const open = (accounts: AiAccount[], info = program_info) =>
  openWindow({ load_state: state([], { accounts }), program_info: info }, false);
const ais = () => within(side().getByRole('region', { name: 'Your AIs' }));
const shown = () => ais().getByRole('button');
const line = (name: RegExp) => ais().getByRole('menuitemradio', { name });
const words = (of: HTMLElement) => of.querySelector('small')!;

test('however many accounts there are, in the sidebar is the one with which new work starts', async () => {
  const more = [2, 3, 4, 5].map((n) => ({
    ...claude({}, limit(n)),
    ai: `claude-${n}` as const,
    name: `Client ${n}`,
  }));
  await open([{ ...claude({}, limit(62)), name: 'Studio' }, ...more, codex({}, limit(82))]);
  expect(shown().textContent).toBe('Claude Studio62% used');
  expect(ais().getAllByRole('menuitemradio')).toHaveLength(6);
  expect(line(/^Claude ?Studio/).getAttribute('aria-checked')).toBe('true');
  // Near its end it warns, also there
  expect(words(shown()).className).toBe('muted');
  expect(words(line(/^Codex/)).querySelector('.amber')?.textContent).toMatch(/^82% used, renews/);
});

test('choosing another one there is for what is new, and it stays in sight', async () => {
  const accounts = [claude({}, limit(62)), codex({}, limit(8))];
  const { rust, person } = await open(accounts);
  rust.answer('save_settings', ({ settings }: { settings: Settings }) =>
    rust.answer('load_state', state([], { accounts, settings })),
  );
  await person.click(line(/^Codex/));
  expect(rust.asked('save_settings')).toMatchObject([{ settings: { ai: 'codex' } }]);
  await waitFor(() => expect(shown().textContent).toBe('Codex8% used'));
  // From there too one more is added
  await person.click(ais().getByRole('menuitem', { name: 'Add account' }));
  expect(dialog('Add account').getByText('Of which AI?')).toBeTruthy();
});

test.for([
  ['its limit reached', claude({}, limit(100)), /^ClaudeBack /],
  // Nobody knows when it is back: it is not told as a date
  ['no date for it', claude({}, limit(100, 0)), /^ClaudeLimit reached$/],
  ['no session', claude({ signed_in: false }), /^ClaudeSign in$/],
  ['nothing known of its plan', claude({ plan: 'free' }), /^ClaudeFree account$/],
] as const)('with %s, it says so', async ([, account, expected]) => {
  await open([account], programs());
  expect(shown().textContent).toMatch(expected);
});
