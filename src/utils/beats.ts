// Short beats with nothing between them: an animation without end is painted also while it rests.

// Out, a bit too far, and back to its place.
const settled = (p: number) => 1 - (1 - p) ** 3 * Math.cos(p * 5.2);
const POINTS = 16;
export const SETTLES = `linear(${Array.from({ length: POINTS + 1 }, (_, i) => settled(i / POINTS).toFixed(3)).join(', ')})`;

// It leaves slowly, and slowly it arrives.
export const GLIDES = 'cubic-bezier(0.4, 0, 0.6, 1)';

// Nobody looks, or nothing should move. The tests have no animations either.
export const isStill = () =>
  document.hidden ||
  !document.body.animate ||
  matchMedia('(prefers-reduced-motion: reduce)').matches;

// As often as it takes to look smooth. At each frame of the screen it would cost three times more.
const TICK = 30;
const BREATH = 2000;
const fading = new Set<HTMLElement>();
let clock = 0;
function fade() {
  const at = (performance.now() % BREATH) / BREATH;
  const shade = isStill() ? '' : (0.7 + 0.3 * Math.cos(at * 2 * Math.PI)).toFixed(3);
  for (const one of fading) one.style.opacity = shade;
  clock = window.setTimeout(fade, shade ? TICK : 1000);
}
// It comes and goes until it is told to stop. One clock moves them all: five cost the same as one.
export function keepFading(one: HTMLElement) {
  fading.add(one);
  if (fading.size === 1) fade();
  return () => {
    fading.delete(one);
    one.style.opacity = '';
    if (!fading.size) clearTimeout(clock);
  };
}

// `beat` says how long until the next one. It goes on until it is told to stop.
export function keepBeating(beat: () => number) {
  let timer = 0;
  const go = () => (timer = window.setTimeout(go, isStill() ? 1000 : beat()));
  // What just began may be over in a moment.
  timer = window.setTimeout(go, 60);
  return () => clearTimeout(timer);
}
