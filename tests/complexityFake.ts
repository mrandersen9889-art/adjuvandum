/**
 * Batch H in memory: household systems with the same cascade rules as
 * complexity/mod.rs (checked in src-tauri), and hazard triggers.
 */
import { NEED_KINDS, type Cascade, type HazardTrigger, type HouseholdSystem, type SystemInput, type SystemNeed, type TriggerInput } from '../src/lib/api';

type Prod = { id: string; name: string; lots: { onHand: number }[] };
type Who = { id: string; name: string };

export function complexityFake(people: () => Who[], products: () => Prod[], plans: () => { id: string; title: string }[]) {
  let n = 0;
  const sys = (id: string, name: string, needs: SystemNeed[], vital = false): { id: string } & SystemInput => ({ id, name, needs, backups: [], vital, notes: null });
  const systems = [
    sys('s1', 'Refrigerator and freezer', [{ kind: 'power', ref: null }], true),
    sys('s2', 'Phone charging', [{ kind: 'power', ref: null }]),
    sys('s3', 'Cell phones', [{ kind: 'cell', ref: null }, { kind: 'system', ref: 's2' }], true),
  ];
  const triggers: HazardTrigger[] = [
    { id: 't1', hazard: 'Flooding', watch: 'The river gauge nearest home', line: null, action: null, planId: null, plan: null, set: false },
    { id: 't2', hazard: 'High wind', watch: 'National Weather Service wind advisories and warnings', line: null, action: null, planId: null, plan: null, set: false },
  ];
  const label = (k: string) => NEED_KINDS.find(([x]) => x === k)?.[1] ?? k;
  const needText = (x: SystemNeed) =>
    x.kind === 'person' ? people().find((p) => p.id === x.ref)?.name ?? 'someone' : x.kind === 'system' ? systems.find((s) => s.id === x.ref)?.name ?? '' : label(x.kind);
  const onHand = (id: string) => products().find((p) => p.id === id)?.lots.reduce((a, l) => a + l.onHand, 0) ?? 0;
  const view = (): HouseholdSystem[] =>
    systems.map((s) => ({
      ...structuredClone(s),
      needsText: s.needs.map(needText),
      backupsText: s.backups.map((b) => {
        const p = b.productId ? products().find((x) => x.id === b.productId) : null;
        const usable = b.productId ? onHand(b.productId) > 0 : !!b.note;
        return { covers: b.covers, text: [p?.name, b.note].filter(Boolean).join(': '), usable };
      }),
    }));
  function cascade(failed: SystemNeed): Cascade {
    const v = view();
    const down = new Map<string, number>();
    const fails: Cascade['fails'] = [];
    const covered = new Map<string, string>();
    for (let round = 1; ; round++) {
      const fresh: [HouseholdSystem, string][] = [];
      for (const s of v.filter((s) => !down.has(s.id))) {
        const hit = s.needs.filter((x) => (x.kind === 'system' ? down.has(x.ref ?? '') : x.kind === failed.kind && x.ref === failed.ref));
        const open = hit.filter((x) => {
          const b = s.backupsText.find((b) => b.covers === x.kind && b.usable);
          if (b && !covered.has(s.name)) covered.set(s.name, b.text);
          return !b;
        });
        if (open.length) fresh.push([s, `it needs ${needText(open[0].kind === 'system' ? open[0] : failed)}`]);
      }
      if (!fresh.length) break;
      for (const [s, because] of fresh) {
        covered.delete(s.name);
        down.set(s.id, round);
        fails.push({ system: s.name, vital: s.vital, round, because });
      }
    }
    return { input: needText(failed), need: failed, fails, covered: [...covered].map(([system, by]) => ({ system, by })), depth: Math.max(0, ...fails.map((f) => f.round)) };
  }
  return {
    householdSystems: async () => view(),
    saveHouseholdSystem: async (id: string | null, s: SystemInput) => {
      if (!s.name.trim()) throw 'Name the system, such as "Furnace".';
      if (s.needs.some((x) => (x.kind === 'person' || x.kind === 'system') && !x.ref)) throw 'Choose what it needs.';
      const clean = { ...structuredClone(s), name: s.name.trim(), backups: s.backups.filter((b) => b.productId || b.note?.trim()) };
      if (id) Object.assign(systems.find((x) => x.id === id)!, clean);
      else systems.push({ ...clean, id: (id = `sys-${++n}`) });
      return id;
    },
    deleteHouseholdSystem: async (id: string) => void systems.splice(systems.findIndex((s) => s.id === id), 1),
    cascades: async () => {
      const kinds = NEED_KINDS.map(([k]) => k).filter((k) => k !== 'person' && k !== 'system' && systems.some((s) => s.needs.some((x) => x.kind === k)));
      const who = [...new Set(systems.flatMap((s) => s.needs.filter((x) => x.kind === 'person').map((x) => x.ref!)))];
      return [...kinds.map((k) => cascade({ kind: k, ref: null })), ...who.map((p) => cascade({ kind: 'person', ref: p }))].sort((a, b) => b.fails.length - a.fails.length || b.depth - a.depth);
    },
    hazardTriggers: async () => structuredClone(triggers),
    saveHazardTrigger: async (id: string | null, t: TriggerInput) => {
      if (!t.hazard.trim()) throw 'Name the hazard, such as "Flooding".';
      const row: HazardTrigger = { ...t, id: id ?? `tg-${++n}`, plan: plans().find((p) => p.id === t.planId)?.title ?? null, set: !!(t.line && t.action) };
      const i = triggers.findIndex((x) => x.id === id);
      if (i >= 0) triggers[i] = row;
      else triggers.push(row);
      return row.id;
    },
    deleteHazardTrigger: async (id: string) => void triggers.splice(triggers.findIndex((t) => t.id === id), 1),
  };
}
