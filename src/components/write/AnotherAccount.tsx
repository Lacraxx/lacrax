import { useT } from '@verbaly/react';
import { Plus } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Option } from '@lacrax/components/ui/Option';
import { canWork } from '@lacrax/utils/ais';

// For whoever has more than one plan. Only once one of them works: until then it is in the way.
export function AnotherAccount({ close }: { close: () => void }) {
  const app = useApp();
  const t = useT();
  if (!app.ais.some(canWork)) return null;
  return (
    <Option
      role="menuitem"
      onClick={() => {
        close();
        app.openDialog('account');
      }}
    >
      <Plus size={16} aria-hidden />
      {t`Add account`}
    </Option>
  );
}
