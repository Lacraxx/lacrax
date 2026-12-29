import { GLIDES, isStill, keepBeating, SETTLES } from './beats';

export type Does = 'think' | 'work' | 'compact' | 'rest';

// The four places, in the order in which the gap goes round.
const SPOTS = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
] as const;
const DIM = 0.35;
const TOGETHER = 'translate(calc(var(--step) * 0.5), calc(var(--step) * 0.5)) scale(1.25)';

const at = (spot: number, out = 0) => {
  const [x, y] = SPOTS[spot]!.map((n) => n + (n ? out : -out));
  return `translate(calc(var(--step) * ${x}), calc(var(--step) * ${y}))`;
};

// Three pieces and the one that is missing, which only comes at the end.
export function puzzleOf(pieces: HTMLElement[]) {
  const [last, ...moving] = pieces.reverse() as [HTMLElement, ...HTMLElement[]];
  const places = [3, 2, 0];
  const lit = moving.map(() => 1);
  let gap = 1;
  let turn = 0;
  let hasMoved = false;
  let areTogether = false;

  const light = (i: number, to: number) => {
    if (lit[i] === to) return;
    const how = { duration: 260, easing: 'ease-in-out' };
    moving[i]!.animate([{ opacity: lit[i] }, { opacity: to }], how);
    moving[i]!.style.opacity = String((lit[i] = to));
  };
  // They light up in turns.
  const think = () => {
    turn++;
    moving.forEach((_, i) => light(i, i === turn % moving.length ? 1 : DIM));
    return 800;
  };
  // The one behind the gap fills it, and leaves its own place empty.
  const work = () => {
    moving.forEach((_, i) => light(i, 1));
    const from = (gap + 1) % SPOTS.length;
    const i = places.indexOf(from);
    const [before, after] = [{ transform: at(from) }, { transform: at(gap) }];
    moving[i]!.animate([before, after], { duration: 220, easing: SETTLES });
    moving[i]!.style.transform = after.transform;
    [places[i], gap] = [gap, from];
    return 850;
  };
  // All of them to the middle, one over the other, and back.
  const gather = () => {
    areTogether = !areTogether;
    moving.forEach((el, i) => {
      light(i, 1);
      const apart = { transform: at(places[i]!) };
      const both = [apart, { transform: TOGETHER }];
      const [before, after] = areTogether ? both : both.reverse();
      el.animate([before!, after!], { duration: 280, easing: areTogether ? GLIDES : SETTLES });
      el.style.transform = after!.transform;
    });
    return areTogether ? 850 : 700;
  };
  const end = () => {
    moving.forEach((el) => (el.style.opacity = ''));
    lit.fill(1);
    last.style.transform = at(gap);
    // Only who saw it work sees it end.
    if (!hasMoved || isStill()) return;
    const falls = 'cubic-bezier(0.5, 0, 0.6, 1)';
    const frames = [
      { transform: at(gap, 0.5), opacity: 0, easing: falls },
      { transform: at(gap, -0.05), opacity: 1, offset: 0.7 },
      { transform: at(gap), opacity: 1 },
    ];
    last.animate(frames, 500);
  };

  // What it does from now on, and how it is told to stop.
  return (does: Does) => {
    // Each one in its place, before it does anything else.
    if (areTogether && does !== 'compact') gather();
    if (does === 'rest') return void end();
    hasMoved = true;
    return keepBeating({ think, work, compact: gather }[does]);
  };
}
