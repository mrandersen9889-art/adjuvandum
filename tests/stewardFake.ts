/** A fake of Reports › Stewardship's actions. The counting, settling and closing rules are tested in Rust (src-tauri/src/stewardship). */
import type { StewardCount, StewardState } from '../src/lib/api';

export function stewardFake(heads: () => string[]) {
  let kind: 'monthly' | 'quarterly' = 'monthly';
  let open: StewardCount | null = null;
  const openDiffs: StewardState['openDifferences'] = [];
  const closes: string[] = [];
  const both = (agreed: string[]) => {
    if (!heads().every((h) => agreed.includes(h))) throw 'Both heads must agree: tick both names.';
  };
  return {
    stewardState: async (): Promise<StewardState> => ({
      periodKind: kind, nextFrom: kind === 'quarterly' ? '2026-10-01' : '2026-11-01', nextTo: kind === 'quarterly' ? '2026-12-31' : '2026-11-30',
      openCount: open ? structuredClone(open) : null, openDifferences: structuredClone(openDiffs),
      reasons: [['used', 'Used and not recorded'], ['moved', 'Moved to another place and not recorded'], ['expired', 'Past its date'], ['open', 'Leave open: not sure yet']],
      emergency: false,
    }),
    stewardSetPeriod: async (k: 'monthly' | 'quarterly') => {
      kind = k;
    },
    stewardStartCount: async () => {
      open = {
        id: 'c1', place: 'Basement', vitalOnly: false, startedOn: '2026-11-30', status: 'open', postedOn: null, postedBy: null,
        lines: [{ id: 'l1', lotId: 'lot1', productId: 'p1', name: 'Rice', unit: 'bag', place: 'Basement', expected: 10, counted: null, reason: null, likely: [] }],
      };
      return 'c1';
    },
    stewardSetCounted: async (line: string, counted: number | null, reason: string | null) => {
      const l = open!.lines.find((x) => x.id === line)!;
      Object.assign(l, { counted, reason, likely: counted != null && counted !== l.expected ? ['Past its date (2026-11-01): spoiled or thrown out?'] : [] });
    },
    stewardPostCount: async (_id: string, agreed: string[]) => {
      both(agreed);
      for (const l of open!.lines) if (l.counted != null && l.counted !== l.expected && !l.reason) throw `${l.name} differs: choose why, or leave it open.`;
      for (const l of open!.lines) if (l.reason === 'open') openDiffs.push({ lineId: l.id, name: l.name, place: l.place, difference: (l.counted ?? 0) - l.expected, countedOn: '2026-11-30', reason: 'open' });
      open = null;
      return 'John and Mary';
    },
    stewardCancelCount: async () => {
      open = null;
    },
    stewardSettle: async (line: string, _reason: string, agreed: string[]) => {
      both(agreed);
      openDiffs.splice(openDiffs.findIndex((d) => d.lineId === line), 1);
      return 'John and Mary';
    },
    stewardClose: async (agreed: string[]) => {
      both(agreed);
      closes.push(kind);
      return 'John and Mary';
    },
    _stewardCloses: () => closes,
  };
}
