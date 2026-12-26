import { useEffect, useState } from 'react';
import { partsOf } from '@lacrax/lib/faces';
import { type Part, type Parts, readFace, writeFace } from '@lacrax/utils/looks';

type Known = Awaited<ReturnType<typeof partsOf>>;

// The next one of a part, or the one before, and after the last one the first.
export function stepped({ parts, many }: Known, part: Part, by: number): Parts {
  // Nobody is without hair by choice: that one starts at the first.
  const first = part === 'hair' ? 1 : 0;
  const all = many[part] - first + 1;
  return { ...parts, [part]: first + ((parts[part] - first + by + all) % all) };
}

// The face that is being chosen, and what it has of each part once it is known.
export function useFace(before: string) {
  const [face, setFace] = useState(before);
  const [known, setKnown] = useState<Known>();
  useEffect(() => {
    let isHere = true;
    void partsOf(face).then((parts) => isHere && setKnown(parts));
    return () => {
      isHere = false;
    };
  }, [face]);
  const step = (part: Part, by: number) => {
    if (known) setFace(writeFace(readFace(face).seed, stepped(known, part, by)));
  };
  return { face, setFace, known, step };
}
