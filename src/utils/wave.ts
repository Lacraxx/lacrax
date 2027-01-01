// How wide a bar is, and how far one begins from the next.
export const WIDE = 2.5;
export const STEP = 5;
// How often the microphone says how loud it was, in milliseconds: a bar each time.
const EACH = 80;

export interface Bar {
  x: number;
  level: number;
}

// How many bars have come in after that long. It never jumps: what it hears comes by fits.
export const advance = (at: number, heard: number, passed: number) => {
  // Far behind, as after a moment with no time to draw, it hurries.
  const pace = heard - at > 3 ? 2 : 1;
  return Math.min(heard, at + (Math.min(passed, 200) / EACH) * pace);
};

// Those in sight, from the newest one, that comes in from the right.
export function barsOf(loud: number[], at: number, width: number): Bar[] {
  const bars: Bar[] = [];
  for (let i = Math.ceil(at) - 1; ; i--) {
    const x = width - (at - i) * STEP;
    if (x <= -WIDE) return bars;
    bars.push({ x, level: loud[i] ?? 0 });
  }
}
