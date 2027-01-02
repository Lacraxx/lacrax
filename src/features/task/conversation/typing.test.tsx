import { expect, test, vi } from 'vitest';
import { message, state, task } from '@lacrax/test/backend';
import { moveClock } from '@lacrax/test/clock';
import { box, inMain, open } from '@lacrax/test/window';
import { turnsOf } from '@lacrax/utils/turns';

moveClock();
vi.mock('@lacrax/utils/turns', async (original) => {
  const all = await original<typeof import('@lacrax/utils/turns')>();
  return { ...all, turnsOf: vi.fn(all.turnsOf) };
});

test('what is written in the box does not paint again all that was said', async () => {
  const said = [
    message({ kind: 'user', text: 'How is it?' }),
    message({ kind: 'text', text: 'It is well' }),
  ];
  const { rust, person } = await open({
    load_state: state([task('idle', { id: 'talk' })]),
    conversation: said,
  });
  expect(await inMain().findByText('It is well')).toBeTruthy();
  // By then, all that comes with the page has come
  await person.type(box(), 'And now ');
  vi.mocked(turnsOf).mockClear();
  await person.type(box(), 'a long question');
  expect(box().value).toBe('And now a long question');
  expect(turnsOf).not.toHaveBeenCalled();
  rust.answer('conversation', [...said, message({ kind: 'user', text: 'More' })]);
  await rust.tell('conversation', 'talk');
  expect(await inMain().findByText('More')).toBeTruthy();
});
