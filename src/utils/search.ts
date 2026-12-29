const MOST = 40;

// As it is compared: without its accents, and all in small letters.
export const fold = (s: string) => s.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '');

// Those that have every word that was written, in any order, with accents or without them.
export function searchIn<One extends { name: string; kind: string }>(all: One[], query: string) {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const has = ({ name, kind }: One) => {
    const said = fold(`${name} ${kind}`);
    return words.every((word) => said.includes(word));
  };
  return all.filter(has).slice(0, MOST);
}
