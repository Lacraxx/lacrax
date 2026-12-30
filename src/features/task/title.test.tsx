import { screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { fromHeader, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { open } from '@lacrax/test/window';

moveClock();

test('a title is changed by pressing it, and Escape leaves it as it was', async () => {
  const { rust, person } = await open({ load_state: state([task('idle')]) });
  const title = () => screen.getByRole('button', { name: 'A task in idle' });
  await person.click(title());
  const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Title' });
  expect(field().value).toBe('A task in idle');
  await person.clear(field());
  await person.type(field(), 'Another{Escape}');
  expect(rust.asked('rename_task')).toEqual([]);
  expect(document.activeElement).toBe(title());
  await fromHeader(person, 'Change the title');
  await person.clear(field());
  await person.type(field(), 'The cart{Enter}');
  expect(rust.asked('rename_task')).toEqual([{ task: 'idle', title: 'The cart' }]);
});
