/** Pages inside the Library screen, for its own Back button and breadcrumb trail. */
export type LibView =
  | { name: 'home' }
  | { name: 'herb'; id: string; title: string }
  | { name: 'guide'; id: string; title: string }
  | { name: 'edit'; id: string | null; title: string }
  | { name: 'find'; catalogItemId: string | null; title: string };

export type Open = (v: LibView) => void;

/** Split a search snippet into plain and matched parts (matches sit between \u0001 and \u0002). */
export function snippetParts(s: string): { text: string; hit: boolean }[] {
  const out: { text: string; hit: boolean }[] = [];
  let hit = false;
  let cur = '';
  for (const ch of s) {
    if (ch === '\u0001' || ch === '\u0002') {
      if (cur) out.push({ text: cur, hit });
      cur = '';
      hit = ch === '\u0001';
    } else cur += ch === '\n' ? ' · ' : ch;
  }
  if (cur) out.push({ text: cur, hit });
  return out;
}
