// Everything that looks like chance comes from a text, so that the same beginning gives the same pages.
export function hashOf(text) {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  h ^= h >>> 15;
  h = Math.imul(h, 2246822519);
  h ^= h >>> 13;
  return h >>> 0;
}

export const pick = (list, key) => list[hashOf(key) % list.length];
export const between = (low, high, key) => low + (hashOf(key) % (high - low + 1));
