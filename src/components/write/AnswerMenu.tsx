import { useT } from '@verbaly/react';
import { ChevronDown } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Popover } from '@lacrax/components/ui/Popover';
import { Face } from '@lacrax/components/who/Face';
import { useLeftOut } from '@lacrax/hooks/useLeftOut';
import type { Prompt, Task } from '@lacrax/lib/api';
import { aiNames, aiOf, offeredAis } from '@lacrax/utils/ais';
import { moveFocus } from '@lacrax/utils/focus';
import { choiceFor } from '@lacrax/utils/models';
import { AiLine } from './AiLine';
import { Later } from './Usual';
import styles from './AnswerMenu.module.css';

// Who answers from the next message on, in what has already begun: an agent goes on being itself.
export function AnswerMenu({
  task,
  prompt,
  isLater,
  onChange,
}: {
  task: Task;
  prompt: Prompt;
  isLater?: boolean;
  onChange: (prompt: Prompt) => void;
}) {
  const { ais, agent: agentOf, settings } = useApp();
  const t = useT();
  const agent = agentOf(task.agent);
  const own = aiOf(ais, prompt.ai);
  const offered = offeredAis(ais, own);
  const leavesOut = useLeftOut(task.agent);
  const name = agent?.name ?? aiNames[own.id];
  return (
    <Popover
      name={t`Who answers`}
      role="menu"
      side="above"
      start="[aria-checked=true]"
      onKeyDown={(e) => moveFocus(e, '[role=menuitemradio]')}
      button={(opens) => (
        <Button variant="quiet" aria-label={t`Who answers: ${name}`} {...opens}>
          <Face ai={own.id} seed={agent?.face} size={18} />
          <span className="truncate">{name}</span>
          <ChevronDown size={14} aria-hidden />
        </Button>
      )}
    >
      {(close) => (
        <>
          {isLater && <Later />}
          {offered.map((ai) => (
            <AiLine
              key={ai.id}
              ai={ai}
              note={leavesOut(ai.id)?.short}
              isChosen={ai === own}
              onChoose={() => {
                close();
                // Back to the one that it has, as it had it.
                const how = ai.id === task.ai ? task : choiceFor(t, ai, settings);
                const { model, effort } = how;
                if (ai !== own) onChange({ ...prompt, ai: ai.id, model, effort });
              }}
            />
          ))}
          {offered.length > 1 && (
            <p className={styles.note}>
              {t`You can change halfway. The one that comes reads all that was said.`}
            </p>
          )}
        </>
      )}
    </Popover>
  );
}
