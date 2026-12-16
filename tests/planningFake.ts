/**
 * Phase 2: goals, skills, certifications, pathways and dependencies in
 * memory, and a dashboard with fixed readiness figures. The real figures
 * are computed and hand-checked in src-tauri (readiness/tests.rs).
 */
import type {
  Errand,
  Action, GoalCapacity, MeasureChoice, CertInput, Certification, DashboardData, Dependency, DependencyInput, Goal, GoalInput, NeedKey, NeedPathways, Pathway, PathwayInput,
  Person, PersonSkill, PersonSkillInput, ProductInput, Readiness, Settings,
} from '../src/lib/api';

export function planningFake(members: () => Person[], products: () => (ProductInput & { id: string })[] = () => []) {
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const settings: Settings = { purpose: null, targetRungDays: 14, checkinDays: 14 };
  const checkins: Record<string, string> = {};
  const goals: Goal[] = [];
  const skills: (PersonSkill & { deleted?: boolean })[] = [];
  const certs: Certification[] = [];
  const paths: (Pathway & { need: NeedKey })[] = [];
  // Readiness › Who goes? (2026-12-01): the starting errands, as migration 0052 seeds them.
  const errands: Errand[] = [
    'Report the outage (power, water or gas) to the utility',
    'Check on neighbors who live alone, the elderly and the sick',
    'Go to the fire station or shelter for news',
    'Carry the news back to the street',
    'Gather neighbors to clear the road',
  ].map((name, i) => ({ id: `er-seed-${i + 1}`, name, goer: null, backup: null, notes: null }));
  const deps: Dependency[] = ['Grid power', 'Pharmacy', 'Groceries', 'Fuel delivery', 'Internet', 'Employer', 'Neighbors'].map((name, i) => ({
    id: `dep-${i}`, name, risk: 'unknown', backup: null, removedOn: null, notes: null,
  }));
  const LEVELS = ['Novice', 'Practiced', 'Proficient', 'Can teach'];
  const NEEDS: [NeedKey, string][] = [['water', 'Water'], ['heat', 'Heat'], ['light', 'Light'], ['food', 'Food'], ['medicine', 'Medicine'], ['communication', 'Communication']];
  const headline = (days: number | null, limiting: string | null) => ({ days, reducedDays: days === null ? null : days * 1.5, limiting, noData: 0, of: 1 });
  const unmeasured = (id: string, name: string, tier: number) => ({ id, name, maslowTier: tier, days: null, limiting: null, rung: null, status: 'unmeasured' as const, criticalUnrated: [], items: [], figures: [] });

  const readiness = (): Readiness => ({
    members: members().length,
    incompleteProfiles: [],
    shelfStable: { caloriesAndMacros: headline(10, 'Calories'), micros: headline(6, 'Vitamin C'), nutrients: [], tooLittleData: ['Iodine'] },
    withPower: { caloriesAndMacros: headline(12, 'Calories'), micros: headline(7, 'Vitamin C'), nutrients: [], tooLittleData: [] },
    water: { storedGal: 30, capacityGal: 40, prepGal: 0, days: 15, filterGal: 0, filterDays: null, perPersonDayGal: 1 },
    cooking: { meals: 4, days: 2, mealsPerDay: 2, foodsNeedingHeat: 0, heatingDays: null, lightingDays: null, heatingNote: "No heater that burns fuel entered yet.", lightingNote: "No light that burns fuel entered yet.", answers: [] },
    limits: [{ key: 'sodium_mg', name: 'Sodium', perDay: 4800, unit: 'mg', limit: 4600, over: true, basis: 'NASEM 2019' }],
    fatQuality: { saturatedPct: 8.5, omega6To3: 9, withData: 1, of: 1 },
    unknownServings: [],
    lifelines: [
      unmeasured('safety', 'Safety and Security', 2),
      { id: 'food_water_shelter', name: 'Food, Water, Shelter', maslowTier: 1, days: 10, limiting: 'Food (calories and macros)', rung: '72 hours', status: 'low', criticalUnrated: [], items: [], figures: [] },
      { id: 'health', name: 'Health and Medical', maslowTier: 2, days: 21, limiting: 'Prescription', rung: '2 weeks', status: 'ok', criticalUnrated: [],
        items: [{ productId: 'p-rx', name: 'Prescription', critical: true, onHand: 21, days: 21 }], figures: [] },
      { id: 'energy', name: 'Energy', maslowTier: 1, days: 2, limiting: 'Cooking fuel', rung: null, status: 'out', criticalUnrated: [], items: [], figures: [] },
      unmeasured('communications', 'Communications', 2),
      unmeasured('transportation', 'Transportation', 2),
      unmeasured('hazmat', 'Hazardous Materials', 1),
    ],
    targetDays: settings.targetRungDays,
    ladder: ([[3, '72 hours'], [14, '2 weeks'], [90, '3 months'], [365, '1 year'], [1825, '5 years']] as [number, string][]).map(([d, name]) => ({
      days: d, name, reached: [10, 21, 2].filter((x) => x >= d).length, measured: 3, achieved: false,
    })),
    householdRung: null,
    targets: [
      { name: 'Calories', unit: 'kcal', need: 63000, reserve: 6300, have: 45000, reserveHave: 0, gap: 24300 },
      { name: 'Water', unit: 'gal', need: 28, reserve: 2.8, have: 30, reserveHave: 1, gap: 0 },
    ],
    expiringWithin5yPct: 80,
  });

  const needs = (): NeedPathways[] =>
    NEEDS.map(([need, name]) => {
      const list: Pathway[] = [
        ...skills
          .filter((s) => !s.deleted && s.need === need && s.level >= 2)
          .map((s): Pathway => ({ id: null, kind: 'skill', name: `${s.skill} (${s.person})`, notes: null, source: 'skill' })),
        ...paths.filter((p) => p.need === need),
      ];
      const independent = list.filter((p) => p.kind !== 'grid').length;
      const grid = list.some((p) => p.kind === 'grid');
      const state = independent === 0 ? (grid ? 'grid_only' : 'none') : independent === 1 ? 'single' : independent === 2 ? 'two' : 'strong';
      return { need, name, pathways: list, independent, grid, score: Math.round((Math.min(independent, 3) / 3) * 100), state, flagged: independent <= 1 };
    });

  const dashboard = (): DashboardData => {
    const ns = needs();
    const word = { none: 'no pathway', grid_only: 'grid only', single: 'a single pathway', two: '', strong: '' };
    const actions: Action[] = [
      { leverage: 95, maslowTier: 1, cue: 'out' as const, title: 'Energy: under 72 hours', detail: '2 days covered, limited by Cooking fuel.', screen: 'readiness', products: [], focus: null },
      ...ns.filter((x) => x.flagged).map((x): Action => ({
        leverage: x.state === 'single' ? 85 : 90, maslowTier: 1, cue: (x.state === 'single' ? 'low' : 'out') as Action['cue'], title: `${x.name}: ${word[x.state]}`,
        detail: 'Add an independent pathway.', screen: 'readiness', products: [], focus: null,
      })),
      ...(() => {
        const unrated = products().filter((p) => p.critical && p.burnRateEstimate == null);
        return unrated.length
          ? [{ leverage: 96, maslowTier: 2, cue: 'info' as const, title: 'Health and Medical: set use per week for critical items', detail: `Can't count days for: ${unrated.map((p) => p.name).join(', ')}.`,
              screen: 'inventory', products: unrated.map((p) => ({ id: p.id, name: p.name })), focus: 'use_rate' as const }]
          : [];
      })(),
    ].sort((a, b) => b.leverage - a.leverage);
    return { purpose: settings.purpose, readiness: readiness(), needs: ns, actions: actions.slice(0, 7), moreActions: Math.max(0, actions.length - 7), later: actions.slice(7) };
  };

  // Batch D: where stock goals count from, and the household's monthly capacity.
  const measures: MeasureChoice[] = [
    { key: 'target:Water', name: 'Water (stock target)', unit: 'gal', onHand: 20, suggested: 56 },
    { key: 'product:p-rice', name: 'Rice', unit: 'bag', onHand: 2, suggested: null },
  ];
  const cap: { money: number | null; hours: number | null } = { money: null, hours: null };
  const askOf = (gs: Goal[], keys: string[]) =>
    gs.filter((g) => g.status === 'active').reduce((n, g) => n + g.monthly.filter((m) => keys.includes(m.resource)).reduce((a, m) => a + m.perMonth, 0), 0);
  /** The fake's own S.M.A.R.T. and stretch, close to the backend's. */
  const finish = (gs: Goal[]): Goal[] => {
    const am = askOf(gs, ['money']), ah = askOf(gs, ['labor', 'learning']);
    return gs.map((g) => {
      const m = g.monthly.filter((x) => x.resource === 'money').reduce((a, x) => a + x.perMonth, 0);
      const h = g.monthly.filter((x) => x.resource !== 'money').reduce((a, x) => a + x.perMonth, 0);
      const stretch = g.status === 'active' && ((cap.money != null && am > cap.money && m > 0) || (cap.hours != null && ah > cap.hours && h > 0));
      const hasRes = g.resources.some((r) => r.amount > 0);
      const a = !hasRes ? [false, 'Enter what it takes (step 4) to check it against the household’s monthly capacity.'] as const
        : cap.money == null && cap.hours == null ? [false, 'Can’t be checked yet: enter the household’s monthly capacity on the Goals screen.'] as const
        : stretch ? [false, 'Stretch: all active goals together ask more each month than the household’s capacity.'] as const : [true, 'Fits the household’s monthly capacity.'] as const;
      const words = g.title.trim().split(/\s+/).length;
      return {
        ...g, stretch,
        smart: [
          { letter: 'S', name: 'Specific', ok: words >= 3, note: words >= 3 ? `What: ${g.title}.` : 'Say plainly what will be done, in a few words.' },
          { letter: 'M', name: 'Measurable', ok: !!g.targetAmount && !!(g.targetUnit ?? g.measureUnit), note: g.targetAmount ? `Target: ${g.targetAmount} ${g.targetUnit ?? g.measureUnit ?? ''}.` : 'Add a target amount and unit, such as 56 gal or 4 people trained.' },
          { letter: 'A', name: 'Achievable', ok: a[0], note: a[1] },
          { letter: 'R', name: 'Relevant', ok: !!(g.lifeline || g.rungDays || g.families.length), note: g.lifeline || g.rungDays || g.families.length ? 'Linked.' : 'Link it to a lifeline, a milestone or a skill family.' },
          { letter: 'T', name: 'Time-bound', ok: g.targetDate > g.startDate, note: `By ${g.targetDate}.` },
        ],
      };
    });
  };
  const toGoal = (id: string, g: GoalInput): Goal => {
    const found = measures.find((m) => m.key === g.measure);
    const auto = g.kind === 'stock' && !!g.targetAmount && !!found;
    const progressPct = auto ? Math.min(100, (found!.onHand / g.targetAmount!) * 100) : g.progressPct ?? 0;
    return { ...goalBase(id, { ...g, progressPct }), why: g.why?.trim() || null, antiVision: g.antiVision?.trim() || null, targetAmount: g.targetAmount ?? null,
      targetUnit: g.targetUnit ?? null, measure: g.measure ?? null, onHand: found?.onHand ?? null, measureUnit: found?.unit ?? null, measureName: found?.name ?? null,
      autoProgress: auto, stretch: false, smart: [] };
  };
  const goalBase = (id: string, g: GoalInput) => ({
    id, title: g.title, kind: g.kind ?? 'other', lifeline: g.lifeline ?? null, maslowTier: g.maslowTier ?? 1, rungDays: g.rungDays ?? null,
    personIds: g.personIds ?? [], people: (g.personIds ?? []).map((id) => members().find((p) => p.id === id)?.name ?? ''), startDate: g.startDate ?? '2026-11-17',
    targetDate: g.targetDate, progressPct: g.progressPct ?? 0, planTag: g.planTag ?? 'staple', resources: g.resources, status: g.status ?? 'active',
    notes: g.notes ?? null, families: g.families ?? [], expectedPct: 0, behind: false, overdue: false,
    monthly: g.resources.map((r) => ({ resource: r.resource, unit: r.unit, perMonth: (r.amount * (1 - (g.progressPct ?? 0) / 100)) / 6 })),
    // In the fake, a check-in is due until one is recorded.
    lastCheckin: checkins[id] ?? null, nextCheckin: settings.checkinDays === 30 ? '2026-12-17' : '2026-12-01', checkinDue: !checkins[id],
  });
  const goalList = () => finish([...goals].map((g) => ({ ...g, lastCheckin: checkins[g.id] ?? null, checkinDue: !checkins[g.id], nextCheckin: settings.checkinDays === 30 ? '2026-12-17' : '2026-12-01' })));

  return {
    dashboard: async () => dashboard(),
    settings: async () => ({ ...settings }),
    saveSettings: async (x: Settings) => void Object.assign(settings, x),
    goals: async () => goalList().sort((a, b) => a.maslowTier - b.maslowTier),
    goalMeasures: async () => measures,
    goalCapacity: async (): Promise<GoalCapacity> => { const gs = goalList(); return { ...cap, askMoney: askOf(gs, ['money']), askHours: askOf(gs, ['labor', 'learning']) }; },
    saveGoalCapacity: async (money: number | null, hours: number | null) => {
      if ((money ?? 0) < 0 || (hours ?? 0) < 0) throw "Capacity can't be negative.";
      Object.assign(cap, { money, hours });
    },
    checkInGoal: async (id: string) => {
      checkins[id] = '2026-11-17';
    },
    saveGoal: async (id: string | null, g: GoalInput) => {
      if (!g.title.trim()) throw 'A goal needs a title.';
      if (!g.targetDate) throw 'A goal needs a target date.';
      if (id) {
        goals.splice(goals.findIndex((x) => x.id === id), 1, toGoal(id, g));
        return id;
      }
      const gid = nid('goal');
      goals.push(toGoal(gid, g));
      return gid;
    },
    deleteGoal: async (id: string) => void goals.splice(goals.findIndex((x) => x.id === id), 1),
    personSkills: async () => skills.filter((s) => !s.deleted),
    skillSuggestions: async () => [
      { name: 'Carpentry', maslowTier: 4, need: null },
      { name: 'Water purification', maslowTier: 1, need: 'water' as NeedKey },
      { name: 'First aid', maslowTier: 2, need: 'medicine' as NeedKey },
      { name: 'Canning', maslowTier: 1, need: 'food' as NeedKey },
    ],
    savePersonSkill: async (x: PersonSkillInput) => {
      if (!x.skill.trim()) throw 'Name the skill.';
      const person = members().find((p) => p.id === x.personId)!.name;
      const existing = skills.find((s) => !s.deleted && s.personId === x.personId && s.skill === x.skill);
      if (existing) {
        Object.assign(existing, { level: x.level, levelName: LEVELS[x.level - 1] ?? 'Level not set' });
        return existing.id;
      }
      const id = nid('ps');
      skills.push({
        id, personId: x.personId, person, skillId: `sk-${x.skill}`, skill: x.skill, level: x.level, levelName: LEVELS[x.level - 1] ?? 'Level not set',
        need: x.need ?? null, maslowTier: 4, lastPracticed: null, notes: null,
      });
      return id;
    },
    deletePersonSkill: async (id: string) => void (skills.find((s) => s.id === id)!.deleted = true),
    certifications: async () => certs,
    saveCertification: async (_id: string | null, c: CertInput) => {
      const id = nid('cert');
      const days = c.expiresOn ? Math.round((Date.parse(c.expiresOn) - Date.parse('2026-11-17')) / 86400000) : null;
      const names: Record<string, string> = { cpr: 'CPR', first_aid: 'First aid' };
      certs.push({
        id, personId: c.personId, kind: c.kind, person: members().find((p) => p.id === c.personId)!.name, name: c.name ?? names[c.kind] ?? c.kind,
        issuedOn: c.issuedOn ?? null, expiresOn: c.expiresOn ?? null, notes: null, daysLeft: days,
        state: days === null ? 'no_expiry' : days < 0 ? 'expired' : days <= 60 ? 'expiring' : 'current',
      });
      return id;
    },
    deleteCertification: async (id: string) => void certs.splice(certs.findIndex((c) => c.id === id), 1),
    savePathway: async (_id: string | null, p: PathwayInput) => {
      if (!p.name.trim()) throw 'Describe the pathway.';
      const id = nid('pw');
      paths.push({ id, need: p.need, kind: p.kind, name: p.name, notes: null, source: 'household' });
      return id;
    },
    deletePathway: async (id: string) => void paths.splice(paths.findIndex((p) => p.id === id), 1),
    dependencies: async () => [...deps].sort((a, b) => Number(!!a.removedOn) - Number(!!b.removedOn)),
    saveDependency: async (id: string | null, d: DependencyInput) => {
      if (id) {
        Object.assign(deps.find((x) => x.id === id)!, d);
        return id;
      }
      const did = nid('dep');
      deps.push({ ...d, id: did });
      return did;
    },
    deleteDependency: async (id: string) => void deps.splice(deps.findIndex((d) => d.id === id), 1),
    errands: async () => structuredClone(errands),
    saveErrand: async (id: string | null, e: Omit<Errand, 'id'>) => {
      if (!e.name.trim()) throw 'Say what the errand is.';
      if (e.goer && e.goer.trim().toLowerCase() === e.backup?.trim().toLowerCase()) throw 'The backup is someone else: if the one who goes cannot, who goes then?';
      if (id) {
        Object.assign(errands.find((x) => x.id === id)!, e);
        return id;
      }
      const eid = nid('er');
      errands.push({ ...e, name: e.name.trim(), id: eid });
      return eid;
    },
    deleteErrand: async (id: string) => void errands.splice(errands.findIndex((e) => e.id === id), 1),
  };
}
