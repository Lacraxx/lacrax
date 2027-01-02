import { useT } from '@verbaly/react';
import { Plus } from 'lucide-react';
import { useRef } from 'react';
import { useApp } from '@lacrax/state/context';
import { Face } from '@lacrax/components/who/Face';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { AgentInvite } from '@lacrax/features/agents/create/AgentInvite';
import type { Agent } from '@lacrax/lib/api';
import { agentName, hereOf, invitesToAgents } from '@lacrax/utils/agents';
import { pinnedFirst } from '@lacrax/utils/lists';
import { needsYou } from '@lacrax/utils/tasks';
import { Name } from './Name';
import { Row } from './Row';
import { Section } from './Section';

// Whoever works for the person, and who of them waits or is at work.
export function AgentSection() {
  const app = useApp();
  const t = useT();
  const agents = pinnedFirst(hereOf(app.agents));
  const waits = (agent: Agent) =>
    agent.is_waiting || app.tasks.some((task) => task.agent === agent.id && needsYou(task));
  const works = (agent: Agent) =>
    !!agent.builder ||
    app.tasks.some((task) => task.agent === agent.id && task.status === 'running');
  // What is not in any task: it is being built, or how it would change waits for a yes.
  const signOf = (agent: Agent) =>
    agent.is_waiting ? 'waits' : agent.builder ? 'works' : undefined;
  const isInvited = invitesToAgents(app);
  const add = useRef<HTMLButtonElement>(null);
  return (
    <Section
      id="agents"
      name={t`Agents`}
      waits={agents.some((agent) => agent.is_waiting)}
      none={!agents.length && !isInvited && t`No agents yet.`}
      action={
        <IconButton ref={add} name={t`Create an agent`} onClick={() => app.showView('new-agent')}>
          <Plus size={16} />
        </IconButton>
      }
    >
      {agents.map((agent) => {
        const name = agentName(t, agent);
        const [isWaiting, isWorking] = [waits(agent), works(agent)];
        // With only its face in sight, it is what says it.
        const isMarked = app.folded && isWaiting;
        const how = isWaiting ? t`Needs you` : isWorking ? t`Working` : '';
        return (
          <Row
            key={agent.id}
            kind="agent"
            id={agent.id}
            name={name}
            isPinned={agent.is_pinned}
            tip={[name, agent.job, how].filter(Boolean).join('\n')}
            aria-current={app.view === 'agent' && app.place === agent.id}
            onClick={() => app.openPlace('agent', agent.id)}
          >
            <Face ai={agent.ai} seed={agent.face} size={22} waits={isMarked} />
            <Name sign={signOf(agent)} className="label">
              {name} <span className="muted">{agent.job}</span>
            </Name>
            {how && <span className="visually-hidden">{how}</span>}
          </Row>
        );
      })}
      {isInvited && <AgentInvite onClose={() => add.current?.focus()} />}
    </Section>
  );
}
