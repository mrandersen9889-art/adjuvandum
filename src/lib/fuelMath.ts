// Fuel arithmetic for the screens, the same as src-tauri/src/inventory/fuel.rs (author, 2026-12-07:
// "look at the size of the fuel source and its kind and have all the derivative information explained").
// Weights convert among themselves, volumes among themselves, and weight and volume through the fuel's
// two sourced heat figures when it has both.
import type { StoveRow } from './api';

const WEIGHT: Record<string, number> = { g: 1, oz: 28.349523125, lb: 453.59237, kg: 1000 };
const VOLUME: Record<string, number> = { ml: 1, 'fl oz': 29.5735295625, L: 1000, gal: 3785.411784 };

function base(unit: string): ['weight' | 'volume', number] | null {
  if (unit in WEIGHT) return ['weight', WEIGHT[unit]];
  if (unit in VOLUME) return ['volume', VOLUME[unit]];
  return null;
}

/** amount of from in to, when both are weights or both volumes. */
export function convert(amount: number, from: string, to: string): number | null {
  const a = base(from);
  const b = base(to);
  return a && b && a[0] === b[0] ? (amount * a[1]) / b[1] : null;
}

/** Btu in amount unit of the row's fuel. */
export function btu(r: StoveRow | null | undefined, amount: number, unit: string): number | null {
  for (const h of r?.heat ?? []) {
    const x = convert(amount, unit, h.per);
    if (x != null) return x * h.btu;
  }
  return null;
}

/** The heat figure used for unit. */
export function heatFor(r: StoveRow | null | undefined, unit: string) {
  return r?.heat.find((h) => convert(1, unit, h.per) != null) ?? r?.heat[0] ?? null;
}

export function amountIn(r: StoveRow | null | undefined, amount: number, from: string, to: string): number | null {
  const d = convert(amount, from, to);
  if (d != null) return d;
  const per = btu(r, 1, to);
  const b = btu(r, amount, from);
  return per && b != null ? b / per : null;
}

/** Fuel an hour in unit: from fuel an hour (in its unit), or Btu an hour ÷ the fuel's energy. */
export function perHour(r: StoveRow | null | undefined, x: { fuelPerHour?: number | null; fuelUnit?: string | null; btuPerHour?: number | null }, unit: string): number | null {
  if (x.fuelPerHour && x.fuelUnit) return amountIn(r, x.fuelPerHour, x.fuelUnit, unit);
  if (!x.btuPerHour) return null;
  const per = btu(r, 1, unit);
  return per ? x.btuPerHour / per : null;
}

/** 22137 → "22,137"; 5.53 → "5.5"; small amounts keep two decimals. */
export function fmt(x: number): string {
  if (x >= 100) return Math.round(x).toLocaleString('en-US');
  if (x >= 10) return (Math.round(x * 10) / 10).toString();
  return (Math.round(x * 100) / 100).toString();
}
