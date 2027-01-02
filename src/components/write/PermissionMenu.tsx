import { useT } from '@verbaly/react';
import { ChevronDown, ShieldCheck, ShieldOff } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Choice } from '@lacrax/components/ui/Choice';
import { Popover } from '@lacrax/components/ui/Popover';
import type { Prompt } from '@lacrax/lib/api';
import { agentOf } from '@lacrax/utils/agents';
import { moveFocus } from '@lacrax/utils/focus';
import { FREE, modeOf, permissionModes } from '@lacrax/utils/tasks';
import { Later, OnlyHere, Usual } from './Usual';
import styles from './PermissionMenu.module.css';

// What it can do without asking, each with what it means.
export function PermissionMenu({
  prompt,
  inChat,
  forAgent,
  isLater,
  side = 'above',
  onChange,
}: {
  prompt: Prompt;
  inChat?: boolean;
  // For all the tasks of the agent from now on.
  forAgent?: boolean;
  isLater?: boolean;
  side?: 'above' | 'below' | 'end';
  onChange: (prompt: Prompt) => void;
}) {
  const app = useApp();
  const t = useT();
  const { id: chosen, name, isFree } = modeOf(t, prompt.permissions);
  const Shield = isFree ? ShieldOff : ShieldCheck;
  const agent = forAgent ? undefined : agentOf(app, prompt);
  return (
    <Popover
      name={t`Permissions`}
      side={side}
      start="[aria-checked=true]"
      button={(opens) => (
        <Button
          variant="quiet"
          className={styles.button}
          aria-label={t`Permissions: ${name}`}
          tip={name}
          {...opens}
        >
          <Shield size={16} className={isFree ? 'amber' : undefined} aria-hidden />
          <span className={styles.wide}>{name}</span>
          <ChevronDown size={14} aria-hidden />
        </Button>
      )}
    >
      {isLater && <Later />}
      {agent && <OnlyHere agent={agent} inChat={inChat} />}
      <div
        role="menu"
        aria-label={t`Permissions`}
        onKeyDown={(e) => moveFocus(e, '[role=menuitemradio]')}
      >
        {permissionModes(t).map(([id, mode, note]) => (
          <Choice
            key={id}
            name={mode}
            mark={agent?.permissions === id && <Usual agent={agent} />}
            note={id === FREE ? <span className="amber">{note}</span> : note}
            isChosen={id === chosen}
            onChoose={() => onChange({ ...prompt, permissions: id })}
          />
        ))}
      </div>
    </Popover>
  );
}
