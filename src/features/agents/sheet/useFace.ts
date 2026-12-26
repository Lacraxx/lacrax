import { useEffect, useState } from 'react';
import { partsOf } from '@lacrax/lib/faces';
import { type Part, readFace, writeFace } from '@lacrax/utils/looks';
import { type Known, stepped } from './parts';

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
