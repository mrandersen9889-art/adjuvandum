/**
 * Bug-out part A in memory: weights, grab marks, kits and carry capacity.
 * The arithmetic (densities, limits, loads, the weighed bag winning) is
 * checked in src-tauri (bugout/tests.rs); this lets the screens be tested.
 * `pack` stands in for a Move into a kit's location.
 */
import startover from '../data/reference/startover.json';
import type { GrabTier, BugoutView, CarryInput, Evacuation, GrabInput, Kit, KitInput, Marked, ProductBugout, SavedEvac, WeightInput } from '../src/lib/api';

const G_PER_LB = 453.59237;
type P = { id: string; name: string; weightLb?: number | null; ageYears?: number | null };
type Prod = { id: string; name: string; unit?: string | null };

export function bugoutFake(people: () => P[], products: () => Prod[]) {
  let n = 0;
  const weights = new Map<string, WeightInput>();
  const grabs = new Map<string, GrabInput>();
  let papersOn: string | null = null;
  let homeZip: string | null = null;
  let currentZip: string | null = null;
  type FakeSpot = { label: string; lat: number; lon: number; kind: string; country: string; region: string | null };
  let here: FakeSpot | null = null;
  const SPOTS: (FakeSpot & { code: string })[] = [
    { code: '68102', label: 'ZIP 68102 (Omaha, NE)', lat: 41.2627, lon: -96.0535, kind: 'postal', country: 'US', region: null },
    { code: 'T0A 0A0', label: 'T0A 0A0 (Abee, Alberta, Canada)', lat: 54.1958, lon: -113.1506, kind: 'postal', country: 'CA', region: 'CA-AB' },
    { code: 'FREMONT', label: 'Fremont, Nebraska, United States', lat: 41.4333, lon: -96.4981, kind: 'town', country: 'US', region: 'US-NE' },
  ];
  const spotNow = () => here ?? (homeZip ? SPOTS.find((x) => x.code === homeZip) ?? null : null);
  function reach(zip: string, rangeMiles: number) {
    const dirs = ['N', 'NE', 'E', 'SE', 'S', 'SW', 'W', 'NW'];
    return {
      zip, lat: 41.2615, lon: -95.9325, rangeMiles, circuity: 1.25, mapGuideId, near: 'In Omaha, Nebraska, United States',
      directions: dirs.map((dir) => ({
        dir,
        town: dir === 'W' ? { name: 'Kearney', state: 'NE', country: 'US', lat: 40.70107, lon: -99.08173, pop: 34000, straightMiles: 169, roadMiles: 211, small: false, size: 2, sizeLabel: 'Town', suburbOf: null } : dir === 'N' ? null
          : { name: `Town ${dir}`, state: 'IA', country: 'US', lat: 42, lon: -94, pop: 12000, straightMiles: 100, roadMiles: 125, small: false, size: 3, sizeLabel: 'City', suburbOf: dir === 'SE' ? 'Kansas City, MO-KS' : null },
      })),
    };
  }
  const PLACES = [
    { town: 'Omaha', state: 'NE', zip: '68102', miles: 0.5 },
    { town: 'Bennington', state: 'NE', zip: '68007', miles: 0.5 },
    { town: 'Denver', state: 'CO', zip: '80202', miles: 0.5 },
    { town: 'Springfield', state: 'IL', zip: '62701', miles: 0.5 },
    { town: 'Springfield', state: 'MO', zip: '65806', miles: 0.5 },
  ];
  let mapGuideId = 'no-guide';
  const carry = new Map<string, CarryInput>();
  const kits: Kit[] = [];
  // Kept Bug-Out Test runs (audit D2), newest first.
  const runs: { saved: SavedEvac; e: Evacuation }[] = [];
  const keep = (e: Evacuation): Evacuation => {
    const firstOut = (ls: Evacuation['lines']) => Math.min(...ls.map((l) => l.days ?? Infinity));
    runs.unshift({ saved: { id: `run-${++n}`, mode: e.mode, runOn: '2026-12-15', runAt: '2026-12-15T12:00:00Z', nowDays: firstOut(e.lines), readyDays: firstOut(e.ready.lines), nowFirst: 'Food, day 2', readyFirst: 'Food, day 2', headline: e.headline, readyHeadline: e.ready.headline }, e });
    return e;
  };
  const vehicles: { locationId: string; name: string; mpg: number | null; tankGal: number | null; fuelType: string; fill: number }[] = [];
  let targets: { first: number | null; then: number | null; ifTime: number | null } = { first: null, then: null, ifTime: null };
  const KINDS: [string, string, string, number | null][] = [
    ['go_bag', 'Personal go-bag', 'Keep one person going while leaving on foot or by public transit.', 3],
    ['child', 'Infant and child kit', "What small children need that adults' bags don't hold.", 3],
    ['start_over', 'Start-over kit', 'Rebuild after losing the home.', 30],
  ];
  const ABILITIES: [string, string, number][] = [['none', "Can't carry", 0], ['light', 'Light', 7.5], ['normal', 'Normal', 15], ['strong', 'Strong', 30]];
  const unitW = (id: string) => {
    const w = weights.get(id);
    if (!w) return null;
    return w.weightG ?? (w.volumeMl != null ? w.volumeMl * (w.densityGMl ?? 1) : null);
  };
  const nameOf = (id: string | null) => (id ? people().find((p) => p.id === id)?.name ?? null : null);

  const view = (): BugoutView => {
    for (const k of kits) {
      k.computedG = k.items.reduce((s, i) => s + (i.weightG ?? 0), 0);
      k.unweighedItems = k.items.filter((i) => i.weightG == null).length;
      k.weightG = k.weighedG ?? k.computedG;
      // A simple stand-in for check::function_of: names with "Water" are water, the rest food.
      const fn = (n: string) => (/water/i.test(n) ? 'water' : 'food');
      const needs: [string, string][] = k.kind === 'go_bag' ? [['water', 'Water'], ['food', 'Food'], ['documents', 'Documents and cash']] : [];
      k.check = needs.map(([key, label]) => {
        const have = k.items.filter((i) => fn(i.name) === key).map((i) => i.name);
        return { key, label, have, ok: have.length > 0 };
      });
    }
    const carriers = people().map((p) => {
      const c = carry.get(p.id) ?? {};
      const ability = c.ability ?? 'normal';
      const pct = c.pct ?? ABILITIES.find((a) => a[0] === ability)![2];
      const body = p.weightLb != null ? p.weightLb * G_PER_LB : null;
      const limitG = body != null ? (body * pct) / 100 : null;
      const mine = kits.filter((k) => k.carrierId === p.id);
      const loadG = mine.reduce((s, k) => s + k.weightG, 0);
      return { personId: p.id, name: p.name, household: true, ageYears: p.ageYears ?? null, bodyWeightG: body, ability, pct, customPct: c.pct != null, limitG, carries: mine.map((k) => k.name), loadG, over: limitG != null && loadG > limitG };
    });
    const marked: Marked[] = [
      ...kits.flatMap((k) => k.items.map((i) => ({ productId: i.productId, name: i.name, how: 'packed' as const, where: k.name, quantity: i.quantity, unit: i.unit, unitWeightG: i.unitWeightG, weightG: i.weightG, tier: k.tier, grabberId: k.carrierId, grabber: k.carrier }))),
      ...[...grabs.entries()].filter(([, g]) => g.grab).map(([id, g]) => {
        const p = products().find((x) => x.id === id)!;
        return { productId: id, name: p.name, how: 'grab' as const, where: 'Pantry', quantity: 1, unit: p.unit ?? 'each', unitWeightG: unitW(id), weightG: unitW(id), tier: g.tier, grabberId: g.grabberId, grabber: nameOf(g.grabberId) };
      }),
    ];
    const uncarried = kits.filter((k) => !k.carrierId);
    return structuredClone({
      capacity: {
        carriers, totalLimitG: carriers.reduce((s, c) => s + (c.limitG ?? 0), 0), totalLoadG: carriers.reduce((s, c) => s + c.loadG, 0),
        uncarried: uncarried.map((k) => k.name), uncarriedG: uncarried.reduce((s, k) => s + k.weightG, 0),
        missingWeight: people().filter((p) => p.weightLb == null).map((p) => p.name),
      },
      kits, marked, kinds: KINDS, abilities: ABILITIES,
      liquids: [{ key: 'water', name: 'Water (and water-like drinks)', gPerMl: 1, source: 1 }, { key: 'gasoline', name: 'Gasoline', gPerMl: 0.7428, source: 2 }],
      sources: [{ n: 3, title: 'American Academy of Pediatrics, "School Backpack Safety"', url: 'https://www.healthychildren.org/' }],
      papers: { checkedOn: papersOn, dueOn: papersOn ? '2027-05-22' : null, due: papersOn == null, checklist: ['IDs for each person', 'Cash in small bills'] },
    });
  };

  return {
    bugoutView: async () => view(),
    markPapersChecked: async () => {
      papersOn = '2026-11-21';
    },
    productBugout: async (id: string): Promise<ProductBugout> => ({
      weight: weights.get(id) ?? { weightG: null, volumeMl: null, liquid: null, densityGMl: null },
      unitWeightG: unitW(id),
      grab: grabs.get(id) ?? { grab: false, tier: null, grabberId: null },
      packed: kits.flatMap((k) => k.items.filter((i) => i.productId === id).map((i) => [k.name, i.quantity] as [string, number])),
    }),
    setProductWeight: async (id: string, w: WeightInput) => {
      weights.set(id, structuredClone(w));
    },
    setGrab: async (id: string, g: GrabInput) => {
      grabs.set(id, g.grab ? structuredClone(g) : { grab: false, tier: null, grabberId: null });
    },
    saveKit: async (id: string | null, k: KitInput) => {
      const kind = KINDS.find((x) => x[0] === k.kind)!;
      const name = k.name.trim() || (k.ownerId ? `${kind[1]}: ${nameOf(k.ownerId)}` : kind[1]);
      const base = { kind: k.kind, kindLabel: kind[1], name, purpose: k.purpose ?? kind[2], days: k.days ?? kind[3], ownerId: k.ownerId, owner: nameOf(k.ownerId), carrierId: k.carrierId, carrier: nameOf(k.carrierId), keptIn: k.keptIn, keptInPath: null, tier: k.tier, notes: k.notes };
      if (id) {
        Object.assign(kits.find((x) => x.id === id)!, base);
        return id;
      }
      const kid = `kit-${++n}`;
      kits.push({ ...base, id: kid, locationId: `loc-${kid}`, items: [], computedG: 0, unweighedItems: 0, weighedG: null, weighedOn: null, weightG: 0 });
      return kid;
    },
    weighKit: async (id: string, grams: number | null) => {
      const k = kits.find((x) => x.id === id)!;
      k.weighedG = grams;
      k.weighedOn = grams == null ? null : '2026-11-20';
    },
    deleteKit: async (id: string) => {
      const i = kits.findIndex((x) => x.id === id);
      if (kits[i].items.length) throw "Move what's in the kit somewhere else first.";
      kits.splice(i, 1);
    },
    setCarry: async (id: string, c: CarryInput) => {
      carry.set(id, structuredClone(c));
    },
    vehicles: async () => {
      const best = vehicles.filter((v) => v.mpg).sort((a, b) => b.mpg! - a.mpg!)[0];
      return vehicles.map((v) => ({
        reserve: 'none' as const, reserveMiles: null,
        ...v, notes: null,
        reserveGal: (v as { reserve?: string }).reserve === 'fill' && v.tankGal ? v.tankGal * (1 - v.fill) : 0, tankFuelGal: v.tankGal ? v.tankGal * v.fill : null, cansGal: 0, elsewhereGal: 0, couldAddMiles: null, uncounted: [],
        rangeMiles: v.mpg && v.tankGal ? v.mpg * v.tankGal * v.fill : null, best: best?.locationId === v.locationId,
      }));
    },
    saveVehicle: async (locationId: string, v: { mpg: number | null; tankGal: number | null; fuelType: string; fill: number; reserve?: 'none' | 'fill' | 'miles'; reserveMiles?: number | null }) => {
      Object.assign(vehicles.find((x) => x.locationId === locationId)!, v);
    },
    addVehicle: async (name: string, v?: { mpg: number | null; tankGal: number | null; fuelType: string; fill: number; reserve?: 'none' | 'fill' | 'miles'; reserveMiles?: number | null }) => {
      const locationId = `veh-${++n}`;
      vehicles.push({ locationId, name, mpg: null, tankGal: null, fuelType: 'Gasoline', fill: 0.5, ...v });
      return locationId;
    },
    homeZip: async () => homeZip,
    // Where we are (src-tauri/src/location): a few real places stand in for the Census lists.
    findTown: async (query: string, stateCode: string | null = null) =>
      PLACES.filter((p) => p.town.toLowerCase().startsWith(query.trim().toLowerCase()) && (!stateCode || p.state === stateCode.toUpperCase()) && query.trim().length >= 2).map((p) => ({ ...p, lat: 41, lon: -96, country: 'US' })),
    zipPlace: async (zip: string) => {
      const p = PLACES.find((x) => x.zip === zip.trim());
      if (!p) throw 'That is not a ZIP code in the Census ZIP list. Check it, or find it from the town and state.';
      return { zip: p.zip, town: p.town, state: p.state, miles: 0.5 };
    },
    whereabouts: async () => {
      const place = (z: string | null) => (z ? PLACES.find((x) => x.zip === z) ?? null : null);
      const home = place(homeZip);
      const fromZip = place(currentZip);
      // A place set in Where am I now counts as current too.
      const current = fromZip ?? (here ? { town: 'Fremont', state: 'NE', zip: here.label, miles: 0 } : null);
      return {
        home: home && { ...home, miles: 0.5 }, current: current && { ...current, miles: 0.5 }, currentSince: current ? '2026-11-24' : null,
        workingZip: fromZip?.zip ?? (here ? here.label : (home?.zip ?? null)),
        working: here ?? (current ? SPOTS.find((x) => x.code === current.zip) ?? { label: `ZIP ${current.zip}`, lat: 41, lon: -96, kind: 'postal', country: 'US', region: null } : home ? SPOTS.find((x) => x.code === home.zip) ?? null : null),
      };
    },
    setHomeZip: async (zip: string) => {
      if (!PLACES.some((x) => x.zip === zip.trim())) throw 'Enter a 5-digit ZIP code from the Census ZIP list.';
      homeZip = zip.trim();
    },
    setCurrentZip: async (zip: string | null) => {
      if (zip && !PLACES.some((x) => x.zip === zip.trim())) throw 'That is not a ZIP code in the Census ZIP list. Check it, or find it from the town and state.';
      currentZip = zip ? zip.trim() : null;
      if (!zip) here = null;
    },
    /** Test helper: which Library guide the towns link to. */
    setMapGuide: (id: string) => {
      mapGuideId = id;
    },
    townsInReach: async (zip: string, rangeMiles: number) => reach(zip, rangeMiles),
    townsInReachAt: async (_lat: number, _lon: number, label: string, rangeMiles: number) => reach(label, rangeMiles),
    onFoot: async (_today: string, days: number) => reach(spotNow()?.label ?? '68102', 12.4 * days),
    /** Batch W, where am I now: a few places stand in for North America. */
    locate: async (query: string) => {
      const q = query.trim().toLowerCase();
      const hits = SPOTS.filter((x) => x.label.toLowerCase().startsWith(q) || x.label.toLowerCase().includes(`(${q}`) || x.code === q.toUpperCase());
      if (!hits.length) throw 'No town by that name. Try the first few letters, or choose its state or province on the map.';
      return structuredClone(hits.map(({ code: _c, ...x }) => x));
    },
    setLocation: async (spot: unknown) => {
      here = spot ? (JSON.parse(JSON.stringify(spot)) as typeof here) : null;
      currentZip = null;
    },
    whereNow: async () => {
      const h = spotNow();
      const home = homeZip ? SPOTS.find((x) => x.code === homeZip) ?? null : null;
      return {
        here: h, away: !!here, since: here ? '2026-11-24' : null, home,
        nearest: h ? { label: 'Fremont, Nebraska, United States', country: 'US', miles: 1.2, direction: '1.2 miles southwest of Fremont' } : null,
        postal: h ? ['68025', 1.2] : null, decimal: h ? `${h.lat.toFixed(5)}, ${h.lon.toFixed(5)}` : null, dms: h ? '41° 26′ 0″ N, 96° 29′ 53″ W' : null, usng: h ? '14T PL 54227 87570' : null,
        toHome: here && home ? { miles: 31.4, km: 50.5, direction: 'east', roadMiles: 39.3 } : null,
        meeting: [], pace: { kmPerDay: 20, milesPerDay: 12.4, setBy: 'The adults\' pace: the low end of a normal march day.', basis: 'FM 21-18, Foot Marches (1990).' }, metricToo: !!h && h.country !== 'US',
      };
    },
    naMap: async () => ({
      projection: { kind: 'albers', p1: 20, p2: 60, lat0: 40, lon0: -96, radiusKm: 6371, minX: -4000, maxY: 4000, scale: 0.1 }, width: 1000, height: 857,
      regions: [
        { id: 'US-NE', name: 'Nebraska', country: 'US', kind: 'state', d: 'M400,400L500,400L500,450L400,450Z', cx: 450, cy: 425 },
        { id: 'CA-AB', name: 'Alberta', country: 'CA', kind: 'province', d: 'M300,200L400,200L400,300L300,300Z', cx: 350, cy: 250 },
      ],
    }),
    placeAt: async (lat: number, lon: number) => ({ label: `${lat.toFixed(5)}, ${lon.toFixed(5)} (near a town)`, lat, lon, kind: 'map', country: 'US', region: null }),
    postalNear: async () => 'T0A 0A0',
    evacuationTest: async (mode: 'foot' | 'vehicle') => keep({
      mode, people: 2, kits: kits.map((k) => k.name),
      lines: [{ key: 'water', name: 'Water', days: 2, detail: '4.0 gal in the kits for 2 people' }, { key: 'food', name: 'Food', days: 1.6, detail: '8000 kcal in the kits against 5000 a day' }],
      lengths: [
        { days: 1, label: '1 day', fails: [], ok: true },
        { days: 3, label: '3 days', fails: ['Food runs out on day 2', 'Water runs out on day 3'], ok: false },
        { days: 7, label: '7 days', fails: ['Food runs out on day 2', 'Water runs out on day 3'], ok: false },
        { days: 30, label: '30 days', fails: ['Food runs out on day 2', 'Water runs out on day 3'], ok: false },
      ],
      headline: 'The kits last 1 day: Food runs out first.', overloaded: [], gaps: ['Light and power'], vehicle: null, rangeMiles: null, notes: [],
      ready: { places: [], lines: [{ key: 'water', name: 'Water', days: 2, detail: '' }, { key: 'food', name: 'Food', days: 1.6, detail: '' }], lengths: [{ days: 1, label: '1 day', fails: [], ok: true }, { days: 3, label: '3 days', fails: ['Food runs out on day 2'], ok: false }, { days: 7, label: '7 days', fails: ['Food runs out on day 2'], ok: false }, { days: 30, label: '30 days', fails: ['Food runs out on day 2'], ok: false }], headline: 'No other place is ticked for bugging out, so it is the same as leaving right now. Tick places on Locations.' },
    }),
    bugoutRuns: async () => runs.map((r) => structuredClone(r.saved)),
    bugoutRun: async (id: string) => structuredClone(runs.find((r) => r.saved.id === id)!.e),
    bugoutRunDelete: async (id: string) => void runs.splice(runs.findIndex((r) => r.saved.id === id), 1),
    bugoutStatement: async () => ({ rows: [], kits: kits.map((k) => k.name), places: [] }),
    startOver: async () => startover.lines.map((l) => ({ n: l.n, title: l.title, recommend: l.items, source: l.source, have: [], packed: false })),
    grabList: async () => ({
      rows: [
        ...kits.map((k) => ({ kind: 'kit' as const, id: k.id, name: k.name, place: null, tier: k.tier, whoId: k.carrierId, who: k.carrier, weightG: k.weighedG ?? k.items.reduce((s, i) => s + (i.weightG ?? 0), 0), contents: k.items.length })),
        ...[...grabs.entries()].filter(([, g]) => g.grab).map(([id, g]) => ({
          kind: 'item' as const, id, name: products().find((x) => x.id === id)!.name, place: 'Pantry', tier: g.tier, whoId: g.grabberId, who: nameOf(g.grabberId), weightG: unitW(id), contents: 0,
        })),
      ],
      tiers: [['first', 'Grab first', "The 5 P's: Pills, Papers, Pets, Pictures, Personal computers."], ['then', 'Then', 'Flashlight, radio, first aid, water, food.'], ['if_time', 'If time allows', 'Everything else worth taking.']] as [GrabTier, string, string][],
      targets: structuredClone(targets),
      lastDrill: null,
    }),
    sortGrab: async (rows: { kind: string; id: string; tier: GrabTier | null; whoId: string | null }[], t: typeof targets) => {
      for (const r of rows) {
        if (r.kind === 'kit') Object.assign(kits.find((k) => k.id === r.id)!, { tier: r.tier, carrierId: r.whoId, carrier: nameOf(r.whoId) });
        else Object.assign(grabs.get(r.id)!, { tier: r.tier, grabberId: r.whoId });
      }
      targets = structuredClone(t);
    },
    packOptions: async (kitId: string) => {
      const k = kits.find((x) => x.id === kitId)!;
      return products().map((p) => ({
        productId: p.id, name: p.name, category: 'Food and Water', unit: p.unit ?? 'each', unitWeightG: unitW(p.id),
        inKit: k.items.find((i) => i.productId === p.id)?.quantity ?? 0, available: 10,
      }));
    },
    packKit: async (kitId: string, lines: { productId: string; quantity: number }[]) => {
      const k = kits.find((x) => x.id === kitId)!;
      for (const l of lines) {
        k.items = k.items.filter((i) => i.productId !== l.productId);
        if (l.quantity > 0) {
          const p = products().find((x) => x.id === l.productId)!;
          const u = unitW(p.id);
          k.items.push({ productId: p.id, name: p.name, quantity: l.quantity, unit: p.unit ?? 'each', unitWeightG: u, weightG: u == null ? null : u * l.quantity });
        }
      }
      return `${k.name}: ${lines.filter((l) => l.quantity > 0).length} items packed, 0 taken out.`;
    },
    /** Test helper: as if `qty` of a product were moved into the kit. */
    pack: (kitId: string, productId: string, qty: number) => {
      const k = kits.find((x) => x.id === kitId)!;
      const p = products().find((x) => x.id === productId)!;
      const u = unitW(productId);
      k.items.push({ productId, name: p.name, quantity: qty, unit: p.unit ?? 'each', unitWeightG: u, weightG: u == null ? null : u * qty });
    },
  };
}
