/**
 * Library › Calculator (author, 2026-12-14 audit X1.2): the scientific calculator, the converter across Metric, US and
 * Imperial measures, and kitchen measures from USDA's household measures.
 */
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { evaluate, show, convert, KINDS, kitchen, needsFood, KITCHEN_FOODS, SYSTEMS } from '../src/lib/calculator';

const kind = (id: string) => KINDS.find((k) => k.id === id)!;
const near = (a: number, b: number, rel = 1e-9) => expect(Math.abs(a - b)).toBeLessThanOrEqual(Math.abs(b) * rel + 1e-12);

describe('the scientific calculator', () => {
  it('follows the order of operations', () => {
    expect(evaluate('2 + 3 × 4')).toBe(14);
    expect(evaluate('(2 + 3) × 4')).toBe(20);
    expect(evaluate('2^3^2')).toBe(512);
    expect(evaluate('-2^2')).toBe(-4);
    expect(evaluate('10 ÷ 4')).toBe(2.5);
    expect(evaluate('7 − 10')).toBe(-3);
  });
  it('knows functions, constants, percent and factorial', () => {
    near(evaluate('sin 30'), 0.5);
    near(evaluate('cos(60)'), 0.5);
    near(evaluate('sin(pi/2)', 'rad'), 1);
    near(evaluate('2π'), 2 * Math.PI);
    expect(evaluate('√16')).toBe(4);
    expect(evaluate('sqrt(2)^2')).toBeCloseTo(2, 12);
    expect(evaluate('log 1000')).toBe(3);
    near(evaluate('ln e'), 1);
    expect(evaluate('50%')).toBe(0.5);
    expect(evaluate('200 × 15%')).toBe(30);
    expect(evaluate('5!')).toBe(120);
    expect(evaluate('ans × 2', 'deg', 21)).toBe(42);
    expect(evaluate('3(4 + 1)')).toBe(15);
  });
  it('refuses what it cannot work out, in plain words', () => {
    expect(() => evaluate('')).toThrow('Type a sum first');
    expect(() => evaluate('1 / 0')).toThrow('divide by zero');
    expect(() => evaluate('(1 + 2')).toThrow('not closed');
    expect(() => evaluate('2 +')).toThrow('ends too soon');
    expect(() => evaluate('foo(2)')).toThrow('"foo"');
    expect(() => evaluate('alert(1)')).toThrow();
    expect(() => evaluate('sqrt(-1)')).toThrow('no real result');
  });
  it('shows answers without floating-point dust', () => {
    expect(show(evaluate('0.1 + 0.2'))).toBe('0.3');
    expect(show(1234567.5)).toBe('1,234,567.5');
    expect(show(1 / 0)).toBe('Too large');
  });
});

describe('the converter', () => {
  it('labels every unit with its system', () => {
    for (const k of KINDS) for (const u of k.units) expect(SYSTEMS, `${k.id}/${u.id}`).toContain(u.system);
    const v = kind('volume').units;
    expect(v.filter((u) => u.system === 'US').map((u) => u.id)).toContain('gal');
    expect(v.filter((u) => u.system === 'Imperial (British)').map((u) => u.id)).toContain('impgal');
  });
  it('converts inside and across systems, from exact definitions', () => {
    near(convert(1, 'mi', 'km', kind('length')), 1.609344);
    near(convert(1, 'ft', 'in', kind('length')), 12);
    near(convert(1, 'gal', 'l', kind('volume')), 3.785411784);
    near(convert(1, 'impgal', 'l', kind('volume')), 4.54609);
    near(convert(1, 'impgal', 'gal', kind('volume')), 1.200949925);
    near(convert(1, 'cup', 'tbsp', kind('volume')), 16);
    near(convert(1, 'tbsp', 'tsp', kind('volume')), 3);
    near(convert(1, 'imppt', 'impfloz', kind('volume')), 20);
    near(convert(1, 'pt', 'floz', kind('volume')), 16);
    near(convert(1, 'lb', 'kg', kind('weight')), 0.45359237);
    near(convert(1, 'st', 'lb', kind('weight')), 14);
    near(convert(1, 'acre', 'ha', kind('area')), 0.40468564224);
    near(convert(60, 'mph', 'kmh', kind('speed')), 96.56064);
    near(convert(1, 'kwh', 'btu', kind('energy')), 3412.141633, 1e-9);
    near(convert(1, 'kcal', 'kj', kind('energy')), 4.184);
    near(convert(32, 'psi', 'kpa', kind('pressure')), 220.6322, 1e-6);
  });
  it('converts temperature and fuel economy, which are not simple multiples', () => {
    expect(convert(212, 'f', 'c', kind('temperature'))).toBeCloseTo(100, 10);
    expect(convert(-40, 'c', 'f', kind('temperature'))).toBeCloseTo(-40, 10);
    expect(convert(0, 'c', 'k', kind('temperature'))).toBeCloseTo(273.15, 10);
    near(convert(30, 'mpg', 'l100', kind('fuel')), 7.840486, 1e-6);
    near(convert(30, 'impmpg', 'mpg', kind('fuel')), 24.98023, 1e-6);
  });
});

describe('kitchen measures', () => {
  it('turns a cup of a food into grams, and back', () => {
    const flour = KITCHEN_FOODS.find((f) => f.name === 'Flour, all-purpose')!;
    near(kitchen(1, 'cup', 'g', flour), 125);
    near(kitchen(250, 'g', 'cup', flour), 2);
    near(kitchen(2, 'tbsp', 'g', flour), 125 / 8);
    const honey = KITCHEN_FOODS.find((f) => f.name === 'Honey')!;
    near(kitchen(1, 'cup', 'oz', honey), 339 / 28.349523125);
    const bp = KITCHEN_FOODS.find((f) => f.name === 'Baking powder')!;
    near(kitchen(1, 'tsp', 'g', bp), 4.6);
    const water = KITCHEN_FOODS.find((f) => f.name === 'Water')!;
    near(kitchen(1, 'l', 'kg', water), 1);
    near(kitchen(1, 'impgal', 'gal', null), 1.200949925);
  });
  it('needs a food only when going between a spoon or cup and a weight', () => {
    expect(needsFood('cup', 'g')).toBe(true);
    expect(needsFood('cup', 'tbsp')).toBe(false);
    expect(needsFood('oz', 'g')).toBe(false);
    near(kitchen(3, 'tsp', 'tbsp', null), 1);
    expect(() => kitchen(1, 'cup', 'g', null)).toThrow('Choose the food');
  });
  it("takes every food's weight from USDA's household measures, as bundled", () => {
    const tsv = readFileSync(join(__dirname, '../data/reference/usda-foods.tsv'), 'utf8').split('\n');
    for (const f of KITCHEN_FOODS.filter((x) => x.fdc !== null)) {
      const row = tsv.find((l) => l.startsWith(`${f.fdc}\t`));
      expect(row, `${f.name}: FDC ${f.fdc} is in the bundled file`).toBeTruthy();
      const portions = row!.split('\t').at(-1)!.trim().split('|');
      expect(portions, f.name).toContain(`${f.measure}=${f.grams}`);
    }
  });
});
