import { useEffect, useRef, useState } from 'react';
import type { Ai } from '@lacrax/lib/api';
import { drawFace, knownFace } from '@lacrax/lib/faces';
import { keepBeating } from '@lacrax/utils/beats';
import { classes } from '@lacrax/utils/classes';
import { AiOrb } from './AiOrb';
import styles from './Face.module.css';

// It bends, jumps, lands and settles. Its shadow is smaller the higher it is.
const HOP: Keyframe[] = [
  { transform: 'none', easing: 'ease-out' },
  { offset: 0.13, transform: 'scale(1.09, 0.87)', easing: 'cubic-bezier(0.2, 0.7, 0.4, 1)' },
  {
    offset: 0.48,
    transform: 'translateY(-7px) scale(0.96, 1.05)',
    easing: 'cubic-bezier(0.6, 0, 0.8, 0.3)',
  },
  { offset: 0.81, transform: 'scale(1.07, 0.9)', easing: 'ease-out' },
  { offset: 0.92, transform: 'scale(0.99, 1.02)' },
  { transform: 'none' },
];
const SHADE: Keyframe[] = [
  { opacity: 0.6, transform: 'none' },
  { offset: 0.48, opacity: 0.2, transform: 'scaleX(0.6)' },
  { offset: 0.81, opacity: 0.6, transform: 'none' },
  { opacity: 0.6, transform: 'none' },
];
function hop(face: HTMLElement) {
  const [portrait, shade] = face.children;
  portrait?.animate(HOP, 700);
  shade?.animate(SHADE, 700);
  return 1500;
}

// Who it is, by its shape: a square face, an agent, and a round sphere, an AI on its own.
export function Face({
  ai,
  seed,
  size = 32,
  works,
  thinks,
  waits,
}: {
  ai: Ai;
  // What the face of an agent is drawn from.
  seed?: string;
  size?: number;
  works?: boolean;
  // An agent that is at it right now, where the person is waiting for it: it hops.
  thinks?: boolean;
  // With a piece, it waits for the person.
  waits?: boolean;
}) {
  const place = useRef<HTMLSpanElement>(null);
  const hops = !!seed && !!thinks;
  useEffect(() => (hops ? keepBeating(() => hop(place.current!)) : undefined), [hops]);
  return (
    <span ref={place} className={styles.face} style={{ width: size, height: size }} aria-hidden>
      {seed ? (
        <Portrait key={seed} seed={seed} />
      ) : (
        <AiOrb ai={ai} state={works ? 'working' : 'rest'} size={size} />
      )}
      {hops && <i className={styles.shade} />}
      {waits && <i className={classes('piece', styles.corner)} />}
    </span>
  );
}

function Portrait({ seed }: { seed: string }) {
  const [known] = useState(() => knownFace(seed));
  const [face, setFace] = useState(known);
  useEffect(() => {
    let isHere = true;
    void drawFace(seed).then((drawn) => isHere && setFace(drawn));
    return () => {
      isHere = false;
    };
  }, [seed]);
  // Its place is there from the start: nothing moves when it comes.
  return face ? (
    <img className={classes(styles.portrait, !known && 'appears')} src={face} alt="" />
  ) : (
    <i className={styles.portrait} />
  );
}
