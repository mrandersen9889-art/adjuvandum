/**
 * The fuel planner (author, 2026-12-08): what you have, what burns it, the result, and what to do,
 * each step with the days it gives.
 */
import { describe, it, expect } from 'vitest';
import { planFuel } from '../src/lib/fuelPlanner';
import type { FuelDevice, FuelLine, FuelOnHand, Stove } from '../src/lib/api';

const tank: FuelOnHand = { productId: 'p1', name: '20-lb propane tank', fuelType: 'Propane', containers: 2, amount: 20, unit: 'lb', btuEach: null, heat: null, lasts: [], mealsEach: null, how: '' };
const heater: Stove = {
  id: 's1', name: 'Buddy heater', rowId: 'propane', rowName: 'Propane', fuelType: 'Propane', fuelPerMeal: null, fuelUnit: null, notes: null, productId: null,
  purpose: 'heat', btuPerHour: null, fuelPerHour: null, hoursPerDay: 8, deviceId: 'buddy', setting: 'High', rateFrom: null, estimate: null,
  place: 'indoors', safety: { level: 'caution', headline: 'Safe with these conditions.', lines: [] }, riskAcceptedAt: null, stored: false, minutesPerDay: null,
};
const buddy: FuelDevice = {
  id: 'buddy', use: 'heat', name: 'Buddy heater', row: 'propane', fill: null, said: [], indoor: null, altitude: null, maxFeet: null,
  settings: [{ name: 'High', btuPerHour: 9000, fuelPerHour: null }, { name: 'Low', btuPerHour: 4000, fuelPerHour: null }],
};
// 0.5 lb an hour × 8 hours = 4 lb a day; 40 lb lasts 10 days.
const line: FuelLine = {
  fuelType: 'Propane', unit: 'lb', stock: 40, btu: null, heat: null, cookPerDay: 0, heatPerDay: 4, lightPerDay: 0, days: 10,
  draws: [{ burner: 'Buddy heater', purpose: 'heat', perDay: 4, why: null, counted: true }],
  daysCookingOnly: null, daysHeatingOnly: 10, daysLightingOnly: null, noSize: [], answer: null, spareDays: -4, reserve: 0, kept: [], also: [],
};

describe('fuel planner', () => {
  it('short of the days planned for: buy more, a lower setting, or fewer hours, each with its days', () => {
    const p = planFuel(line, [tank], [heater], [buddy], 14);
    expect(p.days).toBe(10);
    expect(p.rows[0].share).toBe(1);
    const s = Object.fromEntries(p.steps.map((x) => [x.text, Math.round(x.days * 10) / 10]));
    expect(s['Buy 1 more × 20-lb propane tank']).toBe(15);
    expect(s['Run Buddy heater on Low, not High']).toBe(22.5);
    expect(s['Run Buddy heater 5.5 hours a day, not 8']).toBe(14.5);
    expect(p.steps.every((x) => x.reaches)).toBe(true);
  });

  it('trying fewer hours changes the result and nothing is left to do', () => {
    const p = planFuel(line, [tank], [heater], [buddy], 14, { 'Buddy heater': 4 });
    expect([p.trying, p.perDay, p.days, p.steps.length]).toEqual([true, 2, 20, 0]);
  });
});
