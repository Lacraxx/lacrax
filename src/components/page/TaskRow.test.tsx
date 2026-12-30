import { screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { state, task } from '@lacrax/test/backend';
import { box, open } from '@lacrax/test/window';

test('writing in the box over a long list does not paint its rows again', async () => {
  let paints = 0;
  // Read each time its row is painted, and by nothing else that writing moves
  const counted = Object.defineProperty(task('idle'), 'is_named', {
    enumerable: true,
    get: () => {
      paints++;
      return true;
    },
  });
  const { person } = await open({ load_state: () => state([counted]) }, false);
  await person.click(screen.getByRole('button', { name: /^shop/ }));
  const before = paints;
  expect(before).toBeGreaterThan(0);
  await person.type(box(), 'five!');
  expect(paints).toBe(before);
});
