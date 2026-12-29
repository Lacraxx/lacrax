import { fileName } from './format';
import { fold } from './search';

const MOST = 7;

// Where an @ names a file: in "ana@example.com" it does not.
const BEFORE = String.raw`(?<=^|[\s([{"'¿¡])@`;
const NAMING = new RegExp(String.raw`${BEFORE}(\S*)$`, 'u');
const NAMED = new RegExp(String.raw`${BEFORE}(?:"([^"\n]+)"|(\S+))`, 'gu');
// What closes a sentence, and is not of the file.
const CLOSING = /[)\]}.,;:!?'"»”…]+$/u;

// The file that is being named up to there: where its @ is, and what is written of it.
export function namingAt(text: string, end: number) {
  const found = NAMING.exec(text.slice(0, end));
  return found && { from: found.index, words: found[1]! };
}

// With that in their name, or else in their folder. Of those that fit the same, first the changed.
export function filesLike(files: string[], words: string, changed: string[] = []) {
  if (files.includes(words)) return [];
  const said = fold(words).replaceAll('\\', '/');
  const first = new Set(changed);
  const fits = (path: string) => {
    const whole = fold(path);
    const at = fileName(whole).indexOf(said);
    return at === 0 ? 0 : at > 0 ? 1 : whole.includes(said) ? 2 : undefined;
  };
  return files
    .map((path) => ({ path, fit: fits(path), isLater: !first.has(path) }))
    .filter((x): x is typeof x & { fit: number } => x.fit !== undefined)
    .sort((a, b) => a.fit - b.fit || Number(a.isLater) - Number(b.isLater))
    .slice(0, MOST)
    .map(({ path }) => path);
}

// As it is written. With a space in it, only the quotes say where it ends.
export const mentionOf = (path: string) => (/\s/.test(path) ? `@"${path}"` : `@${path}`);

export const mentions = (text: string) => text.search(NAMED) >= 0;

// What was said, cut where it names a file. An @ of anything else is left as it was.
export function namedIn(text: string, isFile: (path: string) => boolean) {
  const parts: { text: string; path?: string }[] = [];
  let done = 0;
  for (const { 1: quoted, 2: word = '', index } of text.matchAll(NAMED)) {
    const path = [quoted ?? word, word.replace(CLOSING, '')].find((x) => x && isFile(x));
    if (!path) continue;
    const end = index + path.length + (quoted ? '@""'.length : 1);
    if (index > done) parts.push({ text: text.slice(done, index) });
    parts.push({ text: text.slice(index, end), path });
    done = end;
  }
  if (done < text.length) parts.push({ text: text.slice(done) });
  return parts;
}
