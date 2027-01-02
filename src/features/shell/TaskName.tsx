import { useT } from '@verbaly/react';
import { useApp } from '@lacrax/state/context';
import { Face } from '@lacrax/components/who/Face';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import { useMedia } from '@lacrax/hooks/useMedia';
import type { Task } from '@lacrax/lib/api';
import { signOf } from '@lacrax/utils/lists';
import { titleOf } from '@lacrax/utils/tasks';
import { Name } from './Name';

// A task or a chat in its row: its title, which says how it goes, and the agent that does it.
export function TaskName({ task, said }: { task: Task; said?: string }) {
  const app = useApp();
  const t = useT();
  const agent = app.agent(task.agent);
  const sign = signOf(task);
  const isHere = app.selected?.id === task.id;
  // The one in front of the person calls nobody, unless it asks for something.
  const told = (sign === 'waits' || !isHere) && sign;
  // With nothing that moves, something still has to say that it works.
  const isStill = useMedia('(prefers-reduced-motion: reduce)');
  return (
    <>
      <Name sign={told} isCalm={!sign && !isHere}>
        {titleOf(t, task)}
      </Name>
      {said && <span className="visually-hidden">{said}</span>}
      {agent && <Face ai={agent.ai} seed={agent.face} size={16} />}
      {told === 'works' && isStill && <Puzzle does="work" small />}
    </>
  );
}
