import { useT } from '@verbaly/react';
import { Folder, PanelRight } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { useOwnTask } from '@lacrax/state/useNewTask';
import { Ideas, Phrases, type Write } from '@lacrax/components/page/Ideas';
import { ItemDots } from '@lacrax/components/page/ItemDots';
import { SheetHeader } from '@lacrax/components/page/SheetHeader';
import { StartBox, useStart } from '@lacrax/components/write/StartBox';
import { TaskList } from '@lacrax/components/page/TaskList';
import { useAside } from '@lacrax/components/page/useAside';
import { Button } from '@lacrax/components/ui/Button';
import { useLoad } from '@lacrax/hooks/useLoad';
import { api, type Project } from '@lacrax/lib/api';
import { listOf } from '@lacrax/utils/lists';
import { emptyPrompt, joinPrompts } from '@lacrax/utils/tasks';
import { ProjectDetails } from './ProjectDetails';
import styles from './ProjectView.module.css';

// A project begins in its box, with all its tasks under it. What it is made of is one step away.
export function ProjectView({ project }: { project: Project }) {
  const app = useApp();
  const t = useT();
  const { id, name } = project;
  const start = useStart(`start project ${id}`, useOwnTask({ project: id }));
  const page = useLoad(id, () => api.projectPage(id), 'project');
  const { data: repos, error: noRepos } = useLoad('repos', api.projectRepos, 'every');
  const repo = repos?.find((r) => r.project === id)?.repo;
  const { isOpen, setOpen, button, close } = useAside(app.showsHow);
  const branch = page.data?.branch;
  const tasks = listOf(app.tasks.filter((task) => task.project === id));
  const about = [
    branch && t`Branch ${branch}`,
    repo ? t`${repo} on GitHub` : repo === '' && t`only on this PC`,
  ];
  return (
    <main className={styles.project} aria-label={name}>
      <SheetHeader
        picture={
          <span className={styles.tile} aria-hidden>
            <Folder size={16} />
          </span>
        }
        name={name}
        item={{ kind: 'project', id, spot: 'page' }}
        about={about.filter(Boolean).join(', ') || project.path}
      >
        <Button ref={button} aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          <PanelRight size={16} aria-hidden />
          {t`Details`}
        </Button>
        <ItemDots item={{ kind: 'project', id, spot: 'page' }} name={t`More about this project`} />
      </SheetHeader>
      <div className={styles.sheet}>
        <StartBox
          start={start}
          title={t`What do we do in ${name}?`}
          placeholder={t`Ask something, or ask for some work`}
          ideas={tasks.length ? undefined : SomethingSmall}
        >
          <TaskList title={t`Tasks`} tasks={tasks} />
        </StartBox>
        {isOpen && (
          <ProjectDetails
            project={project}
            page={page}
            repo={noRepos ? undefined : repo}
            onAsk={(text) => {
              const { draft, write } = start;
              // After what was already written: it is not in the way of anything.
              const asked = { ...emptyPrompt(draft.prompt), text };
              write({ project: id, prompt: joinPrompts(draft.prompt, asked) });
              setOpen(false);
            }}
            onClose={close}
          />
        )}
      </div>
    </main>
  );
}

// Easy to look at once it is done, for whoever does not know yet how it works.
function SomethingSmall({ write }: { write: Write }) {
  const t = useT();
  const all = [
    t`Explain to me how this project is made, and where to begin`,
    t`Find a small mistake, fix it, and tell me how to check it`,
    t`Write a README that says what it is and how it is used`,
  ];
  return (
    <Ideas title={t`To begin with something small`}>
      <Phrases all={all} write={write} />
    </Ideas>
  );
}
