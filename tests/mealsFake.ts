/**
 * A fake of Inventory › Meals for the screen tests. The real measuring, nutrition, stock taking
 * and the 2/3 check are tested in Rust (src-tauri/src/inventory/meals.rs).
 */
import type { LoggedMeal, MealInput, MealLogInput, MealPart, MealPlate, MealStretch, MealsView, SavedMeal } from '../src/lib/api';

// One can of beans: 1 cup a serving, 5 servings, 220 kcal a serving; two cans on hand.
const BEANS = { productId: 'beans', name: 'Black beans', units: ['serving', 'cup', 'tbsp', 'tsp', 'fl oz', 'g', 'oz', 'container'], labelServing: '1 cup (250 g)', servingsPerContainer: 5, container: 'can', onHand: 2, missing: null };
const PEOPLE: [string, string][] = [['p1', 'Ann'], ['p2', 'Bo']];
const NEED = 2000;

function servings(p: MealPart): number {
  return ({ serving: 1, cup: 1, tbsp: 1 / 16, container: 5 } as Record<string, number>)[p.unit] * p.amount;
}

export function mealsFake() {
  const saved: SavedMeal[] = [];
  const logs: { id: string; name: string; slot: string; on: string; kcal: number; who: { personId: string; share: number }[]; guests: number; taken: number; parts: MealPart[]; notes: string | null; mealId: string | null }[] = [];
  let onHand = BEANS.onHand;
  let n = 0;
  const plateOf = (parts: MealPart[], ids: string[]): MealPlate => {
    const s = parts.reduce((a, p) => a + servings(p), 0);
    const people = (ids.length ? PEOPLE.filter(([id]) => ids.includes(id)) : PEOPLE).map(([personId, name]) => ({ personId, name, shares: [['calories', (220 * s) / NEED]] as [string, number][], cannotEat: [], noNeeds: false }));
    return {
      parts: parts.map((p) => ({ ...p, name: BEANS.name, servings: servings(p), labelServing: BEANS.labelServing, servingsPerContainer: 5, portionsPerContainer: 5 / servings(p), container: 'can', onHandContainers: onHand, platesFromStock: (onHand * 5) / servings(p) })),
      nutrients: [{ key: 'calories', name: 'Calories', unit: 'kcal', amount: 220 * s, complete: true, missing: [] }],
      people, needsHeat: [], waterFloz: 0, platesFromStock: (onHand * 5) / s,
    };
  };
  const view = (date: string): MealsView => {
    const today = logs.filter((l) => l.on === date);
    return {
      foods: [{ ...BEANS, onHand }], saved: structuredClone(saved), people: PEOPLE, slots: [['breakfast', 'Breakfast'], ['lunch', 'Lunch'], ['supper', 'Supper'], ['snack', 'Snack']],
      day: {
        date, floor: 2 / 3,
        meals: today.map((l) => ({ id: l.id, name: l.name, slot: l.slot, plates: l.who.reduce((a, w) => a + w.share, 0) + l.guests, who: l.who.map((w) => PEOPLE.find(([id]) => id === w.personId)![1]), guests: l.guests, kcalPerPlate: l.kcal })),
        people: PEOPLE.map(([personId, name]) => {
          const mine = today.flatMap((l) => l.who.filter((w) => w.personId === personId).map((w) => w.share * l.kcal));
          const kcal = mine.reduce((a, b) => a + b, 0);
          return { personId, name, kcal, proteinG: 0, needKcal: NEED, needProteinG: 50, share: kcal / NEED, underFloor: kcal / NEED < 2 / 3, meals: mine.length };
        }),
      },
    };
  };
  async function logIt(l: MealLogInput) {
    const s = l.parts.reduce((a, p) => a + servings(p), 0);
    const plates = l.plates.reduce((a, p) => a + p.share, 0) + l.guests;
    const taken = (s * plates) / 5;
    if (taken > onHand + 1e-9) throw `Not enough Black beans: ${onHand} can on hand, the meal takes ${taken}.`;
    onHand -= taken;
    logs.push({ id: `l-${++n}`, name: l.name, slot: l.slot, on: l.eatenOn, kcal: 220 * s, who: l.plates, guests: l.guests, taken, parts: l.parts, notes: l.notes ?? null, mealId: l.mealId });
    return `l-${n}`;
  }
  function undoIt(id: string) {
    const i = logs.findIndex((l) => l.id === id);
    const [old] = logs.splice(i, 1);
    onHand += old.taken;
    return { i, old };
  }
  return {
    mealsView: async (date: string) => view(date),
    mealPreview: async (parts: MealPart[], ids: string[]) => plateOf(parts, ids),
    mealSave: async (id: string | null, m: MealInput) => {
      const kcal = 220 * m.parts.reduce((a, p) => a + servings(p), 0);
      const row: SavedMeal = { id: id ?? `m-${++n}`, name: m.name, notes: m.notes ?? null, personIds: m.personIds, parts: m.parts, kcal, platesFromStock: plateOf(m.parts, []).platesFromStock, problem: null };
      const i = saved.findIndex((s) => s.id === row.id);
      if (i >= 0) saved[i] = row;
      else saved.push(row);
      return row.id;
    },
    mealDelete: async (id: string) => void saved.splice(saved.findIndex((s) => s.id === id), 1),
    mealLog: async (l: MealLogInput) => logIt(l),
    mealUndo: async (id: string) => void undoIt(id),
    mealLogged: async (id: string): Promise<LoggedMeal> => {
      const l = logs.find((x) => x.id === id);
      if (!l) throw 'That meal is no longer logged.';
      return { id: l.id, mealId: l.mealId, name: l.name, eatenOn: l.on, slot: l.slot, parts: structuredClone(l.parts), plates: structuredClone(l.who), guests: l.guests, notes: l.notes, cooking: null };
    },
    mealModify: async (id: string, input: MealLogInput) => {
      // Undo and log in one step: if the new one cannot be logged, the old stays.
      const { i, old } = undoIt(id);
      try {
        return await logIt(input);
      } catch (e) {
        onHand -= old.taken;
        logs.splice(i, 0, old);
        throw e;
      }
    },
    mealsWeek: async (): Promise<MealStretch> => {
      const end = new Date();
      const dates = Array.from({ length: 7 }, (_, k) => {
        const d = new Date(end);
        d.setDate(end.getDate() - (6 - k));
        return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      });
      const people = PEOPLE.map(([personId, name]) => {
        const days = dates.map((d) => {
          const mine = logs.filter((l) => l.on === d).flatMap((l) => l.who.filter((w) => w.personId === personId).map((w) => w.share * l.kcal));
          if (!mine.length) return null;
          const kcal = mine.reduce((a, b) => a + b, 0);
          return { kcal, share: kcal / NEED, underFloor: kcal / NEED < 2 / 3 };
        });
        return { personId, name, days, daysLogged: days.filter(Boolean).length, daysUnder: days.filter((x) => x?.underFloor).length, averageShare: null };
      });
      return { from: dates[0], to: dates[6], dates, people, daysLogged: new Set(logs.filter((l) => dates.includes(l.on)).map((l) => l.on)).size, floor: 2 / 3 };
    },
  };
}
