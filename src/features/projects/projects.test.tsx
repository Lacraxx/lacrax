import { within } from '@testing-library/react';
import { expect, test } from 'vitest';
import { goTo, open, page } from '@lacrax/test/agents';
import { piece, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';

moveClock();

test('a project opens in its box, and what it brings is read next to it', async () => {
  const rule = piece({
    kind: 'rule',
    name: 'Styles',
    file: '.claude/rules/styles.md',
    when: 'src/**',
  });
  const project_page = {
    pieces: [piece({ file: 'CLAUDE.md', text: 'Use pnpm.' }), rule],
    branch: 'main',
  };
  const project_repos = [{ project: 'shop', repo: 'ana/shop' }];
  const { rust, person } = await open(
    {},
    { project_page, project_repos, create_task: task('queued') },
  );
  await goTo(person, /^shop/);
  const shop = await page('shop');
  expect(await shop.findByText('ana/shop on GitHub')).toBeTruthy();
  expect(await shop.findByText('main')).toBeTruthy();
  expect(shop.queryByRole('complementary')).toBeNull();
  await person.click(shop.getByRole('button', { name: 'Details' }));
  const details = within(shop.getByRole('complementary', { name: 'Details' }));
  await person.click(details.getByRole('button', { name: 'Open the folder' }));
  expect(rust.asked('open_project_folder')).toEqual([{ project: 'shop' }]);
  await person.click(details.getByRole('button', { name: 'Styles' }));
  const styles = within(shop.getByRole('complementary', { name: 'Styles' }));
  await person.click(styles.getByRole('button', { name: 'Edit it by hand' }));
  expect(rust.asked('open_project_file')).toEqual([
    { project: 'shop', file: '.claude/rules/styles.md' },
  ]);
  // Escape goes back one step, and then leaves the keyboard where it was
  await person.keyboard('{Escape}');
  expect(shop.getByRole('complementary', { name: 'Details' })).toBeTruthy();
  await person.keyboard('{Escape}');
  expect(shop.queryByRole('complementary')).toBeNull();
  expect(document.activeElement).toBe(shop.getByRole('button', { name: 'Details' }));
  // What is asked for here is for this project, without saying it
  await person.type(shop.getByRole('textbox'), 'Fix the cart{Enter}');
  expect(rust.asked('create_task')[0]).toMatchObject({ project: 'shop' });
});

test('a project that tells nothing can be asked to write it', async () => {
  const { person } = await open();
  await goTo(person, /^shop/);
  const shop = await page('shop');
  await person.type(shop.getByRole('textbox'), 'Fix the cart');
  await person.click(shop.getByRole('button', { name: 'Details' }));
  await person.click(await shop.findByRole('button', { name: 'Ask for it' }));
  // What was already written stays
  const { value } = shop.getByRole<HTMLTextAreaElement>('textbox');
  expect(value).toMatch(/^Fix the cart\n\n.*AGENTS\.md/);
  expect(shop.queryByRole('complementary')).toBeNull();
});

test('after an update, a page stays open while the agents work', async () => {
  const { rust, person } = await open({ reopen: 'running' });
  await goTo(person, /^shop/);
  await page('shop');
  await rust.tell('tasks');
  expect(await page('shop')).toBeTruthy();
});
