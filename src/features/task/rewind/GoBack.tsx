import { useT } from '@verbaly/react';
import { Undo2 } from 'lucide-react';
import { Button } from '@lacrax/components/ui/Button';

// Next to a message of the person. Nothing changes until they say so in the dialog it opens.
export function GoBack({ onPress }: { onPress: () => void }) {
  const t = useT();
  const name = t`Go back to before this message`;
  return (
    <Button variant="faint" aria-label={name} tip={name} onClick={onPress}>
      <Undo2 size={15} aria-hidden />
    </Button>
  );
}
