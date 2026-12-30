import { screen, waitFor, within } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { CheckProposal, KnownCheck, ProjectChecks } from '@lacrax/lib/api';
import { check, failure, projectChecks } from '@lacrax/test/backend';
import { goTo, open } from '@lacrax/test/agents';
import { stopClock } from '@lacrax/test/clock';

const types = check({ name: 'Types', command: 'npm run types' });
const places = check({ when: 'paths', paths: ['src/'] });
const slow = check({ name: 'From start to end', command: 'npm run e2e', when: 'asked' });
const known = (own: KnownCheck['check'], change: Partial<KnownCheck> = {}): KnownCheck => ({
  check: own,
  last: null,
  seconds: 0,
  gone: '',
  ...change,
});
const proposal = (change: Partial<CheckProposal> = {}): CheckProposal => ({
  checks: [types, places, slow],
  note: '',
  has_tests: true,
  asked: '',
  before: [],
  read: ['package.json', '.github/workflows/ci.yml'],
  by: 'claude',
  ...change,
});

async function details(project_checks: ProjectChecks, answers: Record<string, unknown> = {}) {
  const clock = stopClock();
  const all = await open({}, { project_checks, ...answers });
  await goTo(all.person, /^shop/);
  await all.person.click(await screen.findByRole('button', { name: 'Details' }));
  const panel = within(await screen.findByRole('complementary', { name: 'Details' }));
  await panel.findByText('How it is checked');
  const press = async (name: string | RegExp) => {
    clock.pass(800);
    await all.person.click(await panel.findByRole('button', { name }));
  };
  const change = async (next: ProjectChecks) => {
    all.rust.answer('project_checks', next);
    await all.rust.tell('checks', 'shop');
  };
  return { ...all, clock, panel, press, change };
}

test('an AI proposes how a project is checked, and nothing runs until the person applies it', async () => {
  const { rust, clock, panel, press, change } = await details(projectChecks());
  expect(await panel.findByText(/It runs nothing\.$/)).toBeTruthy();
  await press('Let Claude propose it');
  expect(rust.asked('propose_checks')[0]).toMatchObject({ project: 'shop', model: 'haiku' });
  const looking = {
    by: 'claude',
    asked: '',
    asked_at: Date.now(),
    read: ['package.json'],
  } as const;
  await change(projectChecks({ looking: { ...looking, read: [...looking.read] } }));
  expect(await panel.findByText('Claude is looking at the project…')).toBeTruthy();
  expect(
    within(panel.getByRole('list', { name: 'What it was shown' })).getByText('package.json'),
  ).toBeTruthy();
  await press('Stop');
  expect(rust.asked('stop_proposing')).toHaveLength(1);
  await change(projectChecks({ proposal: proposal() }));
  const offer = within(
    await panel.findByRole('group', { name: 'This is how I would check this project' }),
  );
  expect(offer.getByText('npm run e2e')).toBeTruthy();
  expect(offer.getByText(/with what it saw in package\.json, ci\.yml/)).toBeTruthy();
  // By hand too, and what is applied is what is on screen
  const menu = within(offer.getByRole('menu', { name: 'When Tests runs' }));
  await press('When Tests runs: If src/ changes');
  clock.pass(800);
  menu.getByRole('menuitemradio', { name: /^Always/ }).click();
  await press('Apply');
  expect(rust.asked('save_checks')).toEqual([
    { project: 'shop', checks: [types, { ...places, when: 'always' }, slow] },
  ]);
});

test('a click that was for what led to the proposal does not apply it', async () => {
  const { rust, clock, panel, person } = await details(projectChecks({ proposal: proposal() }));
  const apply = await panel.findByRole('button', { name: 'Apply' });
  await person.click(apply);
  expect(rust.asked('save_checks')).toHaveLength(0);
  clock.pass(800);
  await person.click(apply);
  expect(rust.asked('save_checks')).toHaveLength(1);
});

test('what the person asks to change is all that they have to look at', async () => {
  const before = [types, places, slow];
  const { rust, panel, person, press, change } = await details(
    projectChecks({ proposal: proposal() }),
  );
  await person.type(
    await panel.findByRole('textbox', { name: 'Ask for a change' }),
    'Never the slow one{Enter}',
  );
  expect(rust.asked('propose_checks')[0]).toMatchObject({ asked: 'Never the slow one' });
  await change(
    projectChecks({
      proposal: proposal({ checks: [types, places], before, asked: 'Never the slow one' }),
    }),
  );
  const offer = within(
    await panel.findByRole('group', { name: 'With what you asked, one changes' }),
  );
  expect(offer.getByText('It goes away.')).toBeTruthy();
  const same = offer.getByRole('button', { name: 'The other 2 stay the same' });
  expect(offer.getByText('npm run types').closest('[hidden]')).toBeTruthy();
  await person.click(same);
  expect(offer.getByText('npm run types').closest('[hidden]')).toBeNull();
  await press('Apply');
  expect(rust.asked('save_checks')).toEqual([{ project: 'shop', checks: [types, places] }]);
});

test('a proposal can be thrown away, and what there was stays', async () => {
  const list = [known(places)];
  const { rust, panel, press, change } = await details(
    projectChecks({ list, proposal: proposal() }),
  );
  await press('Discard');
  expect(rust.asked('discard_checks')).toEqual([{ project: 'shop' }]);
  await change(projectChecks({ list }));
  expect(await panel.findByText('It has not run yet.')).toBeTruthy();
});

test('of two checks with the same name, the one that goes away is told', async () => {
  const other = { ...slow, name: places.name };
  const { panel } = await details(
    projectChecks({
      proposal: proposal({
        checks: [places],
        before: [places, other],
        asked: 'Only the fast ones',
      }),
    }),
  );
  const offer = within(
    await panel.findByRole('group', { name: 'With what you asked, one changes' }),
  );
  expect(offer.getByText('npm run e2e')).toBeTruthy();
  expect(offer.getByText('It goes away.')).toBeTruthy();
});

test('a project with no tests says so, and the first ones can be asked for', async () => {
  const note = 'Only that the types fit.';
  const { panel, press } = await details(
    projectChecks({ proposal: proposal({ checks: [], has_tests: false, note }) }),
  );
  expect(await panel.findByRole('group', { name: 'This project has no tests' })).toBeTruthy();
  expect(panel.getByText(note)).toBeTruthy();
  expect(panel.queryByRole('button', { name: 'Apply' })).toBeNull();
  await press('Ask for the first tests');
  expect(screen.getByRole<HTMLTextAreaElement>('textbox').value).toMatch(/^Write the first tests/);
});

test('what is applied says how it went, and runs by itself only if the person wants it', async () => {
  const list = [
    known(types, { last: 'passed' }),
    known(places, { last: 'passed', seconds: 41 }),
    known(slow, { last: 'failed' }),
  ];
  const { rust, panel, person, press } = await details(projectChecks({ list }));
  expect(await panel.findByText('The last time it passed, in 41 s.')).toBeTruthy();
  expect(panel.getByText('The last time it failed.')).toBeTruthy();
  const alone = panel.getByRole<HTMLInputElement>('switch', { name: /^Check by itself/ });
  expect(alone.checked).toBe(false);
  await person.click(alone);
  expect(rust.asked('check_alone')).toEqual([{ project: 'shop', on: true }]);
  panel.getByRole('menu', { name: 'When From start to end runs' });
  within(panel.getByRole('menu', { name: 'When From start to end runs' }))
    .getByRole('menuitemradio', { name: /^Always/ })
    .click();
  await waitFor(() =>
    expect(rust.asked('save_checks')).toEqual([
      { project: 'shop', checks: [types, places, { ...slow, when: 'always' }] },
    ]),
  );
  await press('Change');
  await person.type(panel.getByRole('textbox', { name: 'Ask for a change' }), 'Faster{Enter}');
  expect(rust.asked('propose_checks')[0]).toMatchObject({ asked: 'Faster' });
});

test('a script that is gone stops its check, and its AI can look at it', async () => {
  const types = check({ name: 'Types', command: 'npm run types' });
  const { rust, panel, press } = await details(
    projectChecks({ list: [known(types, { gone: 'types', last: 'passed' })] }),
  );
  expect(
    await panel.findByText('The script “types” is not in package.json any more.'),
  ).toBeTruthy();
  expect(panel.getByText('Types does not run until you look at it.')).toBeTruthy();
  await press('Let Claude look at it');
  const { asked } = rust.asked('propose_checks')[0]!;
  expect(asked).toMatch(/^The script “types” is not in package\.json any more\. Look for/);
});

test('the person can write them, with no AI', async () => {
  const { rust, panel, person, press } = await details(projectChecks());
  await press('Write it myself');
  const save = panel.getByRole<HTMLButtonElement>('button', { name: 'Save' });
  expect(save.disabled).toBe(true);
  const first = within(panel.getByRole('group', { name: 'Check 1' }));
  await person.type(first.getByRole('textbox', { name: 'Command' }), 'npm test');
  await person.selectOptions(first.getByRole('combobox', { name: 'When' }), 'paths');
  await person.type(
    first.getByRole('textbox', { name: 'Folders or files, with commas' }),
    'src/, package.json, ',
  );
  await press('Add another');
  rust.answer('save_checks', failure('check_not_plain', 'Tests'));
  await person.click(save);
  expect(
    await screen.findByText(/The command of Tests has something that cannot be read/),
  ).toBeTruthy();
  // What was written is still there, and one with no command is not one
  rust.answer('save_checks', null);
  await waitFor(() => expect(save.disabled).toBe(false));
  await person.click(save);
  const saved = {
    name: '',
    command: 'npm test',
    when: 'paths',
    paths: ['src/', 'package.json'],
    why: '',
  };
  expect(rust.asked('save_checks').at(-1)).toEqual({ project: 'shop', checks: [saved] });
  await waitFor(() => expect(panel.queryByRole('button', { name: 'Save' })).toBeNull());
});

test('a proposal that did not come says why, and can be asked for again', async () => {
  const { panel } = await details(
    projectChecks({ problem: { reason: 'checks_unclear', detail: '' } }),
  );
  expect((await panel.findByRole('alert')).textContent).toMatch(/could not be understood/);
  expect(panel.getByRole('button', { name: 'Let Claude propose it' })).toBeTruthy();
});
