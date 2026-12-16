// The fuel planner (author, 2026-12-08: the one-sentence answer "offers no assistance, I am still so confused").
// One fuel, read top to bottom:
//
//   What you have  ─► each container and the total
//   What burns it  ─► one row per burner: its setting, hours a day (try other hours right there), a day's draw, its share
//   The result     ─► days, against the days planned for
//   What to do     ─► plain steps, each with the days it gives: buy more, a lower setting, fewer hours
//
// The day's draws come from the backend (src-tauri/src/inventory/fuel.rs); a heater's or light's draw is its
// fuel an hour × its hours a day, so trying other hours only rescales that row. Nothing here is saved.
import type { FuelDevice, FuelLine, FuelOnHand, Stove } from './api';

export interface PlanRow {
  burner: string;
  purpose: 'cook' | 'heat' | 'light';
  setting: string | null;
  /** Hours a day as entered, and as tried (heaters and lights only). */
  hours: number | null;
  tried: number | null;
  /** Fuel an hour (heaters and lights with hours), in the line's unit. */
  perHour: number | null;
  /** A day's draw at the tried hours; null when not counted (why says so). */
  perDay: number | null;
  /** Share of the day's draw, 0 to 1. */
  share: number;
  counted: boolean;
  why: string | null;
}

export interface PlanStep {
  text: string;
  /** Days the fuel lasts after this step. */
  days: number;
  reaches: boolean;
}

export interface Plan {
  have: { name: string; containers: number; each: number | null; unit: string | null }[];
  stock: number;
  unit: string;
  rows: PlanRow[];
  perDay: number;
  days: number | null;
  planDays: number;
  /** Some hours differ from the ones entered. */
  trying: boolean;
  steps: PlanStep[];
}

/** Halves, rounded down: 6.83 → 6.5. */
const half = (x: number) => Math.floor(x * 2) / 2;
const say = (x: number) => (x >= 100 ? Math.round(x).toLocaleString('en-US') : x >= 10 ? String(Math.round(x * 10) / 10) : String(Math.round(x * 100) / 100));

/** The burner behind a draw: same name and fuel. */
function stoveOf(stoves: Stove[], line: FuelLine, burner: string): Stove | undefined {
  return stoves.find((s) => s.name === burner && s.fuelType === line.fuelType);
}

/** A setting's rate against another of the same device: Btu to Btu, or fuel to fuel in the same unit. */
function ratio(d: FuelDevice, from: string, to: string): number | null {
  const a = d.settings.find((s) => s.name === from);
  const b = d.settings.find((s) => s.name === to);
  if (!a || !b) return null;
  if (a.btuPerHour && b.btuPerHour) return b.btuPerHour / a.btuPerHour;
  if (a.fuelPerHour && b.fuelPerHour && a.fuelPerHour.unit === b.fuelPerHour.unit && a.fuelPerHour.amount > 0) return b.fuelPerHour.amount / a.fuelPerHour.amount;
  return null;
}

/**
 * The plan for one fuel. `tried` holds hours a day being tried, by burner name.
 */
export function planFuel(line: FuelLine, fuel: FuelOnHand[], stoves: Stove[], devices: FuelDevice[], planDays: number, tried: Record<string, number | null | undefined> = {}): Plan {
  const mine = fuel.filter((c) => c.fuelType === line.fuelType && c.containers > 0);
  const have = mine.map((c) => ({ name: c.name, containers: c.containers, each: c.amount, unit: c.unit }));

  const rows: PlanRow[] = line.draws.map((d) => {
    const s = stoveOf(stoves, line, d.burner);
    const hours = d.purpose === 'cook' ? null : (s?.hoursPerDay ?? null);
    const perHour = hours && d.perDay != null ? d.perDay / hours : null;
    const t = tried[d.burner];
    const tryHours = hours != null && t != null && t >= 0 && t <= 24 ? t : hours;
    const perDay = perHour != null && tryHours != null ? perHour * tryHours : d.perDay;
    return { burner: d.burner, purpose: d.purpose, setting: s?.setting ?? null, hours, tried: tryHours, perHour, perDay, share: 0, counted: d.counted, why: d.why };
  });
  const perDay = rows.filter((r) => r.counted && r.perDay != null).reduce((a, r) => a + (r.perDay ?? 0), 0);
  for (const r of rows) r.share = r.counted && r.perDay != null && perDay > 0 ? r.perDay / perDay : 0;
  const lasts = (draw: number, stock = line.stock) => (draw > 0 ? stock / draw : Infinity);
  const days = perDay > 0 ? line.stock / perDay : null;
  const trying = rows.some((r) => r.hours != null && r.tried !== r.hours);

  const steps: PlanStep[] = [];
  if (days != null && days < planDays) {
    // Buy more: of the largest container kept, or by the unit.
    const need = planDays * perDay - line.stock;
    const big = mine
      .map((c) => ({ c, size: c.amount != null && c.unit === line.unit ? c.amount : null }))
      .filter((x) => x.size && x.size > 0)
      .sort((a, b) => b.size! - a.size!)[0];
    if (big) {
      const n = Math.ceil(need / big.size!);
      const d = lasts(perDay, line.stock + n * big.size!);
      steps.push({ text: `Buy ${n} more × ${big.c.name}`, days: d, reaches: d >= planDays });
    } else {
      steps.push({ text: `Buy ${say(need)} ${line.unit} more ${line.fuelType.toLowerCase()}`, days: planDays, reaches: true });
    }
    for (const r of rows.filter((x) => x.counted && x.perHour && x.tried)) {
      const others = perDay - (r.perDay ?? 0);
      // A lower setting on a burner from the list of common burners.
      const s = stoveOf(stoves, line, r.burner);
      const dev = s?.deviceId ? devices.find((x) => x.id === s.deviceId) : undefined;
      if (dev && r.setting) {
        for (const set of dev.settings) {
          const k = ratio(dev, r.setting, set.name);
          if (k == null || k >= 1) continue;
          const d = lasts(others + (r.perDay ?? 0) * k);
          steps.push({ text: `Run ${r.burner} on ${set.name}, not ${r.setting}`, days: d, reaches: d >= planDays });
        }
      }
      // Fewer hours: the most that still reaches the days planned for.
      const fit = half((line.stock / planDays - others) / r.perHour!);
      if (fit >= 0.5 && fit < r.tried!) {
        const d = lasts(others + r.perHour! * fit);
        steps.push({ text: `Run ${r.burner} ${say(fit)} hours a day, not ${say(r.tried!)}`, days: d, reaches: d >= planDays });
      }
    }
  }
  return { have, stock: line.stock, unit: line.unit, rows, perDay, days, planDays, trying, steps };
}

export { say as sayAmount };
