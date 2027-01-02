import { act, renderHook } from '@testing-library/react';
import { expect, test } from 'vitest';
import type { AskedMenu } from '@lacrax/state/context';
import { useMenu } from './useMenu';

const of = (id: string): AskedMenu => ({
  kind: 'agent',
  id,
  spot: 'page',
  at: { x: 0, y: 0, width: 0, height: 0 },
});

test('a menu asked for as the one before leaves is another one, and opens', () => {
  const { result } = renderHook(useMenu);
  act(() => result.current.openMenu(of('first')));
  const before = result.current.menu!;
  act(() => {
    result.current.closeMenu(before);
    result.current.openMenu(of('second'));
  });
  expect(result.current.menu).toMatchObject({ id: 'second' });
  // With the same key it would be the one that has just closed, which is never shown again
  expect(result.current.menu!.key).not.toBe(before.key);
});
