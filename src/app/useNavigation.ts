import { useCallback, useMemo, useState } from 'react';
import type { BesideName, ItemAt } from '@lacrax/state/context';
import { useBackendEvent } from '@lacrax/hooks/useBackendEvent';
import type { AppState } from '@lacrax/lib/api';
import { hereOf } from '@lacrax/utils/agents';
import type { ViewName } from '@lacrax/utils/lists';

interface Page {
  view: ViewName;
  // The agent, the project or the task that it is about.
  place: string;
  // Opening a task leaves only its chat: what it needs from the person is there.
  beside: BesideName | '';
  showsHow: boolean;
  // Going to a page again leaves its box ready, also when it was already open.
  key: number;
}
const START: Page = { view: 'home', place: '', beside: '', showsHow: false, key: 0 };

// Whether what the page is about is still in Lacrax.
function isThere({ tasks, agents, projects }: AppState, { view, place }: Page) {
  const is = ({ id }: { id: string }) => id === place;
  if (view === 'task') return tasks.some(is);
  if (view === 'agent') return hereOf(agents).some(is);
  return view !== 'project' || projects.some(is);
}

// Where the person is: the page, whose it is, and whose name is being written in it.
export function useNavigation(data?: AppState) {
  const [page, setPage] = useState(START);
  const [naming, setNaming] = useState<ItemAt | null>(null);
  const [isStarted, setStarted] = useState(false);

  const showView = useCallback((view: ViewName, place = '', showsHow = false) => {
    setPage(({ key }) => ({ ...START, view, place, showsHow, key: key + 1 }));
    // Whoever goes somewhere is done with the name they were writing.
    setNaming(null);
  }, []);
  const goHome = useCallback(() => showView('home'), [showView]);
  const openTask = useCallback((id: string) => showView('task', id), [showView]);
  const showBeside = useCallback(
    (beside: BesideName | '') => setPage((now) => ({ ...now, beside })),
    [],
  );
  // A click on a Windows notice.
  useBackendEvent<string>('open-task', openTask);

  if (data && !isStarted) {
    setStarted(true);
    // After an update, the task that was open.
    const before = data.tasks.find((x) => x.id === data.reopen);
    if (before && page.view !== 'task') setPage({ ...page, view: 'task', place: before.id });
  }
  // The person has just deleted it or taken it out, and its page left with it.
  if (data && !isThere(data, page)) goHome();

  const { view, place, beside, showsHow, key } = page;
  const selected = view === 'task' ? data?.tasks.find((x) => x.id === place) : undefined;
  const navigation = useMemo(() => {
    const where = { view, place, selected, beside, showsHow, naming };
    return { ...where, showView, openPlace: showView, goHome, openTask, showBeside, setNaming };
  }, [view, place, selected, beside, showsHow, naming, showView, goHome, openTask, showBeside]);
  return { navigation, pageKey: key };
}
