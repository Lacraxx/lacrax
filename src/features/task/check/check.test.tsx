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
import { beside, chat, open, openBeside } from '@lacrax/test/window';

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
  const own = task('idle', {
    files: 1,
    agent: 'mara',
  });
  const all = await open({
    load_state: state([own], { agents: [agent()], accounts: [claude(), codex()] }),
    program_info: programs({ codex: program('0.180.0') }),
    list_changes,
    task_checks: { is_set: true, rows, moved: [], ...change },
    ...answers,
  });
  await openBeside(all.person, 'Changes');
  await waitFor(() => expect(all.rust.asked('task_checks').length).toBeGreaterThan(0));
  return all;
}
// All of them are next to the changes. In the chat, only what somebody has to know
const its = () => within(beside().getByRole('region', { name: 'Checks' }));
const news = () => within(chat().getByRole('region', { name: 'Checks' }));
const line = (name: string, where = its()) =>
  within(where.getAllByRole('listitem').find((x) => x.textContent!.includes(name))!);
const button = (name: string) => beside().getByRole('button', { name });

test('what the work calls for runs with one button, and the rest one by one', async () => {
  const { rust, person } = await finished([checkRow({}, style), checkRow(), never]);
  await screen.findByText(/It runs code that Mara wrote\./);
  await person.click(button('Check'));
  expect(rust.asked('check_task')).toEqual([
    { task: 'idle', commands: ['npm run lint', 'npm test'] },
  ]);
  expect(line('From start to end').getByText('only if you ask for it')).toBeTruthy();
  await person.click(button('Run From start to end'));
  expect(rust.asked('check_task')[1]).toEqual({ task: 'idle', commands: ['npm run e2e'] });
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
  await rust.tell('checks', 'idle');
  await waitFor(() => expect(line('Types and style').getByText('Passed, 1 min 12 s')).toBeTruthy());
  expect(line('Tests').getByText(/^(1[89]|2\d) s$/)).toBeTruthy();
  expect(its().queryByRole('button', { name: /^(Check|Run)/ })).toBeNull();
  // And in the chat it is seen that they are at it
  expect(news().getByText('Checking what it did…')).toBeTruthy();
  expect(news().queryByText('From start to end')).toBeNull();
  await person.click(line('Tests').getByRole('button', { name: 'Stop' }));
  expect(rust.asked('stop_checks')).toEqual([{ task: 'idle' }]);
});

test('with one that fails, the first thing is to ask for it to be fixed', async () => {
  const rows = [
    checkRow({ state: 'passed', seconds: 12 }, style),
    checkRow({ state: 'failed', seconds: 38, said: 'Tests 1 failed' }),
  ];
  const output = `${Array.from({ length: 100 }, (_, i) => `line ${i}`).join('\n')}\nTests 1 failed\n`;
  const { rust, person } = await finished(rows, {}, { check_output: output });
  expect(news().getByText('A check fails')).toBeTruthy();
  expect(line('Tests', news()).getByText('Tests 1 failed')).toBeTruthy();
  // What went well is only next to the changes
  expect(news().queryByText('Types and style')).toBeNull();
  expect(line('Types and style').getByText('Passed, 12 s')).toBeTruthy();
  await person.click(button('See the output'));
  const whole = await screen.findByRole('region', { name: 'Output of Tests' });
  await waitFor(() => expect(whole.textContent).toContain('line 0'));
  await person.click(button('Hide the output'));
  expect(screen.queryByRole('region', { name: 'Output of Tests' })).toBeNull();
  await person.click(button('Check again'));
  expect(rust.asked('check_task')[0]).toEqual({
    task: 'idle',
    commands: ['npm run lint', 'npm test'],
  });
  await person.click(news().getByRole('button', { name: 'Ask it to fix it' }));
  await waitFor(() => expect(rust.asked('send_message')).toHaveLength(1));
  const { text } = rust.asked('send_message')[0]!.prompt as { text: string };
  expect(text).toMatch(/^This check fails: npm test\n\n```\nline 41\n/);
  expect(text).toMatch(/Tests 1 failed\n```\n\nFix what causes it, and leave the check/);
});

test('when they all pass, the chat says nothing of it', async () => {
  await finished([checkRow({ state: 'passed', seconds: 41 })]);
  expect(await screen.findByText('Passed, 41 s')).toBeTruthy();
  expect(chat().queryByRole('region', { name: 'Checks' })).toBeNull();
  // And nothing changed since: there is nothing left to press
  expect(its().queryByRole('button', { name: /^Check/ })).toBeNull();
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

test('what a check leaves in the folder is read again', async () => {
  const { rust } = await finished([checkRow()]);
  await beside().findByRole('region', { name: 'src/cart.ts' });
  const report = fileChange('coverage/index.html', { added: 90 });
  rust.answer('list_changes', [report, ...list_changes]);
  await rust.tell('checks', 'idle');
  expect(await beside().findByRole('region', { name: 'coverage/index.html' })).toBeTruthy();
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
  expect(beside().getByText('Only cart.ts changed, and no check looks at it.')).toBeTruthy();
  await person.click(button('Check anyway'));
  expect(rust.asked('check_task')[0]).toEqual({ task: 'idle', commands: ['npm test'] });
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
      load_state: state([task('idle', { files: 1 })], { accounts: [claude({}, spent)] }),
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
