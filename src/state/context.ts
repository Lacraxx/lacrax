import { createContext, useContext } from 'react';
import type {
  Ai,
  AiKind,
  Agent,
  AppState,
  Github,
  Pinnable,
  Project,
  Settings,
  Task,
  VoiceInfo,
} from '@lacrax/lib/api';
import type { AiInfo } from '@lacrax/utils/ais';
import type { Problem } from '@lacrax/utils/problems';
import type { ViewName } from '@lacrax/utils/lists';

// What is open next to the chat of a task: what it changed, or the files of its folder.
export type BesideName = 'details' | 'changes' | 'files';
// The parts of the sidebar that fold on their own, and each project in it.
export type SectionName = 'agents' | 'projects' | 'chats' | `project ${string}`;

// Something with a menu of its own, and in which of its places. A chat is a task too.
export interface ItemAt {
  kind: Pinnable;
  id: string;
  // Its row in the sidebar, the header of its page or a row in the page of another.
  spot: 'sidebar' | 'page' | 'list';
}
export interface AskedMenu extends ItemAt {
  // What it opens next to, on the window.
  at: { x: number; y: number; width: number; height: number };
}
export interface OpenMenu extends AskedMenu {
  // Asked for again, it is another one: the one before may be still leaving.
  key: number;
}
export const isSame = (a: ItemAt | null, b: ItemAt) =>
  a?.kind === b.kind && a.id === b.id && a.spot === b.spot;

// What the corner of the window says for a moment.
export interface Told {
  title: string;
  about: string;
}

// The program of GitHub on this PC, asked only when something needs it.
export interface GithubCheck {
  info: Github | null;
  error: Problem | null;
  running: boolean;
  refresh: () => Promise<void>;
}

// Git on this PC. Missing, nothing stops, but nobody can go back.
export interface GitCheck {
  isMissing: boolean;
  // The line that would bring it. Nothing: Lacrax cannot.
  installs: string | null;
  // Since when it is on its way. 0: it is not.
  installing: number;
  // Why it could not be brought.
  error: Problem | null;
  install: () => Promise<void>;
  stop: () => void;
}

// A newer Lacrax. Until it is here nothing is told of it, unless it could not be brought.
export interface Update {
  version: string;
  stage: 'none' | 'ready' | 'retrying' | 'restarting' | Problem;
  retry: () => void;
  // With its task open again. If it cannot go in, it is told once its button is back.
  restart: (onFailed: () => void) => Promise<void>;
}

export interface AppValue extends AppState {
  ais: AiInfo[];
  // Another one of that AI, and its window to sign in. Its name comes with its email.
  addAccount: (kind: AiKind) => Promise<Ai>;
  git: GitCheck;
  github: GithubCheck;
  update: Update;
  // What it takes to speak instead of writing. Nothing until it is known.
  voice: VoiceInfo | null;
  theme: 'dark' | 'light';
  // The sidebar is only its icons: the person chose it, or the window is narrow.
  folded: boolean;
  toggleSidebar: () => void;
  toggleSection: (section: SectionName) => void;
  view: ViewName;
  // Whose page it is, when it is the one of an agent, a project or a task.
  place: string;
  // The task, or the chat, that is open.
  selected: Task | undefined;
  // Nothing: only its chat.
  beside: BesideName | '';
  showView: (view: ViewName) => void;
  // Where a chat or a task begins, with its box ready to write.
  goHome: () => void;
  // The box to ask something there. Again, it is ready to write. Or, with `how`, how it is.
  openPlace: (view: 'agent' | 'project', id: string, how?: boolean) => void;
  // The page was opened to see how it is.
  showsHow: boolean;
  // From anywhere: the task, or the chat, with the whole sheet.
  openTask: (id: string) => void;
  showBeside: (beside: BesideName | '') => void;
  // There is one at most. Closing one that is not there any more leaves the new one.
  menu: OpenMenu | null;
  openMenu: (menu: AskedMenu) => void;
  closeMenu: (menu: OpenMenu) => void;
  // Whose name is being written, and where.
  naming: ItemAt | null;
  setNaming: (item: ItemAt | null) => void;
  project: (id: string) => Project | undefined;
  // Also one that was deleted: its tasks still say who did them.
  agent: (id: string) => Agent | undefined;
  updateSettings: (change: Partial<Settings>) => void;
  // If it fails, shows why and returns false. `told`: that it went well, if nothing else shows it.
  run: (action: () => Promise<unknown>, told?: Told) => Promise<boolean>;
  // Nothing: the person changed their mind, or it could not be added.
  addProject: () => Promise<Project | undefined>;
  openDialog: (dialog: DialogName) => void;
  reload: () => Promise<void>;
}

// "connections" is the settings, open in that section, and "leaving", what quitting asks.
export type DialogName = '' | 'settings' | 'connections' | 'palette' | 'leaving' | 'account';

export const AppContext = createContext<AppValue | null>(null);

export const useApp = () => useContext(AppContext)!;
