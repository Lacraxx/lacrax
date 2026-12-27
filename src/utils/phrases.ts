// A phrase at the end of what the person writes: added, found and taken out as they would do it.

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

export const hasPhrase = (text: string, phrase: string) =>
  text.toLowerCase().includes(phrase.toLowerCase());

export function withPhrase(text: string, phrase: string) {
  const before = text.replace(/[\s.,;:]+$/, '');
  return before ? `${before}, ${phrase}` : capital(phrase);
}

export function withoutPhrase(text: string, phrase: string) {
  const at = text.toLowerCase().indexOf(phrase.toLowerCase());
  if (at < 0) return text;
  const [before, after] = [text.slice(0, at), text.slice(at + phrase.length)];
  // With nothing before it, what comes next begins the sentence.
  if (!before.trim()) return capital(after.replace(/^[\s,]+/, ''));
  return before.replace(/,?\s*$/, '') + after;
}
