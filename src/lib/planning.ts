/**
 * Planning fields in plain questions (author, 2026-12-05): the principle each serves
 * is a small tag beside the field, and "When to buy more" says in one live sentence
 * when the app will say to buy more. The arithmetic matches inventory::flow in the
 * backend: use (in containers) × lead time in weeks + safety stock, never below a
 * hand-set minimum, nor below the units to hold (2 for a critical item).
 */
import { fmt, plural } from './entry';

export type Principle = 'Systems thinking' | 'Robustness' | 'Antifragility' | 'Communitarianism';

/** Which principle each planning field serves (spec: "Principles review"). */
export const PRINCIPLE: Record<string, Principle> = {
  critical: 'Robustness',
  hold: 'Robustness',
  rate: 'Systems thinking',
  lead: 'Systems thinking',
  safety: 'Robustness',
  min: 'Systems thinking',
  renew: 'Systems thinking',
  uses: 'Antifragility',
  tag: 'Antifragility',
  held: 'Communitarianism',
};

export interface ReorderInputs {
  /** Use per week, in inner units when perPack is set (pills), else containers. */
  perWeek: number | null;
  perPack: number | null;
  leadDays: number | null;
  safety: number | null;
  minOnHand: number | null;
  critical: boolean;
  /** Units to hold; blank means 2 for a critical item. */
  hold: number | null;
}

/** The count below which the item is flagged "Below reorder point", in containers; null when nothing sets one. */
export function reorderPoint(i: ReorderInputs): number | null {
  const per = i.perPack && i.perPack > 0 ? i.perPack : 1;
  const burn = i.perWeek && i.perWeek > 0 ? i.perWeek / per : 0;
  let r = (burn * (i.leadDays ?? 0)) / 7 + (i.safety ?? 0);
  if (i.minOnHand !== null) r = Math.max(r, i.minOnHand);
  const target = i.critical ? Math.max(i.hold ?? 2, 2) : i.hold;
  if (target !== null) r = Math.max(r, target);
  return r > 0 ? r : null;
}

/** The live sentence under "When to buy more". */
export function reorderSentence(i: ReorderInputs, container: string): string {
  const r = reorderPoint(i);
  if (r === null) return 'Give the use per week and a lead time, or a minimum, and the app will say when to buy more.';
  return `You'll be told to buy more when you have fewer than ${fmt(r, 1)} ${r === 1 ? container : plural(container)}.`;
}

/** A number box's value, or null when blank. */
export const numOrNull = (v: unknown): number | null => {
  if (v === null || v === undefined || String(v).trim() === '') return null;
  const n = Number(v);
  return Number.isFinite(n) ? n : null;
};
