/**
 * Batch C: the spending plan for a shopping trip.
 *
 * The household says how much it will spend; the split gives each need tier
 * a percentage of it. Tiers are filled in order (physiological first: the
 * order FEMA and Ready.gov give), each line in list order. Money a tier does
 * not need goes on to the next tier. A line whose cost is unknown is marked
 * so, and does not use money until a price is typed.
 */
import type { TierShare } from './api';

export interface PlanLine {
  key: string;
  tier: number;
  /** The price typed on the trip, else the estimate; null when unknown. */
  costCents: number | null;
}
export type FitStatus = 'fits' | 'over' | 'unpriced';
export interface TierPlan {
  tier: number;
  pct: number;
  /** The tier's own share of the budget. */
  shareCents: number;
  /** Share plus what the tiers before it did not need. */
  availCents: number;
  usedCents: number;
  /** What goes on to the next tier. */
  leftCents: number;
}

export function allocate(lines: PlanLine[], budgetCents: number, split: TierShare[]): { tiers: TierPlan[]; fit: Record<string, FitStatus> } {
  const pctOf = (t: number) => split.find((s) => s.tier === t)?.pct ?? 0;
  const tierList = [...new Set([...split.map((s) => s.tier), ...lines.map((l) => l.tier)])].sort((a, b) => a - b);
  const fit: Record<string, FitStatus> = {};
  const tiers: TierPlan[] = [];
  let carry = 0;
  for (const tier of tierList) {
    const shareCents = Math.round((budgetCents * pctOf(tier)) / 100);
    const availCents = shareCents + carry;
    let left = availCents;
    for (const l of lines.filter((x) => x.tier === tier)) {
      if (l.costCents === null) {
        fit[l.key] = 'unpriced';
      } else if (l.costCents <= left) {
        fit[l.key] = 'fits';
        left -= l.costCents;
      } else {
        fit[l.key] = 'over';
      }
    }
    tiers.push({ tier, pct: pctOf(tier), shareCents, availCents, usedCents: availCents - left, leftCents: left });
    carry = left;
  }
  return { tiers, fit };
}


/** Cents from a typed dollar amount ("12.5" → 1250); null when blank or not a number. */
export function cents(v: string | number | null | undefined): number | null {
  if (v === null || v === undefined || v === '') return null;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? Math.round(n * 100) : null;
}
