import { type RefObject, useEffect, useRef } from 'react';
import { isStill } from '@lacrax/utils/beats';
import { classes } from '@lacrax/utils/classes';
import { advance, barsOf, WIDE } from '@lacrax/utils/wave';
import styles from './Wave.module.css';

// 30 times each second it is seen to run. As often as the screen, it took four times more.
const EVERY = 33;

// How loud the person is, the last of it on the right: from afar it says that they are heard.
export function Wave({ loud, isOver }: { loud: RefObject<number[]>; isOver: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const el = canvas.current!;
    const pen = el.getContext('2d');
    if (isOver || !pen) return;
    let [width, height] = [0, 0];
    // Only when its place changes: doing it again each time is most of what it costs.
    const fit = () => {
      const scale = devicePixelRatio;
      ({ clientWidth: width, clientHeight: height } = el);
      [el.width, el.height] = [width * scale, height * scale];
      pen.scale(scale, scale);
      pen.fillStyle = getComputedStyle(el).color;
    };
    const seen = new ResizeObserver(fit);
    seen.observe(el);
    fit();
    let [at, last] = [0, performance.now()];
    const draw = () => {
      const now = performance.now();
      const heard = loud.current.length;
      at = isStill() ? heard : advance(at, heard, now - last);
      last = now;
      pen.clearRect(0, 0, width, height);
      for (const { x, level } of barsOf(loud.current, at, width)) {
        const tall = Math.max(2, level * height);
        pen.globalAlpha = level > 0.05 ? 0.9 : 0.35;
        pen.beginPath();
        pen.roundRect(x, (height - tall) / 2, WIDE, tall, WIDE / 2);
        pen.fill();
      }
    };
    draw();
    const i = setInterval(draw, EVERY);
    return () => {
      clearInterval(i);
      seen.disconnect();
    };
  }, [loud, isOver]);
  return (
    <canvas ref={canvas} className={classes(styles.wave, isOver && styles.over)} aria-hidden />
  );
}
