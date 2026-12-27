import type { DiffLine } from '@lacrax/lib/api';

// What did not change is only seen next to what did.
const AROUND = 3;
// Folding fewer than this takes more room than showing them.
const FEWEST = 4;
// How many come each time that the person asks for more.
export const STEP = 100;

// Some lines in a row, or how many are folded in their place. With none, nobody knows how many.
export type Part =
  | { kind: 'lines'; from: number; lines: DiffLine[] }
  | { kind: 'folded'; from: number; many: number };

// `kept` has the place in `lines` of those that are seen although nothing changed in them.
export function partsOf(lines: DiffLine[], kept: ReadonlySet<number>): Part[] {
  const isSeen = lines.map((line, i) => line.sign === '@' || kept.has(i));
  lines.forEach(({ sign }, i) => {
    if (sign === ' ' || sign === '@') return;
    for (let j = Math.max(0, i - AROUND); j <= Math.min(lines.length - 1, i + AROUND); j++)
      isSeen[j] = true;
  });
  const parts: Part[] = [];
  const show = (from: number, some: DiffLine[]) => {
    const last = parts.at(-1);
    if (last?.kind === 'lines') last.lines.push(...some);
    else parts.push({ kind: 'lines', from, lines: [...some] });
  };
  for (let from = 0; from < lines.length;) {
    let to = from + 1;
    while (to < lines.length && isSeen[to] === isSeen[from] && lines[to]!.sign !== '@') to++;
    // Git brought only what is near each change: what is in between is not here.
    const isCut = lines[from]!.sign === '@';
    if (isCut && from > 0) parts.push({ kind: 'folded', from, many: 0 });
    const start = isCut ? from + 1 : from;
    if (isSeen[from] || to - start < FEWEST) {
      if (to > start) show(start, lines.slice(start, to));
    } else parts.push({ kind: 'folded', from: start, many: to - start });
    from = to;
  }
  return parts;
}

// Those that come when more are asked for: the ones next to what is already being read.
export function nextOf({ from, many }: { from: number; many: number }) {
  // Those of the very top come from below: right after the mark that git begins with.
  const first = from <= 1 ? from + many - Math.min(many, STEP) : from;
  return Array.from({ length: Math.min(many, STEP) }, (_, i) => first + i);
}

// Not all of them, if they are so many that the window would stop. And how many there were.
export function firstOf(parts: Part[], most: number) {
  let left = most;
  const all = parts.reduce((sum, p) => sum + (p.kind === 'lines' ? p.lines.length : 0), 0);
  const first = parts.flatMap((part): Part[] => {
    if (left <= 0) return [];
    if (part.kind === 'folded') return [part];
    const lines = part.lines.slice(0, left);
    left -= lines.length;
    return [{ ...part, lines }];
  });
  return { parts: all > most ? first : parts, all };
}

export type Pair = [before: DiffLine | undefined, now: DiffLine | undefined];

// Before on one side and now on the other. What replaces something goes next to it.
export function pairsOf(lines: DiffLine[]): Pair[] {
  const pairs: Pair[] = [];
  let [gone, come]: DiffLine[][] = [[], []];
  const settle = () => {
    for (let i = 0; i < Math.max(gone!.length, come!.length); i++) pairs.push([gone![i], come![i]]);
    [gone, come] = [[], []];
  };
  for (const line of lines) {
    if (line.sign === '-') {
      // It was already in what replaced another one: this is a change of its own.
      if (come!.length) settle();
      gone!.push(line);
    } else if (line.sign === '+') come!.push(line);
    else {
      settle();
      pairs.push([line, line]);
    }
  }
  settle();
  return pairs;
}

// Where a line went, by what it says: whoever changes the file may be writing above it.
export function placeOf(lines: DiffLine[], line: number, code: string) {
  const same = lines.filter(({ n, text }) => n !== null && text === code).map(({ n }) => n!);
  return same.sort((a, b) => Math.abs(a - line) - Math.abs(b - line))[0];
}
