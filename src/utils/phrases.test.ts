import { expect, test } from 'vitest';
import { hasPhrase, withoutPhrase, withPhrase } from './phrases';

const [ONE, TWO] = ['without installing kv', 'without a migration'];

test('a phrase goes at the end of what was written, and leaves it as it was', () => {
  const both = withPhrase(withPhrase('Another day too', ONE), TWO);
  expect(both).toBe('Another day too, without installing kv, without a migration');
  expect(withoutPhrase(both, ONE)).toBe('Another day too, without a migration');
  expect(withoutPhrase(both, TWO)).toBe('Another day too, without installing kv');
  expect(withPhrase('Another day too.\n', ONE)).toBe('Another day too, without installing kv');
});

test('with nothing written, it begins the sentence', () => {
  const both = withPhrase(withPhrase(' ', ONE), TWO);
  expect(both).toBe('Without installing kv, without a migration');
  expect(hasPhrase(both, ONE)).toBe(true);
  expect(withoutPhrase(both, ONE)).toBe('Without a migration');
  expect(withoutPhrase(withPhrase('', ONE), ONE)).toBe('');
});

test('what the person wrote around it stays', () => {
  const text = 'Dates, without installing kv. In blue';
  expect(withoutPhrase(text, ONE)).toBe('Dates. In blue');
  expect(withoutPhrase(text, TWO)).toBe(text);
});
