import type { Part, Parts } from '@lacrax/utils/looks';

// What a face has of each part, and how many there are to choose from.
export interface Known {
  parts: Parts;
  many: Parts;
}

// The next one of a part, or the one before, and after the last one the first.
export function stepped({ parts, many }: Known, part: Part, by: number): Parts {
  // Nobody is without hair by choice: that one starts at the first.
  const first = part === 'hair' ? 1 : 0;
  const all = many[part] - first + 1;
  return { ...parts, [part]: first + ((parts[part] - first + by + all) % all) };
}
