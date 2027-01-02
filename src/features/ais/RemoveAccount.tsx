import { useT } from '@verbaly/react';
import { Trash2 } from 'lucide-react';
import { useState } from 'react';
import { useApp } from '@lacrax/state/context';
import { ConfirmDialog } from '@lacrax/components/page/ConfirmDialog';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { api } from '@lacrax/lib/api';
import { type AiInfo, wholeName } from '@lacrax/utils/ais';

// Takes out an account that was added here. What was said with it stays.
export function RemoveAccount({ ai }: { ai: AiInfo }) {
  const app = useApp();
  const t = useT();
  const [asks, setAsks] = useState(false);
  const name = wholeName(ai);
  const remove = async () => {
    await app.run(() => api.removeAccount(ai.id));
    setAsks(false);
  };
  return (
    <>
      <IconButton
        name={t`Remove ${name}`}
        tip={t`Remove this account`}
        onClick={() => setAsks(true)}
      >
        <Trash2 size={14} />
      </IconButton>
      {asks && (
        <ConfirmDialog
          name={t`Remove ${name} from Lacrax?`}
          lose={t`Remove`}
          onLose={() => void remove()}
          onClose={() => setAsks(false)}
        >
          <p>{t`Its session is closed on this PC. Your account and your plan stay as they are.`}</p>
          <p className="muted">
            {t`Its chats and tasks stay in Lacrax, and you can go on with them with another AI. What was set to work with it works with your first account from now on.`}
          </p>
        </ConfirmDialog>
      )}
    </>
  );
}
