/**
 * Tag helpers: splitting a stored list, and spotting a near-duplicate before
 * it splits a report in two ("peanut" when "Peanuts" is already used).
 */

export function splitTags(s: string | null | undefined): string[] {
  return (s ?? '')
    .split(/[,;\n]/)
    .map((t) => t.trim().replace(/\s+/g, ' '))
    .filter(Boolean);
}

export function joinTags(tags: string[]): string | null {
  return tags.length ? tags.join(', ') : null;
}

/** Lowercase, letters and digits only, a plural "s" or "es" dropped. */
function stem(t: string): string {
  const s = t.toLowerCase().replace(/[^a-z0-9]+/g, '');
  if (s.endsWith('ies') && s.length > 4) return `${s.slice(0, -3)}y`;
  if (s.endsWith('es') && s.length > 4) return s.slice(0, -2);
  if (s.endsWith('s') && s.length > 3) return s.slice(0, -1);
  return s;
}

function distance(a: string, b: string): number {
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++) d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
  return d[a.length][b.length];
}

/**
 * The known tag a new one should probably be: the same tag in other
 * capitals, a plural or singular of it, or a one- or two-letter typo.
 * Returns null when the new tag is genuinely new.
 */
export function nearMatch(tag: string, known: string[]): { tag: string; exact: boolean } | null {
  const exact = known.find((k) => k.toLowerCase() === tag.toLowerCase());
  if (exact) return { tag: exact, exact: true };
  const s = stem(tag);
  if (!s) return null;
  for (const k of known) {
    const ks = stem(k);
    if (ks === s) return { tag: k, exact: false };
    const limit = Math.min(s.length, ks.length) >= 9 ? 2 : Math.min(s.length, ks.length) >= 5 ? 1 : 0;
    if (limit && distance(s, ks) <= limit) return { tag: k, exact: false };
  }
  return null;
}
