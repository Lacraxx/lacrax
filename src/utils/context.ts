import type { AiKind, ContextKind, ContextPart, Message } from '@lacrax/lib/api';
import type { T } from '@lacrax/lib/i18n';

// Codex says how much there is, and not what of.
export const TELLS_PARTS: Record<AiKind, boolean> = { claude: true, codex: false };

export const partName = (t: T, kind: ContextKind) =>
  ({ talk: t`What was said`, tools: t`Tools`, rules: t`Instructions` })[kind];

export const KINDS: ContextKind[] = ['talk', 'tools', 'rules'];

// How much of what fits is taken, from 0 to 1. Over it for a moment, it is full.
export const shareOf = (tokens: number, limit: number) => (limit ? Math.min(1, tokens / limit) : 0);

// What fills it now. Its tools and its instructions stay as they were: the rest is what was said.
export function partsNow(used: number, known: ContextPart[]) {
  const rest = known.reduce((sum, x) => (x.kind === 'talk' ? sum : sum + x.tokens), 0);
  if (used <= rest) return known;
  return known.map((x) => (x.kind === 'talk' ? { ...x, tokens: used - rest } : x));
}

const POINTS = [100_000, 200_000, 400_000, 600_000];
// Of the models of today. Told more than it takes, an AI stays at its own.
const MOST = 1_000_000;

// Near where it can be summed up: never over what its model takes, which goes last.
export function pointsOf(most: number) {
  const top = most || MOST;
  return [...POINTS.filter((n) => n < top).slice(-3), top];
}

// Whose AI summed up what came before, or tried to.
export function compactedLine(t: T, who: string, { live, error, unfinished, text }: Message) {
  if (live) return t`${who} is compacting the conversation…`;
  if (unfinished) return t`${who} did not finish compacting the conversation`;
  if (!error) return t`${who} compacted the conversation`;
  // It says it in English, and it is what happens most: in a short one there is nothing to win.
  const why = /messages to compact/i.test(text) ? t`There is still too little to compact.` : text;
  return `${t`${who} could not compact the conversation.`} ${why}`.trim();
}
