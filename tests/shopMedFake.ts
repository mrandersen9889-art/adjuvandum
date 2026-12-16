/**
 * Batch C in memory: stores and vendors, the stockpile's shopping list with
 * the spending split, trips into stock, the pantry figure, and medicines with
 * the same red/yellow rules as src-tauri/src/medicine (checked there).
 */
import type { DoseGuide, DosingReference, MedInput, MedPlan, ShopLine, ShopList, Store, StoreInput, TierShare, TripInput, TripSummary, VendorKind } from '../src/lib/api';

type Prod = { id: string; name: string; categoryId: string; critical?: boolean; attributes?: Record<string, unknown> | null; lots: { onHand: number }[] };
type Who = { id: string; name: string };

export function shopMedFake(products: () => Prod[], people: () => Who[], addLot: (productId: string, quantity: number, expiresOn: string | null) => void) {
  let n = 0;
  const kinds: VendorKind[] = [
    { kind: 'Grocery store', carries: 'Food, water, basic medicine and household goods.', examples: ['Hy-Vee', 'Walmart'] },
    { kind: 'Pharmacy', carries: 'Prescriptions and over-the-counter medicine.', examples: ['Walgreens', 'CVS Pharmacy'] },
    { kind: 'Other', carries: 'Anything else.', examples: [] },
  ];
  const stores: (Store & { deleted?: boolean })[] = [];
  const vendor: Record<string, { vendorKind: string | null; storeIds: string[] }> = {};
  let custom: TierShare[] | null = null;
  let pantry: number | null = null;
  const trips: TripSummary[] = [];
  const meds: (MedInput & { id: string })[] = [];
  const onHand = (p: Prod) => p.lots.reduce((a, l) => a + l.onHand, 0);
  const tierOf = (p: Prod) => (p.categoryId === 'cat3' ? 2 : 1);

  /** Lines added by hand (audit A1). */
  const added: { id: string; productId: string | null; title: string; amount: number | null; unit: string; why: string | null }[] = [];
  function lines(): ShopLine[] {
    return products()
      .filter((p) => p.critical && onHand(p) < 2)
      .map((p) => ({
        key: `restock:${p.id}`, title: p.name, amount: null, unit: 'each', why: `${p.name}: below what to hold.`, kind: 'restock' as const, urgent: onHand(p) === 0,
        tier: tierOf(p), productId: p.id, category: p.categoryId === 'cat2' ? 'Medicine and Medical Supplies' : p.categoryId === 'cat3' ? 'Utilities' : 'Food and Water',
        vendorKind: vendor[p.id]?.vendorKind ?? null, stores: (vendor[p.id]?.storeIds ?? []).map((s) => stores.find((x) => x.id === s)!.name),
        unitPriceCents: 500, estCents: 500,
      }))
      .sort((a, b) => a.tier - b.tier);
  }
  function defaultSplit(l: ShopLine[]): TierShare[] {
    const t = [1, 2, 3, 4, 5].map((tier) => l.filter((x) => x.tier === tier).length);
    const total = t.reduce((a, b) => a + b, 0) || 1;
    const out = t.map((c, i) => ({ tier: i + 1, pct: Math.round((c / total) * 100) })).filter((s) => s.pct > 0);
    return out.length ? out : [{ tier: 1, pct: 100 }];
  }

  function view(today: string): MedPlan[] {
    const all = meds.map((m) => {
      const p = products().find((x) => x.id === m.productId)!;
      const upp = Number(p.attributes?.units_per_package) || 1;
      const kind = (p.attributes?.kind as MedPlan['kind']) ?? 'otc';
      const active = (!m.startOn || m.startOn <= today) && (!m.stopOn || m.stopOn >= today);
      const perDay = m.dose && !m.asNeeded && m.times.length ? m.dose * m.times.length : null;
      return { ...structuredClone(m), product: p.name, person: people().find((x) => x.id === m.personId)?.name ?? 'Shared', kind, strength: null, activeIngredient: null,
        active, unitsPerDose: m.dose, perDay, onHand: onHand(p) * upp, daysLeft: null as number | null, status: 'unknown' as MedPlan['status'], statusNote: '' };
    });
    for (const m of all) {
      if (!m.active) { m.status = 'ok'; m.statusNote = 'Stopped.'; continue; }
      const daily = all.filter((x) => x.productId === m.productId && x.active && x.perDay).reduce((a, x) => a + (x.perDay ?? 0), 0);
      m.daysLeft = m.perDay && daily ? m.onHand / daily : null;
      const d = m.daysLeft;
      if (d !== null && m.kind === 'prescription' && d < 7) [m.status, m.statusNote] = ['critical', `${d} days left: refill now; refills take time.`];
      else if (d !== null && d <= 30) [m.status, m.statusNote] = ['caution', `${d} days left.`];
      else if (d !== null) [m.status, m.statusNote] = ['ok', `${d} days left.`];
      else if (m.asNeeded) [m.status, m.statusNote] = ['ok', 'As needed.'];
      else [m.status, m.statusNote] = ['unknown', 'Set the dose and times to see days left.'];
    }
    return all;
  }

  const acet: DoseGuide = {
    key: 'acetaminophen', name: 'Acetaminophen (paracetamol)', purpose: 'Pain reliever and fever reducer', adult: 'Adults: 650 to 1,000 mg every 4 to 6 hours.',
    childRule: 'About 15 mg per kg every 4 to 6 hours.', childStrength: 'Liquid: 160 mg per 5 mL.', forPerson: null, chosenBy: null,
    under2: 'Published (AAP) from 6 pounds, by weight.', cautions: [], table: [['24 to 35 lb (2 to 3 years)', '5 mL (160 mg)']],
    sources: [{ title: 'Acetaminophen Dosing Table for Fever and Pain', org: 'American Academy of Pediatrics', country: 'United States', url: 'https://www.healthychildren.org/' }],
  };

  return {
    vendorKinds: async () => structuredClone(kinds),
    stores: async () => stores.filter((s) => !s.deleted).map((s) => ({ ...s, products: Object.values(vendor).filter((v) => v.storeIds.includes(s.id)).length })),
    saveStore: async (id: string | null, s: StoreInput) => {
      if (!s.name.trim()) throw 'A store needs a name.';
      if (stores.some((x) => !x.deleted && x.id !== id && x.name.toLowerCase() === s.name.trim().toLowerCase())) throw `"${s.name.trim()}" is already a store.`;
      if (id) { Object.assign(stores.find((x) => x.id === id)!, s); return id; }
      const nid = `store${++n}`;
      stores.push({ id: nid, ...s, name: s.name.trim(), products: 0 });
      return nid;
    },
    deleteStore: async (id: string) => { stores.find((x) => x.id === id)!.deleted = true; for (const v of Object.values(vendor)) v.storeIds = v.storeIds.filter((x) => x !== id); },
    productVendor: async (id: string) => structuredClone(vendor[id] ?? { vendorKind: null, storeIds: [] }),
    setProductVendor: async (id: string, vendorKind: string | null, storeIds: string[]) => { vendor[id] = { vendorKind, storeIds: [...storeIds] }; },
    shoppingList: async (): Promise<ShopList> => {
      const l = [
        ...lines(),
        ...added.filter((a) => !lines().some((x) => x.productId === a.productId)).map((a) => ({
          key: `added:${a.id}`, title: a.title, amount: a.amount, unit: a.unit, why: a.why ? `Added by hand, from ${a.why}.` : 'Added by hand.', kind: 'added' as const, urgent: false,
          tier: 1, productId: a.productId, category: 'Food and Water', vendorKind: null, stores: [], unitPriceCents: null, estCents: null,
        })),
      ];
      const d = defaultSplit(l);
      return { today: '2026-11-24', lines: l, split: custom ?? d, defaultSplit: d, splitIsCustom: !!custom, splitBasis: 'From your list: each tier\'s share of its estimated cost.', pantryDays: pantry };
    },
    shopAdd: async (productId: string | null, title: string, amount: number | null, unit: string, why: string | null) => {
      const id = `add-${added.length + 1}`;
      added.push({ id, productId, title, amount, unit, why });
      return id;
    },
    shopRemoveAdded: async (id: string) => {
      added.splice(added.findIndex((a) => a.id === id), 1);
    },
    saveShopSplit: async (s: TierShare[] | null) => {
      if (s && Math.abs(s.reduce((a, x) => a + x.pct, 0) - 100) > 0.5) throw 'The shares must add up to 100%.';
      custom = s ? structuredClone(s) : null;
    },
    finishTrip: async (t: TripInput) => {
      if (!t.lines.length) throw 'Nothing was checked off on this trip.';
      const toFinish: string[] = [];
      for (const l of t.lines) {
        addLot(l.productId, l.quantity, l.expiresOn);
        const p = products().find((x) => x.id === l.productId)!;
        if (!l.expiresOn && p.categoryId !== 'cat3') toFinish.push(p.name);
      }
      const spent = t.lines.reduce((a, l) => a + (l.costCents ?? 0), 0);
      trips.unshift({ id: `trip${++n}`, tripDate: t.tripDate, store: t.store, budgetCents: t.budgetCents, spentCents: spent, items: t.lines.length, byTier: [[1, spent]] });
      return { tripId: trips[0].id, lots: t.lines.length, toFinish };
    },
    shoppingTrips: async () => structuredClone(trips),
    pantryDays: async () => pantry,
    setPantryDays: async (d: number | null) => { if (d !== null && d < 0) throw 'Pantry days should be between 0 and 3,650.'; pantry = d; },
    medicines: async () => view('2026-11-24'),
    saveMedicine: async (id: string | null, m: MedInput) => {
      if (m.dose !== null && !(m.dose > 0)) throw 'A dose must be more than zero.';
      if (id) { Object.assign(meds.find((x) => x.id === id)!, structuredClone(m)); return id; }
      const nid = `med${++n}`;
      meds.push({ id: nid, ...structuredClone(m) });
      return nid;
    },
    deleteMedicine: async (id: string) => { meds.splice(meds.findIndex((x) => x.id === id), 1); },
    dosingFor: async (id: string): Promise<DoseGuide[]> => {
      const m = meds.find((x) => x.id === id)!;
      const p = products().find((x) => x.id === m.productId)!;
      return /tylenol|acetaminophen/i.test(p.name) ? [{ ...acet, forPerson: '5 mL (160 mg)', chosenBy: 'By weight: 30 lb' }] : [];
    },
    dosingReference: async (): Promise<DosingReference> => ({
      about: 'Dosing references, only published figures.', oldRules: 'Clark\'s and Young\'s rules are history only.',
      never: [['A fever in a baby under 12 weeks old is an emergency.', acet.sources[0]]], guides: [acet],
    }),
  };
}
