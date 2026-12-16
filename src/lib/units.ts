/**
 * Weights and volumes for bug-out (user decision 2026-11-20): stored metric
 * (grams, milliliters), shown in US units first with metric beside them.
 * The constants are exact US customary definitions (NIST), the same ones the
 * backend uses in src-tauri/src/units.
 */
export const G_PER_OZ = 28.349523125;
export const G_PER_LB = 453.59237;
export const ML_PER_FL_OZ = 29.5735295625;
export const ML_PER_CUP = 236.5882365; // 8 US fluid ounces
export const ML_PER_QUART = 946.352946;
export const ML_PER_GALLON = 3785.411784;

export type WeightUnit = 'oz' | 'lb' | 'g' | 'kg';
export type VolumeUnit = 'cup' | 'qt' | 'gal' | 'ml' | 'l';

export const WEIGHT_UNITS: [WeightUnit, string][] = [['oz', 'ounces (oz)'], ['lb', 'pounds (lb)'], ['g', 'grams (g)'], ['kg', 'kilograms (kg)']];
export const VOLUME_UNITS: [VolumeUnit, string][] = [['cup', 'cups'], ['qt', 'quarts (qt)'], ['gal', 'gallons (gal)'], ['ml', 'milliliters (mL)'], ['l', 'liters (L)']];

const G: Record<WeightUnit, number> = { oz: G_PER_OZ, lb: G_PER_LB, g: 1, kg: 1000 };
const ML: Record<VolumeUnit, number> = { cup: ML_PER_CUP, qt: ML_PER_QUART, gal: ML_PER_GALLON, ml: 1, l: 1000 };

export const toGrams = (n: number, u: WeightUnit) => n * G[u];
export const fromGrams = (g: number, u: WeightUnit) => g / G[u];
export const toMl = (n: number, u: VolumeUnit) => n * ML[u];
export const fromMl = (ml: number, u: VolumeUnit) => ml / ML[u];

const r = (n: number, d: number) => Number(n.toFixed(d)).toLocaleString('en-US', { maximumFractionDigits: d });

/** "5 lb 4 oz (2.38 kg)": US first, metric beside it. Under a pound: "6.2 oz (176 g)". */
export function weightText(g: number | null | undefined): string {
  if (g == null) return 'no weight';
  const totalOz = g / G_PER_OZ;
  const metric = g >= 1000 ? `${r(g / 1000, 2)} kg` : `${r(g, 0)} g`;
  if (totalOz < 16) return `${r(totalOz, 1)} oz (${metric})`;
  const lb = Math.floor(totalOz / 16);
  const oz = totalOz - lb * 16;
  return `${lb.toLocaleString('en-US')} lb${oz >= 0.05 ? ` ${r(oz, 1)} oz` : ''} (${metric})`;
}

/** "1 gal (3.79 L)", "2 cups (473 mL)". */
export function volumeText(ml: number | null | undefined): string {
  if (ml == null) return '';
  const metric = ml >= 1000 ? `${r(ml / 1000, 2)} L` : `${r(ml, 0)} mL`;
  if (ml >= ML_PER_GALLON) return `${r(ml / ML_PER_GALLON, 2)} gal (${metric})`;
  if (ml >= ML_PER_QUART) return `${r(ml / ML_PER_QUART, 2)} qt (${metric})`;
  return `${r(ml / ML_PER_CUP, 2)} cups (${metric})`;
}
