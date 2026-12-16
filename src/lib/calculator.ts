/**
 * Library › Calculator (author, 2026-12-14 audit X1.2: "both a scientific calculator and a conversion calculator -
 * especially for distance, temperature, volume, weight, and other similar measurements. Let it convert inside systems
 * of measurements but also across systems of measurement - especially of the American and European variety").
 * Answers 2026-12-14: list US and British (imperial) measures, each labeled; kitchen measures with "a table that
 * operates in the background ... a well-organized set of drop downs"; its own sub-module, no floating window.
 *
 *   evaluate("2 × (3 + 4)^2")      ─► a small parser of its own (never eval), degrees or radians
 *   convert(5, 'mi', 'km', LENGTH)  ─► every unit goes through one base unit (meters, grams, milliliters ...)
 *   kitchen(1, 'cup', 'g', flour)   ─► a cup of a food to grams, from USDA's household measures
 *
 * Exact definitions: the international yard and pound (1959: 1 in = 25.4 mm, 1 lb = 453.59237 g), the US gallon of
 * 231 cubic inches, and the imperial gallon of 4.54609 L (UK Weights and Measures Act 1985). NIST Handbook 44,
 * Appendix C, lists them all.
 */

// ------------------------------------------------------------------ the scientific calculator

export type Angle = 'deg' | 'rad';

type Tok = { k: 'num'; v: number } | { k: 'id'; v: string } | { k: 'op'; v: string };

const FUNCS: Record<string, (x: number, a: Angle) => number> = {
  sin: (x, a) => Math.sin(a === 'deg' ? (x * Math.PI) / 180 : x),
  cos: (x, a) => Math.cos(a === 'deg' ? (x * Math.PI) / 180 : x),
  tan: (x, a) => Math.tan(a === 'deg' ? (x * Math.PI) / 180 : x),
  asin: (x, a) => (a === 'deg' ? (Math.asin(x) * 180) / Math.PI : Math.asin(x)),
  acos: (x, a) => (a === 'deg' ? (Math.acos(x) * 180) / Math.PI : Math.acos(x)),
  atan: (x, a) => (a === 'deg' ? (Math.atan(x) * 180) / Math.PI : Math.atan(x)),
  sqrt: (x) => Math.sqrt(x),
  log: (x) => Math.log10(x),
  ln: (x) => Math.log(x),
  abs: (x) => Math.abs(x),
};

function tokens(s: string): Tok[] {
  const src = s.replace(/×/g, '*').replace(/÷/g, '/').replace(/−/g, '-').replace(/π/g, ' pi ').replace(/√/g, ' sqrt ');
  const out: Tok[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (/\s/.test(c)) {
      i++;
    } else if (/[0-9.]/.test(c)) {
      const m = /^(\d+\.?\d*|\.\d+)(e[+-]?\d+)?/i.exec(src.slice(i));
      if (!m) throw new Error(`"${c}" is not a number.`);
      out.push({ k: 'num', v: Number(m[0]) });
      i += m[0].length;
    } else if (/[a-z]/i.test(c)) {
      const m = /^[a-z]+/i.exec(src.slice(i))!;
      out.push({ k: 'id', v: m[0].toLowerCase() });
      i += m[0].length;
    } else if ('+-*/^()!%,'.includes(c)) {
      out.push({ k: 'op', v: c });
      i++;
    } else {
      throw new Error(`"${c}" is not something the calculator knows.`);
    }
  }
  return out;
}

function factorial(n: number): number {
  if (!Number.isInteger(n) || n < 0) throw new Error('A factorial needs a whole number, 0 or more.');
  if (n > 170) return Infinity;
  let f = 1;
  for (let k = 2; k <= n; k++) f *= k;
  return f;
}

/** Work out an expression: + − × ÷, ^ (power), ( ), %, !, √, sin cos tan (and asin acos atan), log, ln, abs, π, e, ans. */
export function evaluate(expr: string, angle: Angle = 'deg', ans = 0): number {
  const t = tokens(expr);
  if (!t.length) throw new Error('Type a sum first.');
  let p = 0;
  const peek = () => t[p];
  const isOp = (v: string) => peek()?.k === 'op' && peek()!.v === v;
  const startsValue = () => {
    const x = peek();
    return !!x && (x.k === 'num' || x.k === 'id' || (x.k === 'op' && x.v === '('));
  };
  function expr0(): number {
    let v = term();
    while (isOp('+') || isOp('-')) {
      const o = (t[p++] as { v: string }).v;
      const r = term();
      v = o === '+' ? v + r : v - r;
    }
    return v;
  }
  function term(): number {
    let v = unary();
    for (;;) {
      if (isOp('*') || isOp('/')) {
        const o = (t[p++] as { v: string }).v;
        const r = unary();
        if (o === '/' && r === 0) throw new Error('Cannot divide by zero.');
        v = o === '*' ? v * r : v / r;
      } else if (startsValue()) {
        // 2π, 3(4 + 1), 2 sqrt 9: side by side means times.
        v *= unary();
      } else return v;
    }
  }
  function unary(): number {
    if (isOp('-')) {
      p++;
      return -unary();
    }
    if (isOp('+')) {
      p++;
      return unary();
    }
    return power();
  }
  function power(): number {
    const b = postfix();
    if (isOp('^')) {
      p++;
      return Math.pow(b, unary());
    }
    return b;
  }
  function postfix(): number {
    let v = primary();
    for (;;) {
      if (isOp('!')) {
        p++;
        v = factorial(v);
      } else if (isOp('%')) {
        p++;
        v = v / 100;
      } else return v;
    }
  }
  function primary(): number {
    const x = t[p++];
    if (!x) throw new Error('The sum ends too soon.');
    if (x.k === 'num') return x.v;
    if (x.k === 'op' && x.v === '(') {
      const v = expr0();
      if (!isOp(')')) throw new Error('A bracket is not closed.');
      p++;
      return v;
    }
    if (x.k === 'id') {
      if (x.v === 'pi') return Math.PI;
      if (x.v === 'e') return Math.E;
      if (x.v === 'ans') return ans;
      const f = FUNCS[x.v];
      if (!f) throw new Error(`"${x.v}" is not something the calculator knows.`);
      // sin 30 or sin(30): the function takes what follows.
      return f(isOp('(') ? primary() : postfix(), angle);
    }
    throw new Error(`"${x.v}" is out of place.`);
  }
  const v = expr0();
  if (p < t.length) throw new Error(`"${(t[p] as { v: unknown }).v}" is out of place.`);
  if (Number.isNaN(v)) throw new Error('No answer: the sum has no real result.');
  return v;
}

/** A result for people: up to 10 significant figures, no floating-point dust (0.1 + 0.2 = 0.3). */
export function show(x: number): string {
  if (!Number.isFinite(x)) return x > 0 ? 'Too large' : x < 0 ? 'Too large (negative)' : 'No answer';
  if (x === 0) return '0';
  const a = Math.abs(x);
  if (a >= 1e12 || a < 1e-7) return x.toExponential(6).replace(/\.?0+e/, 'e');
  return Number(x.toPrecision(10)).toLocaleString('en-US', { maximumFractionDigits: 10 });
}

// ------------------------------------------------------------------ the converter

export type System = 'Metric' | 'US' | 'Imperial (British)' | 'US and Imperial';

export interface Unit {
  id: string;
  name: string;
  system: System;
  /** To the kind's base unit, and back. */
  to: (x: number) => number;
  from: (b: number) => number;
}

/** A unit that is a fixed multiple of the base unit. */
const lin = (id: string, name: string, system: System, factor: number): Unit => ({ id, name, system, to: (x) => x * factor, from: (b) => b / factor });

export interface Kind {
  id: string;
  name: string;
  base: string;
  units: Unit[];
}

const IN = 0.0254; // m, exact
const LB = 453.59237; // g, exact
const US_GAL = 3785.411784; // mL (231 cubic inches), exact
const IMP_GAL = 4546.09; // mL, exact

export const KINDS: Kind[] = [
  {
    id: 'length', name: 'Length and distance', base: 'm', units: [
      lin('mm', 'millimeter (mm)', 'Metric', 0.001), lin('cm', 'centimeter (cm)', 'Metric', 0.01), lin('m', 'meter (m)', 'Metric', 1), lin('km', 'kilometer (km)', 'Metric', 1000),
      lin('in', 'inch (in)', 'US and Imperial', IN), lin('ft', 'foot (ft)', 'US and Imperial', 12 * IN), lin('yd', 'yard (yd)', 'US and Imperial', 36 * IN), lin('mi', 'mile (mi)', 'US and Imperial', 63360 * IN),
      lin('nmi', 'nautical mile', 'Metric', 1852),
    ],
  },
  {
    id: 'area', name: 'Area', base: 'm²', units: [
      lin('cm2', 'square centimeter (cm²)', 'Metric', 1e-4), lin('m2', 'square meter (m²)', 'Metric', 1), lin('ha', 'hectare (ha)', 'Metric', 1e4), lin('km2', 'square kilometer (km²)', 'Metric', 1e6),
      lin('in2', 'square inch', 'US and Imperial', IN * IN), lin('ft2', 'square foot', 'US and Imperial', 144 * IN * IN), lin('yd2', 'square yard', 'US and Imperial', 1296 * IN * IN),
      lin('acre', 'acre', 'US and Imperial', 4840 * 1296 * IN * IN), lin('mi2', 'square mile', 'US and Imperial', 63360 * 63360 * IN * IN),
    ],
  },
  {
    id: 'volume', name: 'Volume (liquids and space)', base: 'mL', units: [
      lin('ml', 'milliliter (mL)', 'Metric', 1), lin('l', 'liter (L)', 'Metric', 1000), lin('m3', 'cubic meter (m³)', 'Metric', 1e6),
      lin('mtsp', 'teaspoon, metric (5 mL)', 'Metric', 5), lin('mtbsp', 'tablespoon, metric (15 mL)', 'Metric', 15), lin('mcup', 'cup, metric (250 mL)', 'Metric', 250),
      lin('tsp', 'teaspoon (tsp)', 'US', US_GAL / 768), lin('tbsp', 'tablespoon (tbsp)', 'US', US_GAL / 256), lin('floz', 'fluid ounce (fl oz)', 'US', US_GAL / 128),
      lin('cup', 'cup', 'US', US_GAL / 16), lin('pt', 'pint (pt)', 'US', US_GAL / 8), lin('qt', 'quart (qt)', 'US', US_GAL / 4), lin('gal', 'gallon (gal)', 'US', US_GAL),
      lin('impfloz', 'fluid ounce', 'Imperial (British)', IMP_GAL / 160), lin('imppt', 'pint', 'Imperial (British)', IMP_GAL / 8), lin('impqt', 'quart', 'Imperial (British)', IMP_GAL / 4), lin('impgal', 'gallon', 'Imperial (British)', IMP_GAL),
      lin('in3', 'cubic inch', 'US and Imperial', 1e6 * IN ** 3), lin('ft3', 'cubic foot', 'US and Imperial', 1e6 * (12 * IN) ** 3),
    ],
  },
  {
    id: 'weight', name: 'Weight', base: 'g', units: [
      lin('mg', 'milligram (mg)', 'Metric', 0.001), lin('g', 'gram (g)', 'Metric', 1), lin('kg', 'kilogram (kg)', 'Metric', 1000), lin('t', 'tonne, metric ton (t)', 'Metric', 1e6),
      lin('gr', 'grain', 'US and Imperial', LB / 7000), lin('oz', 'ounce (oz)', 'US and Imperial', LB / 16), lin('lb', 'pound (lb)', 'US and Imperial', LB),
      lin('st', 'stone (14 lb)', 'Imperial (British)', 14 * LB), lin('ton', 'ton, short (2,000 lb)', 'US', 2000 * LB), lin('lton', 'ton, long (2,240 lb)', 'Imperial (British)', 2240 * LB),
      lin('ozt', 'troy ounce (gold and silver)', 'US and Imperial', 31.1034768),
    ],
  },
  {
    id: 'temperature', name: 'Temperature', base: '°C', units: [
      { id: 'c', name: 'degrees Celsius (°C)', system: 'Metric', to: (x) => x, from: (b) => b },
      { id: 'f', name: 'degrees Fahrenheit (°F)', system: 'US', to: (x) => ((x - 32) * 5) / 9, from: (b) => (b * 9) / 5 + 32 },
      { id: 'k', name: 'kelvin (K)', system: 'Metric', to: (x) => x - 273.15, from: (b) => b + 273.15 },
    ],
  },
  {
    id: 'speed', name: 'Speed', base: 'm/s', units: [
      lin('kmh', 'kilometers an hour (km/h)', 'Metric', 1 / 3.6), lin('ms', 'meters a second (m/s)', 'Metric', 1),
      lin('mph', 'miles an hour (mph)', 'US and Imperial', (63360 * IN) / 3600), lin('fts', 'feet a second', 'US and Imperial', 12 * IN), lin('kn', 'knot (nautical miles an hour)', 'Metric', 1852 / 3600),
    ],
  },
  {
    id: 'fuel', name: 'Fuel economy', base: 'km/L', units: [
      lin('kml', 'kilometers per liter (km/L)', 'Metric', 1),
      { id: 'l100', name: 'liters per 100 km (L/100 km)', system: 'Metric', to: (x) => 100 / x, from: (b) => 100 / b },
      lin('mpg', 'miles per gallon (mpg)', 'US', (63360 * IN) / 1000 / (US_GAL / 1000)),
      lin('impmpg', 'miles per gallon (mpg)', 'Imperial (British)', (63360 * IN) / 1000 / (IMP_GAL / 1000)),
    ],
  },
  {
    id: 'energy', name: 'Energy and heat', base: 'J', units: [
      lin('j', 'joule (J)', 'Metric', 1), lin('kj', 'kilojoule (kJ)', 'Metric', 1000), lin('kcal', 'kilocalorie, food Calorie (kcal)', 'Metric', 4184),
      lin('wh', 'watt-hour (Wh)', 'Metric', 3600), lin('kwh', 'kilowatt-hour (kWh)', 'Metric', 3.6e6),
      lin('btu', 'British thermal unit (Btu)', 'US and Imperial', 1055.05585262), lin('therm', 'therm (100,000 Btu)', 'US', 105_505_585.262),
    ],
  },
  {
    id: 'pressure', name: 'Pressure (tires, weather)', base: 'Pa', units: [
      lin('kpa', 'kilopascal (kPa)', 'Metric', 1000), lin('bar', 'bar', 'Metric', 1e5), lin('hpa', 'hectopascal, millibar (hPa)', 'Metric', 100), lin('atm', 'atmosphere (atm)', 'Metric', 101325),
      lin('psi', 'pounds per square inch (psi)', 'US and Imperial', (LB / 1000) * 9.80665 / (IN * IN)), lin('inhg', 'inches of mercury (inHg)', 'US and Imperial', 3386.389), lin('mmhg', 'millimeters of mercury (mmHg)', 'Metric', 133.322387415),
    ],
  },
];

export const SYSTEMS: System[] = ['Metric', 'US', 'Imperial (British)', 'US and Imperial'];

export function unitOf(kind: Kind, id: string): Unit {
  const u = kind.units.find((x) => x.id === id);
  if (!u) throw new Error('Choose a unit.');
  return u;
}

export function convert(amount: number, from: string, to: string, kind: Kind): number {
  return unitOf(kind, to).from(unitOf(kind, from).to(amount));
}

// ------------------------------------------------------------------ kitchen measures

/**
 * Grams in one US cup (or the measure named) of each food, from USDA FoodData Central's household measures as
 * bundled in data/reference/usda-foods.tsv (SR Legacy). tests/calculator.test.ts checks every line against that
 * file. Water is by definition (1 mL weighs 1 g). Cups are spooned and leveled unless the name says packed.
 */
export interface KitchenFood {
  name: string;
  /** The USDA FoodData Central id, or null for water. */
  fdc: number | null;
  /** The household measure as USDA lists it, and its grams. */
  measure: string;
  grams: number;
}

export const KITCHEN_FOODS: KitchenFood[] = [
  { name: 'Water', fdc: null, measure: '1 cup', grams: US_GAL / 16 },
  { name: 'Flour, all-purpose', fdc: 168894, measure: '1 cup', grams: 125 },
  { name: 'Flour, bread', fdc: 168896, measure: '1 cup', grams: 137 },
  { name: 'Flour, whole wheat', fdc: 168893, measure: '1 cup', grams: 120 },
  { name: 'Cornmeal', fdc: 169697, measure: '1 cup', grams: 122 },
  { name: 'Cornstarch', fdc: 169698, measure: '1 cup', grams: 128 },
  { name: 'Oats, rolled or quick, dry', fdc: 173904, measure: '1 cup', grams: 81 },
  { name: 'Rice, white, uncooked', fdc: 168877, measure: '1 cup', grams: 185 },
  { name: 'Rice, brown, uncooked', fdc: 169703, measure: '1 cup', grams: 185 },
  { name: 'Beans, pinto, dry', fdc: 175199, measure: '1 cup', grams: 193 },
  { name: 'Beans, black, dry', fdc: 173734, measure: '1 cup', grams: 194 },
  { name: 'Lentils, dry', fdc: 172420, measure: '1 cup', grams: 192 },
  { name: 'Sugar, white (granulated)', fdc: 169655, measure: '1 cup', grams: 200 },
  { name: 'Sugar, brown, packed', fdc: 168833, measure: '1 cup packed', grams: 220 },
  { name: 'Sugar, powdered', fdc: 169656, measure: '1 cup unsifted', grams: 120 },
  { name: 'Honey', fdc: 169640, measure: '1 cup', grams: 339 },
  { name: 'Maple syrup', fdc: 169661, measure: '1 cup', grams: 315 },
  { name: 'Molasses', fdc: 168820, measure: '1 cup', grams: 337 },
  { name: 'Salt, table', fdc: 173468, measure: '1 cup', grams: 292 },
  { name: 'Baking powder', fdc: 172803, measure: '1 tsp', grams: 4.6 },
  { name: 'Butter', fdc: 173410, measure: '1 cup', grams: 227 },
  { name: 'Shortening', fdc: 173584, measure: '1 cup', grams: 205 },
  { name: 'Oil, vegetable', fdc: 172370, measure: '1 cup', grams: 218 },
  { name: 'Oil, olive', fdc: 171413, measure: '1 cup', grams: 216 },
  { name: 'Peanut butter', fdc: 174266, measure: '1 cup', grams: 258 },
  { name: 'Milk, whole', fdc: 171265, measure: '1 cup', grams: 244 },
  { name: 'Milk, nonfat dry powder', fdc: 170877, measure: '1 cup', grams: 120 },
];

/** Kitchen measures: the spoons and cups of each system, and weights. */
const VOL = KINDS.find((k) => k.id === 'volume')!;
const WT = KINDS.find((k) => k.id === 'weight')!;
const KITCHEN_VOLUME = ['tsp', 'tbsp', 'floz', 'cup', 'pt', 'qt', 'gal', 'mtsp', 'mtbsp', 'mcup', 'ml', 'l', 'impfloz', 'imppt', 'impqt', 'impgal'];
const KITCHEN_WEIGHT = ['g', 'kg', 'oz', 'lb'];
export const KITCHEN_UNITS: (Unit & { by: 'volume' | 'weight' })[] = [
  ...KITCHEN_VOLUME.map((id) => ({ ...unitOf(VOL, id), by: 'volume' as const })),
  ...KITCHEN_WEIGHT.map((id) => ({ ...unitOf(WT, id), by: 'weight' as const })),
];

/** mL in the food's USDA measure. */
function measureMl(measure: string): number {
  const [n, unit] = measure.split(' ');
  return Number(n) * unitOf(VOL, unit === 'tsp' ? 'tsp' : unit === 'tbsp' ? 'tbsp' : 'cup').to(1);
}

/** Grams in one milliliter of the food. */
export const gramsPerMl = (f: KitchenFood) => f.grams / measureMl(f.measure);

/** Whether turning `from` into `to` needs a food (a cup into grams does; a cup into tablespoons does not). */
export function needsFood(from: string, to: string): boolean {
  const a = KITCHEN_UNITS.find((u) => u.id === from);
  const b = KITCHEN_UNITS.find((u) => u.id === to);
  return !!a && !!b && a.by !== b.by;
}

export function kitchen(amount: number, from: string, to: string, food: KitchenFood | null): number {
  const a = KITCHEN_UNITS.find((u) => u.id === from);
  const b = KITCHEN_UNITS.find((u) => u.id === to);
  if (!a || !b) throw new Error('Choose a unit.');
  let base = a.to(amount); // mL or g
  if (a.by !== b.by) {
    if (!food) throw new Error('Choose the food: a cup of flour and a cup of honey weigh very differently.');
    base = a.by === 'volume' ? base * gramsPerMl(food) : base / gramsPerMl(food);
  }
  return b.from(base);
}
