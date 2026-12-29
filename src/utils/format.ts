import { currentLocale, type T } from '@lacrax/lib/i18n';

export function formatDuration(t: T, ms: number) {
  const min = Math.floor(ms / 60000);
  if (min < 1) return t`now`;
  if (min < 60) return t`${min} min`;
  const h = Math.floor(min / 60);
  const rest = min % 60;
  if (h < 24) return rest ? t`${h} h ${rest} min` : t`${h} h`;
  const days = Math.floor(h / 24);
  return t`${days} d`;
}

// How long something lasts, second by second.
export function formatSeconds(t: T, seconds: number) {
  const [minutes, rest] = [Math.floor(seconds / 60), seconds % 60];
  return minutes ? t`${minutes} min ${rest} s` : t`${rest} s`;
}

// The hour, and the day if it is another one. In short, that day alone.
export function formatMoment(ms: number, isShort = false) {
  const d = new Date(ms);
  const isToday = d.toDateString() === new Date().toDateString();
  return d.toLocaleString(currentLocale(), {
    ...(!isToday && { day: 'numeric', month: 'short' }),
    ...((isToday || !isShort) && { hour: '2-digit', minute: '2-digit' }),
  });
}

export function formatTokens(t: T, n: number) {
  const thousands = Math.round(n / 1000);
  return n >= 1000 ? t`${thousands}k tokens` : t`{${n} | one: # token | other: # tokens}`;
}

// In thousands or, from there on, in millions: how full something is needs no more.
export function formatAmount(t: T, n: number) {
  const [thousands, millions] = [Math.round(n / 1000), Math.round(n / 1_000_000)];
  if (thousands >= 1000) return t`{${millions} | one: # million | other: # million}`;
  return n >= 1000 ? t`${thousands}k` : String(n);
}

// Without its folders, whichever way the system writes them.
export const fileName = (path: string) => path.split(/[\\/]/).pop()!;

// In one line, and cut between two words.
export function shorten(text: string, longest: number) {
  const line = text.replace(/\s+/g, ' ').trim();
  if (line.length <= longest) return line;
  const cut = line.slice(0, longest - 1);
  const space = cut.lastIndexOf(' ');
  // One endless word is cut where it falls
  return `${space > longest / 2 ? cut.slice(0, space) : cut}…`;
}
