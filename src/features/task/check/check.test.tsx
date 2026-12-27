import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { CheckRow, TaskChecks } from '@lacrax/lib/api';
import {
  agent,
  checkRow,
  claude,
  codex,
  fileChange,
  limits,
  program,
  programs,
  state,
  task,
} from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { decision, open } from '@lacrax/test/window';

moveClock();

const asked = { when: 'asked', name: 'From start to end', command: 'npm run e2e' } as const;
const style = { name: 'Types and style', command: 'npm run lint' };
const never = checkRow({ is_due: false }, asked);
const list_changes = [fileChange('src/cart.ts', { added: 3, removed: 1 })];

// A task that ended, whose checks came out like this
async function finished(
  rows: CheckRow[],
  change: Partial<TaskChecks> = {},
  answers: Record<string, unknown> = {},
) {
  const own = task('review', {
    files: 1,
    agent: 'mara',
    decision: { summary: 'Done.', changed: 'The dates of the filter stay.' },
  });
  const all = await open({
    load_state: state([own], { agents: [agent()], accounts: [claude(), codex()] }),
    program_info: programs({ codex: program('0.180.0') }),
    list_changes,
    task_checks: { is_set: true, rows, moved: [], ...change },
    ...answers,
  });
  await waitFor(() => expect(all.rust.asked('task_checks').length).toBeGreaterThan(0));
  return all;
}
const line = (name: string) =>
  within(
    within(screen.getByRole('region', { name: 'Checks' }))
      .getAllByRole('listitem')
      .find((x) => x.textContent!.includes(name))!,
  );
const button = (name: string) => decision().getByRole('button', { name });

test('a finished task says in words what changed, and who says it', async () => {
  await finished([]);
  expect(decision().getByText(/The dates of the filter stay\./).textContent).toBe(
    'The dates of the filter stay. Summed up by Mara.',
  );
  expect(decision().getByText(/Everything happened in a copy/)).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Checks' })).toBeNull();
});

test('what the work calls for runs with one button, and the rest one by one', async () => {
  const { rust, person } = await finished([checkRow({}, style), checkRow(), never]);
  await screen.findByText(/It runs code that Mara wrote\./);
  await person.click(button('Check'));
  expect(rust.asked('check_task')).toEqual([
    { task: 'review', commands: ['npm run lint', 'npm test'] },
  ]);
  expect(line('From start to end').getByText('only if you ask for it')).toBeTruthy();
  await person.click(button('Run From start to end'));
  expect(rust.asked('check_task')[1]).toEqual({ task: 'review', commands: ['npm run e2e'] });
  // As it goes on, each one says how it came out, and only the one at work can be stopped
  rust.answer('task_checks', {
    is_set: true,
    rows: [
      checkRow({ state: 'passed', seconds: 72 }, style),
      checkRow({ state: 'running', started_at: Date.now() - 18000 }),
      never,
    ],
    moved: [],
  });
  await rust.tell('checks', 'review');
  await waitFor(() => expect(line('Types and style').getByText('Passed, 1 min 12 s')).toBeTruthy());
  expect(line('Tests').getByText(/^1[89] s$/)).toBeTruthy();
  expect(decision().queryByRole('button', { name: /^(Check|Run)/ })).toBeNull();
  await person.click(line('Tests').getByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_checks')).toEqual([{ task: 'review' }]);
  expect(button('Mark as done').dataset.variant).toBe('decide');
});

test('with one that fails, the first thing is to ask for it to be fixed', async () => {
  const rows = [
    checkRow({ state: 'passed', seconds: 12 }, style),
    checkRow({ state: 'failed', seconds: 38, said: 'Tests 1 failed' }),
  ];
  const output = `${Array.from({ length: 100 }, (_, i) => `line ${i}`).join('\n')}\nTests 1 failed\n`;
  const { rust, person } = await finished(rows, {}, { check_output: output });
  expect(await screen.findByText('It finished, but a check fails')).toBeTruthy();
  expect(line('Tests').getByText('Tests 1 failed')).toBeTruthy();
  await person.click(button('See the output'));
  const whole = await screen.findByRole('region', { name: 'Output of Tests' });
  await waitFor(() => expect(whole.textContent).toContain('line 0'));
  await person.click(button('Hide the output'));
  expect(screen.queryByRole('region', { name: 'Output of Tests' })).toBeNull();
  // Done is still there, but it is not what is offered
  expect(button('Mark as done').dataset.variant).toBe('quiet');
  await person.click(button('Check again'));
  expect(rust.asked('check_task')[0]).toEqual({
    task: 'review',
    commands: ['npm run lint', 'npm test'],
  });
  await person.click(button('Ask it to fix it'));
  await waitFor(() => expect(rust.asked('send_message')).toHaveLength(1));
  const { text } = rust.asked('send_message')[0]!.prompt as { text: string };
  expect(text).toMatch(/^This check fails: npm test\n\n```\nline 41\n/);
  expect(text).toMatch(/Tests 1 failed\n```\n\nFix what causes it, and leave the check/);
});

test('a copy that could not be got ready is not a failure of the work', async () => {
  const once = { when: 'once', name: 'Get the copy ready', command: 'npm ci' } as const;
  const failed = checkRow({ is_due: false, state: 'failed', said: 'ENOTFOUND' }, once);
  await finished([failed, checkRow()]);
  expect(await screen.findByText('the others did not get to begin')).toBeTruthy();
  expect(line('Get the copy ready').getByText('It did not finish')).toBeTruthy();
  expect(decision().getByText('It finished. Do you take it as good?')).toBeTruthy();
  expect(decision().queryByText('Tests')).toBeNull();
  expect(button('Check again')).toBeTruthy();
});

test('once it is ready, nobody has to know that the copy needed it', async () => {
  const once = { when: 'once', name: 'Get the copy ready', command: 'npm ci' } as const;
  await finished([
    checkRow({ is_due: false, state: 'passed' }, once),
    checkRow({ state: 'passed', seconds: 41 }),
  ]);
  expect(await screen.findByText('Passed, 41 s')).toBeTruthy();
  expect(decision().queryByText('Get the copy ready')).toBeNull();
  // All of them passed, and nothing changed: there is nothing left to press
  expect(decision().queryByRole('button', { name: /^Check/ })).toBeNull();
});

test('a green says when the work could have made it green', async () => {
  const passed = { state: 'passed', seconds: 3 } as const;
  const types = { name: 'Types', command: 'npm run types' };
  await finished([
    checkRow({ ...passed, touched: 'package.json' }),
    checkRow({ gone: 'types' }, types),
  ]);
  const reason = 'this task changed what it runs, in package.json';
  expect((await screen.findByText(reason)).className).toContain('amber');
  expect(
    line('Types').getByText(/the script “types” is not in package.json any more/),
  ).toBeTruthy();
  expect(line('Types').getByText('Not run')).toBeTruthy();
});

test('what its agent ran is told as of its agent, and can be run again', async () => {
  const { rust, person } = await finished([checkRow({ state: 'passed', by_agent: true })]);
  expect(await screen.findByText(/Mara ran them, and nothing has changed since\./)).toBeTruthy();
  await person.click(button('Check again'));
  expect(rust.asked('check_task')).toHaveLength(1);
});

test('what a check leaves in the copy is seen before saying that the work is good', async () => {
  const { rust } = await finished([checkRow()]);
  await decision().findByText('src/cart.ts');
  const report = fileChange('coverage/index.html', { added: 90 });
  rust.answer('list_changes', [report, ...list_changes]);
  await rust.tell('checks', 'review');
  expect(await decision().findByText('coverage/index.html')).toBeTruthy();
});

test('files that changed under a check are named, and it does not count', async () => {
  await finished([checkRow()], { moved: ['src/cart.ts'] });
  expect(await screen.findByText(/src\/cart\.ts changed while they ran/)).toBeTruthy();
  expect(button('Check again')).toBeTruthy();
});

test('work that no check looks at says so, and can be checked all the same', async () => {
  const places = { when: 'paths' as const, paths: ['src/pay/'] };
  const { rust, person } = await finished([checkRow({ is_due: false }, places), never]);
  expect(await screen.findByText('Nothing to check.')).toBeTruthy();
  expect(decision().getByText('Only cart.ts changed, and no check looks at it.')).toBeTruthy();
  await person.click(button('Check anyway'));
  expect(rust.asked('check_task')[0]).toEqual({ task: 'review', commands: ['npm test'] });
});

test('one that is for another place says which', async () => {
  const paths = ['src/pay/'];
  const pay = { when: 'paths' as const, paths, name: 'Payments', command: 'pay' };
  await finished([checkRow({ state: 'passed' }), checkRow({ is_due: false }, pay)]);
  expect(await screen.findByText('it did not touch src/pay/')).toBeTruthy();
  expect(button('Run Payments')).toBeTruthy();
});

test('in a project that nobody has said how to check, its AI can propose it', async () => {
  const { rust, person } = await finished([], { is_set: false });
  await person.click(await screen.findByRole('button', { name: 'Let Claude propose it' }));
  expect(rust.asked('propose_checks')).toEqual([
    { project: 'shop', ai: 'claude', model: 'haiku', asked: '', language: 'English' },
  ]);
  // And it is seen where it stays
  const details = await screen.findByRole('complementary', { name: 'Details' });
  expect(within(details).getByText('How it is checked')).toBeTruthy();
});

test('without plan, nobody is offered what cannot be done', async () => {
  const spent = limits.map((l) => ({ ...l, used: 100 }));
  const { person } = await finished(
    [],
    { is_set: false },
    {
      load_state: state([task('review', { files: 1 })], { accounts: [claude({}, spent)] }),
    },
  );
  await person.click(await screen.findByRole('button', { name: 'Write it myself' }));
  const details = within(await screen.findByRole('complementary', { name: 'Details' }));
  const offer = await details.findByRole<HTMLButtonElement>('button', {
    name: 'Let Claude propose it',
  });
  expect(offer.disabled).toBe(true);
  expect(
    details.getByText(/Claude has no plan left\. Back .*you can write it yourself/),
  ).toBeTruthy();
});
