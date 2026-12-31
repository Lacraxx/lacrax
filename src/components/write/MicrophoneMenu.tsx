import { useT } from '@verbaly/react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { Button } from '@lacrax/components/ui/Button';
import { Choice } from '@lacrax/components/ui/Choice';
import { Popover } from '@lacrax/components/ui/Popover';
import { microphones } from '@lacrax/lib/microphone';
import { moveFocus } from '@lacrax/utils/focus';

// Which one the person speaks to. What they choose counts from the next time they speak.
export function MicrophoneMenu({ onChosen }: { onChosen?: () => void }) {
  const app = useApp();
  const t = useT();
  const [all, setAll] = useState<{ id: string; name: string }[]>([]);
  const name = t`Change microphone`;
  return (
    <Popover
      name={name}
      side="above"
      start="[aria-checked=true]"
      button={(opens) => (
        <Button
          variant="quiet"
          {...opens}
          onClick={() => void microphones().then(setAll, () => setAll([]))}
        >
          {name}
        </Button>
      )}
    >
      {(close) => (
        <div role="menu" aria-label={name} onKeyDown={(e) => moveFocus(e, '[role=menuitemradio]')}>
          {all.map((x) => (
            <Choice
              key={x.id}
              name={x.name}
              isChosen={x.id === app.settings.microphone}
              onChoose={() => {
                close();
                app.updateSettings({ microphone: x.id });
                onChosen?.();
              }}
            />
          ))}
        </div>
      )}
    </Popover>
  );
}
