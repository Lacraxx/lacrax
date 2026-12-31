import { isStill } from '@lacrax/utils/beats';
import styles from './parting.module.css';

// The box parts in two: its top is the message, and the rest goes on being the box of its chat.
const LASTS = 420;
const LEAVES = 110;
// Where its conversation will put both. What differs is corrected on landing.
const PLACES = { top: 69, bottom: 16, side: 24, widest: 720, share: 0.78, line: 22.4, lines: 8 };

interface Flight {
  over: HTMLElement;
  message: HTMLElement;
  rest: HTMLElement;
  hasArrived: Promise<unknown>;
  // The page where it goes is there, and it is up to it to take this away.
  isExpected: boolean;
}
let flight: Flight | undefined;

const leave = () => {
  flight?.over.remove();
  flight = undefined;
};

function put(parent: HTMLElement, name: string, text = '') {
  const el = document.createElement('div');
  el.className = name;
  el.textContent = text;
  parent.append(el);
  return el;
}

// The same box with nothing written, and only what it has at its foot.
function emptied(panel: HTMLElement) {
  const copy = panel.cloneNode(true) as HTMLElement;
  const drawn = panel.querySelectorAll('canvas');
  // What was painted does not go with a copy.
  copy.querySelectorAll('canvas').forEach((x, i) => {
    x.getContext('2d')?.drawImage(drawn[i]!, 0, 0);
  });
  copy.querySelectorAll('[popover]').forEach((x) => x.remove());
  const field = copy.querySelector('textarea')!;
  const parts = [...field.parentElement!.children];
  parts.slice(0, -1).forEach((x) => x !== field && x.remove());
  Object.assign(field, { value: '', placeholder: '' });
  copy.classList.add(styles.rest!);
  return copy;
}

const box = (left: number, top: number, width: number, height: number) => ({
  left: `${left}px`,
  top: `${top}px`,
  width: `${width}px`,
  height: `${height}px`,
});

// As soon as it is sent. What it gives back undoes it, for when nothing could be made.
export function part(panel: HTMLElement, text: string) {
  const page = panel.closest('main');
  const sheet = page?.parentElement;
  leave();
  if (isStill() || !page || !sheet) return () => {};
  const [from, all] = [panel.getBoundingClientRect(), sheet.getBoundingClientRect()];
  const [left, top] = [from.left - all.left, from.top - all.top];
  const foot = panel.querySelector('textarea')!.parentElement!.lastElementChild!;

  const over = put(sheet, styles.over!);
  over.inert = true;
  over.ariaHidden = 'true';
  over.dataset.parting = '';
  const rest = emptied(panel);
  over.append(rest);
  const message = put(over, styles.message!);
  const written = put(message, styles.written!, text);
  written.style.width = `${from.width - 36}px`;
  const read = put(message, styles.read!, text);
  const widest = Math.min(PLACES.widest, all.width - 2 * PLACES.side);
  read.style.maxWidth = `${widest * PLACES.share - 32}px`;
  const size = read.getBoundingClientRect();
  const wide = Math.ceil(size.width) + 32;
  const tall = Math.min(size.height, PLACES.lines * PLACES.line) + 20;
  read.style.width = `${wide - 32}px`;

  const how: KeyframeAnimationOptions = {
    duration: LASTS,
    easing: 'cubic-bezier(0.32, 0.02, 0.12, 1)',
    fill: 'both',
  };
  const edge = (all.width - widest) / 2;
  const flights = [
    rest.animate(
      [
        { left: `${left}px`, width: `${from.width}px`, bottom: `${all.bottom - from.bottom}px` },
        { left: `${edge}px`, width: `${widest}px`, bottom: `${PLACES.bottom}px` },
      ],
      how,
    ),
    message.animate(
      [
        {
          ...box(left, top, from.width, foot.getBoundingClientRect().top - from.top),
          padding: '13px 18px',
          borderRadius: '12px 12px 0 0',
          background: 'var(--panel)',
          boxShadow: '0 0 0 1px var(--edge)',
        },
        { offset: 0.18, borderRadius: '12px 6px 12px 12px' },
        {
          ...box(edge + widest - wide, PLACES.top, wide, tall),
          padding: '10px 16px',
          borderRadius: '14px 3px 14px 14px',
          background: 'var(--yours)',
          boxShadow: '0 0 0 1px transparent',
        },
      ],
      how,
    ),
  ];
  const turn = { delay: LASTS * 0.12, duration: LASTS * 0.28, fill: 'both' } as const;
  written.animate({ opacity: [1, 0] }, turn);
  read.animate({ opacity: [0, 1] }, turn);
  const gone = page.animate({ opacity: [1, 0] }, { duration: LEAVES, fill: 'forwards' });
  const hasArrived = Promise.allSettled(flights.map((x) => x.finished));
  const own = { over, message, rest, hasArrived, isExpected: false };
  flight = own;
  return () => {
    gone.cancel();
    if (flight === own) leave();
  };
}

// The page that it left is gone. If it was for another one, nothing of it stays over that.
export const leaveBehind = () => queueMicrotask(() => flight?.isExpected || leave());

// The conversation is on its way: nobody sees it come together.
export function receive(page: HTMLElement) {
  if (!flight) return () => {};
  flight.isExpected = true;
  page.style.animation = 'none';
  page.style.opacity = '0';
  return leave;
}

// It is there, with the message in its place or without it: both land on what they were for.
export async function land(page: HTMLElement) {
  const own = flight;
  if (!own) return;
  const sheet = own.over.getBoundingClientRect();
  const correct = (el: HTMLElement, to: Element | null | undefined, isLow: boolean) => {
    if (!to) return;
    const there = to.getBoundingClientRect();
    const goal = isLow ? sheet.bottom - PLACES.bottom : sheet.top + PLACES.top;
    const y = (isLow ? there.bottom : there.top) - goal;
    const inside = Math.min(PLACES.widest, sheet.width - 2 * PLACES.side);
    const x = there.right - (sheet.left + (sheet.width + inside) / 2);
    if (Math.abs(x) + Math.abs(y) < 1) return;
    el.animate({ translate: `${x}px ${y}px` }, { duration: LASTS / 3, fill: 'forwards' });
  };
  correct(own.message, page.querySelector('[data-asked]'), false);
  correct(own.rest, page.querySelector('textarea')?.closest('section'), true);
  await own.hasArrived;
  page.style.opacity = '';
  if (flight !== own) return;
  page.querySelector('header')?.animate({ opacity: [0, 1] }, { duration: 180 });
  await own.over.animate({ opacity: [1, 0] }, { duration: 120 }).finished.catch(() => {});
  if (flight === own) leave();
}
