import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';
import { aiInfo } from '@lacrax/test/backend';
import { EffortChoice } from './EffortChoice';

test.for(['claude', 'claude-2'] as const)(
  'the most of Claude is chosen each time, and never for every task, with %s',
  (id) => {
    const choice = (forEveryTask: boolean) => (
      <EffortChoice
        ai={aiInfo({ id })}
        model="opus"
        effort=""
        forEveryTask={forEveryTask}
        onChange={() => {}}
      />
    );
    const steps = () => Number(screen.getByRole('slider').getAttribute('max')) + 1;
    const { rerender } = render(choice(false));
    expect(steps()).toBe(3);
    rerender(choice(true));
    expect(steps()).toBe(2);
  },
);
