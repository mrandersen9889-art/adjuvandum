/**
 * A fake of Inventory › Water for the screen tests. The real counting, refresh dates and the
 * agreement with Readiness and the reports are tested in Rust (src-tauri/src/inventory/water.rs).
 */
import type { AddWater, WaterGroup, WaterSourceInput, WaterView } from '../src/lib/api';

const CONTAINERS: [string, number][] = [['1-gallon jug', 1], ['5-gallon jug', 5], ['55-gallon drum', 55]];

export function waterFake(placeOf: (id: string | null) => string | null) {
  const groups: WaterGroup[] = [];
  const sources: WaterView['sources'] = [];
  let n = 0;
  const view = (): WaterView => {
    const stored = groups.reduce((a, g) => a + g.gallons, 0);
    return {
      groups: structuredClone(groups), storedGal: stored, emptyGal: 0, people: 2, perPersonDayGal: 1, days: stored / 2, goalDays: 14, goalGal: 28,
      unknown: groups.filter((g) => g.gallonsEach == null).length, due: groups.filter((g) => g.due).length, sources: structuredClone(sources),
      containers: CONTAINERS, sourceKinds: [['rain', 'Rain barrel or rain catchment'], ['well', 'Well']],
    };
  };
  return {
    waterView: async () => view(),
    waterAdd: async (w: AddWater) => {
      const size = CONTAINERS.find(([c]) => c === w.container)?.[1] ?? w.sizeGal;
      if (!size) throw 'How many gallons does each container hold?';
      const each = w.filledEach ?? size;
      groups.push({
        lotId: `w-${++n}`, productId: 'p-w', name: `Water, ${w.container}`, container: w.container, locationId: w.locationId, place: placeOf(w.locationId),
        containers: w.count, capacityEach: size, gallonsEach: each, gallons: each * w.count, sealed: w.sealed, filledOn: w.on,
        refreshBy: w.sealed ? (w.printedDate ?? null) : '2027-05-30', due: false,
      });
      return `w-${n}`;
    },
    waterRefilled: async (lot: string) => {
      const g = groups.find((x) => x.lotId === lot)!;
      Object.assign(g, { gallonsEach: g.capacityEach, gallons: (g.capacityEach ?? 0) * g.containers, due: false, refreshBy: '2027-05-30' });
    },
    waterSetFilled: async (lot: string, each: number) => {
      const g = groups.find((x) => x.lotId === lot)!;
      if (each > (g.capacityEach ?? each)) throw `Between 0 and ${g.capacityEach} gallons each.`;
      Object.assign(g, { gallonsEach: each, gallons: each * g.containers });
    },
    waterSourceSave: async (_id: string | null, s: WaterSourceInput) => {
      sources.push({ id: `s-${++n}`, name: s.name, kind: s.kind, kindLabel: s.kind === 'rain' ? 'Rain barrel or rain catchment' : 'Well', place: s.place ?? null, capacityGal: s.capacityGal ?? null, treat: s.treat, notes: s.notes ?? null });
      return `s-${n}`;
    },
    waterSourceDelete: async (id: string) => {
      sources.splice(sources.findIndex((s) => s.id === id), 1);
    },
    /** For tests: water due to be refreshed. */
    _waterDue: (lot: string) => {
      groups.find((x) => x.lotId === lot)!.due = true;
    },
  };
}
