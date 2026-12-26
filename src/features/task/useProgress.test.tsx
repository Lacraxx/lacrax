import { expect, test } from 'vitest';
import { state, task } from '@lacrax/test/backend';
import { stopClock } from '@lacrax/test/clock';
import { open } from '@lacrax/test/window';

test('while it works, what was said is read each time, and what changed only now and then', async () => {
  const clock = stopClock();
  const { rust } = await open({ load_state: state([task('running')]) });
  const reads = () => ['conversation', 'list_changes'].map((name) => rust.asked(name).length);
  await rust.tell('conversation', 'running');
  const [said, changed] = reads() as [number, number];
  await rust.tell('conversation', 'running');
  await rust.tell('conversation', 'another');
  expect(reads()).toEqual([said + 1, changed]);
  clock.pass(2001);
  await rust.tell('conversation', 'running');
  expect(reads()).toEqual([said + 2, changed + 1]);
});
