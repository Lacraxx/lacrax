import type { Account, Ai, AiKind, Limit, ProgramInfo } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';
import type { Problem } from './problems';

// Everything the window knows of one AI, with one of the accounts of the person.
export interface AiInfo {
  id: Ai;
  // What the person calls that account. Empty while it is the only one of its AI.
  name: string;
  // Its program on this PC. Nothing while it is looked for.
  program: ProgramInfo | null;
  // As it last said it: also of the last time Lacrax was open.
  account: Account | null;
  limits: Limit[];
  // Asking it for its account takes a few seconds.
  checking: boolean;
  // Bringing a newer version of its program takes longer.
  updating: boolean;
  // It has not brought one in a while, and it can.
  isOld: boolean;
  error: Problem | null;
  // Since when its program is being brought. 0: it is not.
  installing: number;
  // Why it could not be, until it is tried again.
  notInstalled: Problem | null;
  // The window where the person signs in is open.
  signing: boolean;
  refresh: () => Promise<void>;
  // Looks for its program again, and says whether it is here.
  find: () => Promise<boolean>;
  update: () => Promise<void>;
  // Brings its program and, without a session, opens the window to sign in.
  install: () => Promise<void>;
  stopInstalling: () => Promise<void>;
  signIn: () => Promise<void>;
}

// Which AI it is, whatever its account.
export const kindOf = (ai: Ai): AiKind => (ai.startsWith('codex') ? 'codex' : 'claude');
// The one that its program opens by itself, and not one that was added in Lacrax.
export const isFirst = ({ id }: Pick<AiInfo, 'id'>) => id === kindOf(id);

const names: Record<AiKind, string> = { claude: 'Claude', codex: 'Codex' };
export const aiName = (ai: Ai) => names[kindOf(ai)];
// The program that does the work, which is what is installed.
const programs: Record<AiKind, string> = { claude: 'Claude Code', codex: 'Codex' };
export const programName = (ai: Ai) => programs[kindOf(ai)];
// Whose page it is where the person signs in.
const companies: Record<AiKind, string> = { claude: 'Anthropic', codex: 'OpenAI' };
export const companyOf = (ai: Ai) => companies[kindOf(ai)];

// What it takes to work with it. The program alone is not enough, and nobody should find out later.
export const needsOf = (t: T, ai: Ai) =>
  ({
    claude: t`With a paid plan of Claude. The free one does not include it.`,
    codex: t`With your account of ChatGPT, also the free one.`,
  })[kindOf(ai)];

// "Claude" or, where it matters which one of them, "Claude, Work".
export const wholeName = ({ id, name }: Pick<AiInfo, 'id' | 'name'>) =>
  name ? `${aiName(id)}, ${name}` : aiName(id);
// The same by its id. One that the person took out of Lacrax has only the name of its AI.
export const nameIn = (ais: AiInfo[], id: Ai) =>
  wholeName(ais.find((ai) => ai.id === id) ?? { id, name: '' });

// Of an account, in letters: it goes next to the name of its AI, in the sidebar and in a button.
export const LONGEST_NAME = 24;

// In days. They bring a version almost every day, and new models only come with one.
export const OLD = 14;

export const isHere = ({ program, account }: AiInfo) => (program ? !program.error : !!account);

const MISSING = ['claude_missing', 'codex_missing'];

// What it still needs to take tasks: its program, that it can be used, or a session.
export type Lack = 'install' | 'program' | 'session';
export function lackOf({
  program,
  account,
}: Pick<AiInfo, 'program' | 'account'>): Lack | undefined {
  if (program?.error) return MISSING.includes(program.error.reason) ? 'install' : 'program';
  return account && !account.signed_in ? 'session' : undefined;
}

// It can take a task right now.
export const canWork = (ai: AiInfo) =>
  isHere(ai) && (ai.account ? ai.account.signed_in : !ai.signing);

// Always one, also when it is not on this PC. For an account that was taken out, the first one.
export const aiOf = (ais: AiInfo[], id: Ai) =>
  ais.find((ai) => ai.id === id) ?? ais.find((ai) => ai.id === kindOf(id)) ?? ais[0]!;

// The same account twice: with the same plan, going from one to the other changes nothing.
export function isTwin(one: AiInfo, other: AiInfo) {
  const [a, b] = [one.account, other.account];
  if (one.id === other.id || kindOf(one.id) !== kindOf(other.id)) return false;
  return (
    !!a?.signed_in &&
    !!b?.signed_in &&
    !!a.email &&
    a.email === b.email &&
    a.organization === b.organization &&
    a.plan === b.plan
  );
}

// Those to choose from. The one that is chosen stays, although it cannot work now.
export const offeredAis = (ais: AiInfo[], own: AiInfo) =>
  ais.filter((ai) => ai === own || canWork(ai));

// Those the person has. With none, the first one says what is missing.
export function ownAis(ais: AiInfo[]) {
  const here = ais.filter((ai) => isHere(ai) || ai.installing);
  return here.length ? here : ais.slice(0, 1);
}
