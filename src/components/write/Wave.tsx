import { type RefObject, useEffect, useRef } from 'react';
import styles from './Wave.module.css';

const STEP = 6;
const WIDE = 2.5;
// As often as the microphone says something.
const EVERY = 80;

// How loud the person is, the last of it on the right: from afar it says that they are heard.
export function Wave({ loud }: { loud: RefObject<number[]> }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const draw = () => {
      const [el, pen] = [canvas.current!, canvas.current!.getContext('2d')];
      const { clientWidth: width, clientHeight: height } = el;
      if (!pen || !width) return;
      const scale = devicePixelRatio;
      el.width = width * scale;
      el.height = height * scale;
      pen.scale(scale, scale);
      pen.fillStyle = getComputedStyle(el).color;
      const many = Math.floor(width / STEP);
      for (let i = 0; i < many; i++) {
        const level = loud.current[loud.current.length - many + i] ?? 0;
        const tall = Math.max(2, level * height);
        pen.globalAlpha = level > 0.05 ? 0.9 : 0.35;
        pen.beginPath();
        pen.roundRect(i * STEP + 2, (height - tall) / 2, WIDE, tall, WIDE / 2);
        pen.fill();
      }
    };
    draw();
    const i = setInterval(draw, EVERY);
    return () => clearInterval(i);
  }, [loud]);
  return <canvas ref={canvas} className={styles.wave} aria-hidden />;
}
