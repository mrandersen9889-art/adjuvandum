/**
 * Form state for entering stock, and its conversion to what the backend takes.
 * Kept as strings while editing so empty fields stay empty.
 */
import { api, errorText, today, type LotInput, type Split } from './api';
import { otherCurrency } from './stores/money.svelte';

export interface LotState {
  quantity: string;
  acquiredOn: string;
  expiresOn: string;
  dateType: 'best_by' | 'use_by' | 'none';
  cost: string;
  /** Paid in another currency than the household's; "" for the household's. */
  currency?: string;
  splits: { locationId: string; quantity: string }[];
}

export function newLot(): LotState {
  return { quantity: '', acquiredOn: today(), expiresOn: '', dateType: 'best_by', cost: '', currency: '', splits: [{ locationId: '', quantity: '' }] };
}

/** Problems that stop a save, in plain words; empty when ready. */
export function lotProblems(l: LotState): string[] {
  const out: string[] = [];
  const q = Number(l.quantity);
  if (!(q > 0)) out.push('Enter a quantity more than zero.');
  if (l.splits.length > 1) {
    const sum = l.splits.reduce((s, x) => s + (Number(x.quantity) || 0), 0);
    if (Math.abs(sum - q) > 1e-9) out.push(`The locations add up to ${sum}, not ${q}.`);
    if (l.splits.some((s) => !(Number(s.quantity) > 0))) out.push('Each location needs a quantity more than zero.');
  }
  return out;
}

export function lotInput(l: LotState): LotInput {
  return {
    quantity: Number(l.quantity),
    acquiredOn: l.acquiredOn || today(),
    expiresOn: l.expiresOn || null,
    dateType: l.expiresOn ? l.dateType : 'none',
    costCents: l.cost === '' ? null : Math.round(Number(l.cost) * 100),
    currency: l.cost === '' ? null : otherCurrency(l.currency),
  };
}

export function splitsInput(l: LotState): Split[] {
  if (l.splits.length === 1) return [{ locationId: l.splits[0].locationId || null, quantity: Number(l.quantity) }];
  return l.splits.map((s) => ({ locationId: s.locationId || null, quantity: Number(s.quantity) }));
}

/** Link types with their wording from the "from" side (spec: typed two-way links). */
export const LINK_KINDS: { type: string; label: string }[] = [
  { type: 'needs', label: 'Needs' },
  { type: 'substitute_for', label: 'Substitute for' },
  { type: 'works_with', label: 'Works with' },
  { type: 'look_alike_of', label: 'Look-alike of' },
  { type: 'teaches', label: 'Teaches' },
  { type: 'source', label: 'Source of' },
  { type: 'stored_at', label: 'Stored at' },
  { type: 'part_of', label: 'Part of' },
  { type: 'led_to', label: 'Led to' },
];

/**
 * USDA estimates for a form's empty nutrition fields (key -> per-serving amount).
 * Empty unless a reference food and a serving size in grams are both set.
 * A failure is reported, never hidden: a silent blank looks like "no data".
 */
export async function usdaEstimates(attrs: Record<string, unknown>): Promise<{ values: Record<string, number>; error: string }> {
  if (!attrs.reference_fdc_id || !Number(attrs.serving_size_g)) return { values: {}, error: '' };
  try {
    const n = await api.previewNutrition(attrs);
    const values = Object.fromEntries(n.perServing.filter((v) => v.from === 'usda' && v.amount !== null).map((v) => [v.key, v.amount as number]));
    return { values, error: '' };
  } catch (e) {
    return { values: {}, error: `USDA estimates could not be made: ${errorText(e)}` };
  }
}

/** Simple English plural: bottle → bottles, box → boxes, battery → batteries. */
export function plural(word: string): string {
  const w = word.trim();
  if (!w) return w;
  if (/(s|x|z|ch|sh)$/i.test(w)) return `${w}es`;
  if (/[^aeiou]y$/i.test(w)) return `${w.slice(0, -1)}ies`;
  return `${w}s`;
}

/**
 * The word for one container of a product. "each" (the default unit) and an
 * empty unit read badly as a container ("pills in each each"), so they become
 * "container".
 */
export function containerWord(unit: string | null | undefined): string {
  const u = (unit ?? '').trim();
  return u === '' || /^(each|ea|unit|units)$/i.test(u) ? 'container' : u;
}

export function fmt(n: number | null | undefined, digits = 1): string {
  if (n === null || n === undefined || Number.isNaN(n)) return '—';
  // Never show "-0": an empty sum comes back as negative zero (walk-through, 2026-12-08).
  if (Math.abs(n) < 0.5 * 10 ** -digits) n = 0;
  return Number.isInteger(n) ? n.toLocaleString('en-US') : n.toLocaleString('en-US', { maximumFractionDigits: digits });
}
