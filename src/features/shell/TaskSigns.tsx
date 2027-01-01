import { useApp } from '@lacrax/state/context';
import { Face } from '@lacrax/components/who/Face';
import { Puzzle } from '@lacrax/components/who/Puzzle';
import type { Task } from '@lacrax/lib/api';
import { type Sign, signOf } from '@lacrax/utils/lists';
import styles from './TaskSigns.module.css';

// At the end of its row: the agent that does it, if it is one, and what goes on with it.
export function TaskSigns({ task }: { task: Task }) {
  const app = useApp();
  const agent = app.agent(task.agent);
  const sign = signOf(task);
  // The one in front of the person calls nobody, unless it asks for something.
  const isTold = sign === 'waits' || app.selected?.id !== task.id;
  return (
    <>
      {agent && <Face ai={agent.ai} seed={agent.face} size={16} />}
      {sign && isTold && <SignMark sign={sign} />}
    </>
  );
}

// An answer that nobody has read is not orange: nobody is held up by it.
export function SignMark({ sign }: { sign: Sign }) {
  return (
    <span className={styles.sign} data-sign={sign} aria-hidden>
      {sign === 'works' ? <Puzzle does="work" small /> : <i className={marks[sign]} />}
    </span>
  );
}

const marks = { waits: 'piece', unread: styles.unread };
