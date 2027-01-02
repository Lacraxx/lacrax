import { render } from '@testing-library/react';
import { expect, test } from 'vitest';
import { AppContext, type AppValue } from '@lacrax/state/context';
import { AgentText } from './AgentText';

const text = (words: string, isWriting?: boolean) => (
  <AppContext value={{} as AppValue}>
    <AgentText isWriting={isWriting}>{words}</AgentText>
  </AppContext>
);
const words = (of: HTMLElement) => [...of.querySelectorAll('span')].map((x) => x.textContent);

test('while it writes, only what is new comes in, and what was there stays as it was', () => {
  const { container, rerender } = render(text('Done **already**.\n\nThe suite', true));
  expect(words(container)).toEqual(['The ', 'suite']);
  const first = container.querySelector('span');
  rerender(text('Done **already**.\n\nThe suite is **all** in `npm test now`', true));
  expect(words(container)).toEqual(['The ', 'suite ', 'is ', 'all', ' ', 'in ']);
  expect(container.querySelector('span')).toBe(first);
  expect(container.textContent).toBe('Done already.\nThe suite is all in npm test now');
  // Once it is over there is nothing left of that
  rerender(text('Done **already**.\n\nThe suite is **all** in `npm test now`'));
  expect(words(container)).toEqual([]);
});
