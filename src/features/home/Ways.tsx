import { useT } from '@verbaly/react';
import { Folder, MessageCircle, RotateCw } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Ideas, Way, type Write } from '@lacrax/components/page/Ideas';

// The three ways to begin, until one of them is used.
export function Ways({ write }: { write: Write }) {
  const app = useApp();
  const t = useT();
  const error = t`Explain this error to me, and how it is fixed: `;
  const toProject = async () => {
    const place = app.projects[0] ?? (await app.addProject());
    if (place) app.openPlace('project', place.id);
  };
  return (
    <Ideas title={t`To begin`}>
      <Way
        icon={MessageCircle}
        name={t`Ask something`}
        about={t`An error that you do not understand, or how something is done.`}
        onChoose={() => write(error, [error])}
      />
      <Way
        icon={Folder}
        name={t`Change something in a project`}
        about={t`Choose its folder and say what you want.`}
        onChoose={() => void toProject()}
      />
      <Way
        icon={RotateCw}
        name={t`Get rid of something that you repeat`}
        about={t`Tell it once, and you will have an agent that does it.`}
        onChoose={() => app.showView('new-agent')}
      />
    </Ideas>
  );
}
