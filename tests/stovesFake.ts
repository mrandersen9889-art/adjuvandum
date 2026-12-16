/**
 * A fake of Inventory › Fuel & Heating for the screen tests. The table's sources, the unit
 * conversions and Readiness's use of the household's stove are tested in Rust
 * (src-tauri/src/inventory/stoves.rs).
 */
import type { FuelDevice, FuelLine, FuelOnHand, PackInfo, SafetyBurner, SafetyReference, SafetyVerdict, Stove, StoveInput, StoveRow, StovesView } from '../src/lib/api';
import { amountIn, btu, perHour } from '../src/lib/fuelMath';

const ROWS: StoveRow[] = [
  {
    id: 'alcohol', group: 'standard', name: 'Alcohol: denatured alcohol or ethanol', fuelType: 'Alcohol', stoves: 'Spirit burners.', unitFamily: 'volume',
    energy: [{ text: 'Ethanol 29.8 MJ/kg gross', source: 'etb' }], efficiency: [], burner: null,
    fill: { amount: 100, unit: 'ml', minutes: 25, text: 'One 100 ml filling burns about 25 minutes', source: 'trangia' },
    boil: [], perLiter: null, bulk: null, cold: null, indoor: { text: 'Outdoors only.', source: 'cpsc' }, storage: null, hazards: [], pack: null,
    heat: [{ btu: 84530, per: 'gal', text: '84,530 Btu a gallon', source: 'etb' }],
  },
  {
    id: 'kerosene', group: 'standard', name: 'Kerosene', fuelType: 'Kerosene', stoves: 'Wick and pressure stoves.', unitFamily: 'volume',
    energy: [{ text: '131,675 Btu a gallon', source: 'etb' }], efficiency: [], burner: null, fill: null, boil: [], perLiter: null, bulk: null, cold: null,
    indoor: { text: 'Only heaters made for indoors.', source: 'cpsc' }, storage: null, hazards: [], pack: null,
    heat: [{ btu: 131675, per: 'gal', text: '131,675 Btu a gallon', source: 'etb' }],
  },
  {
    id: 'dung', group: 'homestead', name: 'Dried dung', fuelType: 'Other', stoves: 'Open fires.', unitFamily: 'weight',
    energy: [{ text: 'Cow dung 10 to 18 MJ/kg', source: 'energypedia' }], efficiency: [], burner: null, fill: null, boil: [], perLiter: null, bulk: null, cold: null,
    indoor: { text: 'Outdoors.', source: 'cpsc' }, storage: null, hazards: [{ text: 'Far more dioxins than wood.', source: 'energypedia' }], pack: null, heat: [],
  },
];
const SOURCES = {
  etb: { title: 'Fossil vs. Alternative Fuels', publisher: 'Engineering ToolBox', url: 'engineeringtoolbox.com', read: '2026-12-05' },
  trangia: { title: 'Spirit burner B25', publisher: 'Trangia', url: 'trangia.se', read: '2026-12-05' },
  cpsc: { title: 'Carbon Monoxide', publisher: 'U.S. Consumer Product Safety Commission', url: 'cpsc.gov', read: '2026-12-05' },
  energypedia: { title: 'Cooking with Dung', publisher: 'energypedia', url: 'energypedia.info', read: '2026-12-05' },
  kirkman: { title: 'Dietz #80 Blizzard Cold Blast Lantern', publisher: 'W.T. Kirkman Lanterns', url: 'lanternnet.com', read: '2026-12-07' },
};
const DEVICES: FuelDevice[] = [
  // Not a real product: a kerosene heater with a Low and a High, for the Stock and Use screen test only.
  {
    id: 'test_kero_heater', use: 'heat', name: 'Test kerosene heater (Low and High)', row: 'kerosene',
    settings: [{ name: 'Low', btuPerHour: null, fuelPerHour: { amount: 0.05, unit: 'gal' } }, { name: 'High', btuPerHour: null, fuelPerHour: { amount: 0.1, unit: 'gal' } }],
    fill: null, said: [], indoor: null, altitude: null, maxFeet: null,
  },
  {
    id: 'dietz_80', use: 'light', name: 'Kerosene hurricane lantern (Dietz #80 Blizzard)', row: 'kerosene', settings: [],
    fill: { amount: 31, unit: 'fl oz', hours: 27, text: '31 oz. fount capacity, 27 hour burning time', source: 'kirkman' }, said: [], indoor: null, altitude: null, maxFeet: null,
  },
];
/** Each container: its size, as printed on the product. */
const STOCK0 = [
  { productId: 'fuel', name: 'Denatured alcohol', fuelType: 'Alcohol', containers: 2, amount: 946, unit: 'ml' },
  { productId: 'kero', name: 'Kerosene can', fuelType: 'Kerosene', containers: 1, amount: 5, unit: 'gal' },
];

/** As src-tauri/src/inventory/stoves.rs meal_estimate works it out (tested there): kerosene for 3 people. */
const ESTIMATES = { kerosene: { amount: 3.2, unit: 'fl oz', liters: 3, how: '3 people × 1 liter a meal (Cascade Designs (MSR)); at 42% efficiency.' } } as Record<string, { amount: number; unit: string; liters: number; how: string }>;

/** A slice of data/reference/fuel-safety.json (the rules are tested in Rust, src-tauri/src/inventory/safety.rs). */
const SAFETY: SafetyReference = {
  places: { indoors: 'Indoors (a room of the home, a basement, an attached garage)', vented: "Indoors, installed and vented to the outside by its maker's instructions and local codes", outdoors: 'Outdoors' },
  tiers: { '1': 'Government and standards bodies', '2': 'Makers and other independent sources' },
  sources: { cdc_co: { tier: 1, publisher: 'Centers for Disease Control and Prevention', title: 'Carbon Monoxide (CO) Poisoning Basics', url: 'https://www.cdc.gov/carbon-monoxide/about/index.html', read: '2026-12-10' } },
  never: [{ say: 'Never heat the home with a gas oven or any oven.', quotes: [{ quote: 'Never heat your house with a gas oven.', source: 'cdc_co', publisher: 'Centers for Disease Control and Prevention', tier: 1 }] }],
};
const CDC = (quote: string) => [{ quote, source: 'cdc_co', publisher: 'Centers for Disease Control and Prevention', tier: 1 as const }];
/** As safety::check says it (tested in Rust): alcohol indoors is a camp stove indoors; dung needs a vent; else conditions. */
export function fakeSafety(b: SafetyBurner): SafetyVerdict {
  if (!b.place) return { level: 'unplaced', headline: 'Choose where it runs to see its safe use.', lines: [] };
  if (b.place === 'indoors' && b.fuel === 'Alcohol' && b.purpose === 'cook')
    return { level: 'unsafe', headline: 'Unsafe: A portable camp stove is not for indoors.', lines: [{ rule: 'camp_stove_indoors', verdict: 'unsafe', say: 'A portable camp stove is not for indoors.', quotes: CDC('Never use a portable gas camp stove indoors.') }] };
  return { level: 'caution', headline: 'Safe with these conditions.', lines: [{ rule: 'indoor_any', verdict: 'caution', say: 'Carbon monoxide alarms near every sleeping area.', quotes: CDC('Install battery-operated or battery back-up CO detectors near every sleeping area in your home.') }] };
}

export function stovesFake(reduceStockBase: (productId: string, quantity: number, reason: string) => Promise<unknown> = async () => []) {
  const stoves: Stove[] = [];
  const STOCK = structuredClone(STOCK0);
  /** Low, Medium (the middle) and High of a burner of the list, as stoves::levels (tested in Rust). */
  const levelsOf = (d: FuelDevice | undefined) => {
    const lo = d?.settings.find((x) => x.name === 'Low');
    const hi = d?.settings.find((x) => x.name === 'High');
    if (!lo?.fuelPerHour || !hi?.fuelPerHour) return [];
    const mid = { name: 'Medium', btuPerHour: null, fuelPerHour: { amount: (lo.fuelPerHour.amount + hi.fuelPerHour.amount) / 2, unit: lo.fuelPerHour.unit } };
    return [[lo, false], [mid, true], [hi, false]] as [typeof lo, boolean][];
  };
  const levels = () =>
    Object.fromEntries(
      stoves.filter((s) => levelsOf(DEVICES.find((d) => d.id === s.deviceId)).length).map((s) => {
        const c = STOCK.find((x) => x.fuelType === s.fuelType);
        return [s.id, levelsOf(DEVICES.find((d) => d.id === s.deviceId)).map(([x, estimate]) => ({
          name: x.name, figure: `${x.fuelPerHour!.amount} ${x.fuelPerHour!.unit} an hour`, estimate,
          days: c && s.hoursPerDay ? (c.amount * c.containers) / (x.fuelPerHour!.amount * s.hoursPerDay) : null,
        }))];
      }),
    );
  // Add-on packs: the file 'E:/reactor.json' is a good pack, 'E:/bad.json' is refused (the checks are tested in Rust).
  const packs: PackInfo[] = [];
  const REACTOR: PackInfo = { id: 'example-reactor', kind: 'stove-rows', name: 'Example: one canister stove', version: '1.0', author: 'Pack maker', about: 'One row.', sha256: 'ab12', rowNames: ['MSR Reactor 1.7L'], usedBy: [], addedAt: null };
  const packRows = (): StoveRow[] => packs.map((p) => ({ ...ROWS[0], id: `${p.id}/reactor-17`, name: 'MSR Reactor 1.7L', pack: p.name }));
  let n = 0;
  const view = (): StovesView => ({
    rows: [...ROWS, ...packRows()], sources: SOURCES, packs: structuredClone(packs), stoves: structuredClone(stoves), weightUnits: ['g', 'oz', 'lb', 'kg'], volumeUnits: ['ml', 'fl oz', 'L', 'gal'],
    people: 3, mealEstimates: ESTIMATES, planDays: 14, altitude: null,
    devices: DEVICES, ...fuel(), engines: [], trees: [], safety: SAFETY,
    levels: levels(), fuelChoices: ROWS.map((x) => [x.id, x.name, x.fuelType] as [string, string, string | null]),
  });
  /** The fuel explained, as src-tauri/src/inventory/fuel.rs works it out (tested there). */
  const fuel = (): { fuel: FuelOnHand[]; lines: FuelLine[] } => {
    const rate = (s: Stove, unit: string) => {
      const r = ROWS.find((x) => x.id === s.rowId);
      if (s.purpose === 'cook' && s.minutesPerDay != null) return r?.fill ? amountIn(r, (r.fill.amount * 60) / r.fill.minutes, r.fill.unit, unit) : null; // an hour
      return s.purpose === 'cook' ? (s.fuelPerMeal && s.fuelUnit ? amountIn(r, s.fuelPerMeal, s.fuelUnit, unit) : null) : perHour(r, s, unit);
    };
    const out: FuelOnHand[] = STOCK.map((c) => {
      const r = ROWS.find((x) => x.fuelType === c.fuelType);
      const lasts = stoves.filter((s) => s.fuelType === c.fuelType).flatMap((s) => {
        const e = rate(s, c.unit);
        return e ? [{ burner: s.name, purpose: s.purpose, amount: c.amount / e, what: (s.purpose === 'cook' ? 'meals' : 'hours') as 'meals' | 'hours' }] : [];
      });
      const cook = lasts.find((l) => l.purpose === 'cook');
      return {
        ...c, btuEach: btu(r, c.amount, c.unit), heat: r?.heat[0] ?? null, lasts, mealsEach: cook?.amount ?? null,
        how: cook ? `From ${cook.burner}` : `Add a stove that burns ${c.fuelType.toLowerCase()} below, with the fuel one meal takes.`,
      };
    });
    // One line per fuel, as fuel::summarize (the first container of each fuel names it; all of them count).
    const lines: FuelLine[] = STOCK.filter((c, i) => STOCK.findIndex((x) => x.fuelType === c.fuelType) === i).map((c) => {
      const draws = stoves.filter((s) => s.fuelType === c.fuelType).map((s) => {
        const e = rate(s, c.unit);
        if (s.stored) return { burner: s.name, purpose: s.purpose, perDay: null, why: 'Stored, not in use: not counted.', counted: false };
        const perDay = e == null ? null : s.purpose === 'cook' ? (s.minutesPerDay != null ? (e * s.minutesPerDay) / 60 : e * 2) : s.hoursPerDay ? e * s.hoursPerDay : null;
        return { burner: s.name, purpose: s.purpose, perDay, why: perDay == null ? 'Enter the hours a day you would run it.' : null, counted: true };
      });
      const sum = (p: string) => draws.filter((d) => d.counted && d.purpose === p).reduce((a, d) => a + (d.perDay ?? 0), 0);
      const [cook, heat, light] = [sum('cook'), sum('heat'), sum('light')];
      const stock = STOCK.filter((x) => x.fuelType === c.fuelType).reduce((a, x) => a + (amountIn(ROWS.find((r) => r.fuelType === c.fuelType), x.amount, x.unit, c.unit) ?? 0) * x.containers, 0);
      const days = (x: number) => (x > 0 ? stock / x : null);
      return {
        fuelType: c.fuelType, unit: c.unit, stock, btu: btu(ROWS.find((x) => x.fuelType === c.fuelType), stock, c.unit), heat: null, draws,
        cookPerDay: cook, heatPerDay: heat, lightPerDay: light, days: days(cook + heat + light), daysCookingOnly: days(cook), daysHeatingOnly: days(heat), daysLightingOnly: days(light), noSize: [],
        // As inventory::fuel::answer_all says it (tested there), shortened.
        answer: days(cook + heat + light) == null ? `${c.containers} × ${c.name}. Nothing you have entered burns it yet.` : `${c.containers} × ${c.name} lasts ${Math.round(days(cook + heat + light)!)} days. You plan for 14 days.`,
        spareDays: days(cook + heat + light) == null ? null : days(cook + heat + light)! - 14,
        reserve: 0, kept: [] as string[], also: [] as string[],
      };
    });
    return { fuel: out, lines };
  };
  return {
    stovesView: async () => view(),
    chooseAddonFile: async () => 'E:/reactor.json',
    addonPreview: async (path: string) =>
      path.includes('bad')
        ? { pack: { ...REACTOR, name: 'Bad pack' }, problems: ['Row 1 (X): source "my_memory" is not listed under sources. Every figure needs a named source.'], replaces: null }
        : { pack: REACTOR, problems: [], replaces: packs.length ? '1.0' : null },
    addonAdd: async (_path: string, sha: string) => {
      if (sha !== REACTOR.sha256) throw 'The file changed after it was checked. Choose it again.';
      packs.splice(0, packs.length, { ...REACTOR, addedAt: '2026-12-07' });
      return packs[0];
    },
    addonRemove: async (id: string) => void packs.splice(packs.findIndex((p) => p.id === id), 1),
    burnerSafety: async (b: SafetyBurner) => fakeSafety(b),
    burnerAdd: async (s: StoveInput, _today: string) => {
      const row = ROWS.find((r) => r.id === s.rowId)!;
      const v = fakeSafety({ purpose: s.purpose ?? 'cook', fuel: row.fuelType, row: row.id, device: s.deviceId ?? null, place: s.place ?? null });
      if (v.level === 'unsafe' && !s.acceptRisk) throw `UNSAFE_COMBINATION: ${s.name}: ${v.headline}`;
      const id = await save(s);
      const st = stoves.find((x) => x.id === id)!;
      Object.assign(st, { productId: `p-${id}`, place: s.place ?? null, safety: v, riskAcceptedAt: v.level === 'unsafe' ? '2026-12-10T00:00:00Z' : null });
      return `p-${id}`;
    },
    stoveSave: async (_id: string | null, s: StoveInput) => save(s),
    stoveDelete: async (id: string) => void stoves.splice(stoves.findIndex((s) => s.id === id), 1),
    burnerCombine: async (id: string, rowId: string, place: SafetyBurner['place'], setting: string | null, acceptRisk: boolean) => {
      const st = stoves.find((x) => x.id === id)!;
      const row = ROWS.find((x) => x.id === rowId)!;
      const dev = DEVICES.find((d) => d.id === st.deviceId);
      if (dev && ROWS.find((x) => x.id === dev.row)?.fuelType !== row.fuelType) throw `${dev.name} burns ${st.fuelType?.toLowerCase()} only, as its maker lists it.`;
      const v = fakeSafety({ purpose: st.purpose, fuel: row.fuelType, row: row.id, device: st.deviceId, place });
      if (v.level === 'unsafe' && !acceptRisk) throw `UNSAFE_COMBINATION: ${st.name}: ${v.headline}`;
      const lv = levelsOf(dev).find(([x]) => x.name === setting)?.[0];
      Object.assign(st, { rowId, rowName: row.name, fuelType: row.fuelType, place, setting, safety: v, riskAcceptedAt: v.level === 'unsafe' ? '2026-12-13T00:00:00Z' : null });
      if (lv?.fuelPerHour) Object.assign(st, { fuelPerHour: lv.fuelPerHour.amount, fuelUnit: lv.fuelPerHour.unit, rateFrom: `${dev!.name}, ${setting!.toLowerCase()}: ${lv.fuelPerHour.amount} ${lv.fuelPerHour.unit} an hour, from the list of common burners.` });
      return v;
    },
    // Meals › 2. Burner: minutes × the stove's rate (stoves::cook_fuel, tested in Rust).
    cookFuel: async (id: string, minutes: number) => {
      const st = stoves.find((x) => x.id === id)!;
      const row = ROWS.find((x) => x.id === st.rowId);
      if (!row?.fill) return { burner: st.name, fuelType: st.fuelType, amount: null, unit: null, btu: null, how: 'No named source gives this stove\'s rate.' };
      const amount = (row.fill.amount * minutes) / row.fill.minutes;
      return { burner: st.name, fuelType: st.fuelType, amount, unit: row.fill.unit, btu: btu(row, amount, row.fill.unit), how: row.fill.text };
    },
    fuelAdd: async (f: { name: string; fuelType: string; amount: number; unit: string; containers: number }) => {
      if (!f.name.trim()) throw 'Give the fuel a name, as on its label: 1-lb propane cylinder.';
      if (!(f.amount > 0)) throw 'Enter the fuel in each container, as printed on it.';
      const id = `fuel-${STOCK.length + 1}`;
      STOCK.push({ productId: id, name: f.name, fuelType: f.fuelType, containers: f.containers, amount: f.amount, unit: f.unit });
      return id;
    },
    // A container used up on a burner (Stock and Use): fuel here, anything else in the inventory fake.
    reduceStock: async (productId: string, quantity: number, reason: string) => {
      const c = STOCK.find((x) => x.productId === productId);
      if (!c) return reduceStockBase(productId, quantity, reason);
      c.containers -= quantity;
      return [{ lotId: `lot-${productId}`, quantity }];
    },
    burnerSetUse: async (id: string, stored: boolean, minutes: number | null, hours: number | null) => {
      const s = stoves.find((x) => x.id === id)!;
      Object.assign(s, s.purpose === 'cook' ? { stored, minutesPerDay: minutes } : { stored, hoursPerDay: hours });
    },
  };
  async function save(s: StoveInput) {
    {
      const row = ROWS.find((r) => r.id === s.rowId)!;
      // A heater or light with no rate: its device of the list, or a typical one of its fuel (stoves::fill_rate).
      const purpose = s.purpose ?? 'cook';
      const dev = purpose === 'cook' || s.btuPerHour || s.fuelPerHour ? null : (DEVICES.find((d) => d.id === s.deviceId) ?? DEVICES.find((d) => d.use === purpose && ROWS.find((r) => r.id === d.row)?.fuelType === row.fuelType));
      const fill = dev?.fill ? { per: Math.round((dev.fill.amount / dev.fill.hours) * 1000) / 1000, unit: dev.fill.unit } : null;
      stoves.push({
        id: `s-${++n}`, name: s.name, rowId: s.rowId, rowName: row.name, fuelType: row.fuelType, fuelPerMeal: s.fuelPerMeal ?? (s.purpose ?? 'cook') === 'cook' ? (s.fuelPerMeal ?? ESTIMATES[s.rowId]?.amount ?? null) : null, fuelUnit: s.fuelUnit ?? ((s.purpose ?? 'cook') === 'cook' ? (ESTIMATES[s.rowId]?.unit ?? null) : (fill?.unit ?? null)), notes: s.notes ?? null, productId: null,
        purpose: s.purpose ?? 'cook', btuPerHour: s.btuPerHour ?? null, fuelPerHour: s.fuelPerHour ?? fill?.per ?? null, hoursPerDay: s.hoursPerDay ?? null, deviceId: s.deviceId ?? null, setting: s.setting ?? null,
        stored: !!s.startStored, minutesPerDay: s.minutesPerDay ?? null, place: s.place ?? null, safety: fakeSafety({ purpose: s.purpose ?? 'cook', fuel: row.fuelType, row: row.id, device: s.deviceId ?? null, place: s.place ?? null }), riskAcceptedAt: null,
        rateFrom: fill && dev ? (s.deviceId ? `${dev.name}: ${fill.per} ${fill.unit} an hour, from the list of common burners.` : `Counted as a typical one, ${dev.name}: ${fill.per} ${fill.unit} an hour. Pick yours from the list if it is different.`) : null, estimate: !s.fuelPerMeal && (s.purpose ?? 'cook') === 'cook' ? (ESTIMATES[s.rowId] ?? null) : null,
      });
      return `s-${n}`;
    }
  }
}
