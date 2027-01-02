import { useT } from '@verbaly/react';
import { ChevronDown } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Popover } from '@lacrax/components/ui/Popover';
import { AiName } from '@lacrax/components/who/AiName';
import { Face } from '@lacrax/components/who/Face';
import { useLeftOut } from '@lacrax/hooks/useLeftOut';
import type { Prompt, Task } from '@lacrax/lib/api';
import { aiOf, offeredAis, wholeName } from '@lacrax/utils/ais';
import { moveFocus } from '@lacrax/utils/focus';
import { choiceIn } from '@lacrax/utils/models';
import { AiLine } from './AiLine';
import { AnotherAccount } from './AnotherAccount';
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
  const name = agent?.name ?? wholeName(own);
  return (
    <Popover
      name={t`Who answers`}
      role="menu"
      side="above"
      start="[aria-checked=true]"
      onKeyDown={(e) => moveFocus(e, '[role=menuitemradio], [role=menuitem]')}
      button={(opens) => (
        <Button variant="quiet" aria-label={t`Who answers: ${name}`} {...opens}>
          <Face ai={own.id} seed={agent?.face} size={18} />
          <span className="truncate">{agent?.name ?? <AiName ai={own} />}</span>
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
                if (ai !== own) onChange({ ...prompt, ...choiceIn(t, ai, task, settings) });
              }}
            />
          ))}
          {offered.length > 1 && (
            <p className={styles.note}>
              {t`You can change halfway. The one that comes reads all that was said.`}
            </p>
          )}
          <AnotherAccount close={close} />
        </>
      )}
    </Popover>
  );
}
