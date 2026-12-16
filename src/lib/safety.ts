/**
 * Safety gates on the screen side. The backend checks the same rules and
 * refuses anything that skips them (src-tauri/src/knowledge/safety.rs); the
 * screen shows them first so the person knows what's needed and why.
 */
import type { Gates, SafetyAck } from './api';

export const MUSHROOM_STEPS = [
  { key: 'sporePrint', label: 'Spore print taken, and its color matches' },
  { key: 'baseCup', label: 'Base dug up and checked for a cup (volva)' },
  { key: 'crossSection', label: 'Cut in cross-section and checked' },
  { key: 'habitat', label: 'Habitat and what it grows on match' },
] as const;

export const NEVER_PROOF = 'Photos are never proof of identity.';
export const NEVER_SAFE = 'The app never confirms a plant or mushroom as safe.';

export function newAck(): SafetyAck {
  return {
    lookAlikeSeen: false,
    notForaged: false,
    mushroom: { sporePrint: false, sporePrintColor: '', baseCup: false, crossSection: false, habitat: false },
  };
}

export function mushroomComplete(a: SafetyAck): boolean {
  const m = a.mushroom;
  return m.sporePrint && m.baseCup && m.crossSection && m.habitat && !!m.sporePrintColor?.trim();
}

/**
 * What is still needed before a plant or fungus can be stocked.
 * (Finds have their own rules: see FindForm.)
 */
export function stockProblems(g: Gates | null, a: SafetyAck): string[] {
  if (!g) return [];
  const out: string[] = [];
  if (g.dangerous) out.push(`${g.name} is kept for identification only and can't be stocked.`);
  if (g.lookAlike && !a.lookAlikeSeen) out.push('Read the look-alike warning and confirm you have seen it.');
  if (g.fungus && !mushroomComplete(a)) out.push('Complete every step of the mushroom identification checklist, including the spore print color.');
  if (g.carrotFamily && !a.notForaged) out.push('Carrot-family plants can be logged only as bought or garden-grown, never foraged.');
  return out;
}
