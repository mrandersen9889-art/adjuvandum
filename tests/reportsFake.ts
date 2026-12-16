/**
 * Phase 8 reports in memory: the list of 13, and a report built in the same
 * shape as the backend's. The figures, CSV and PDF are checked in src-tauri
 * (reports/tests.rs); this lets the Reports screen be tested.
 */
import type { Checkin, HonestyReport, Report, ReportInfo, Threshold, Trap } from '../src/lib/api';

const LIST: [string, string, string, boolean][] = [
  ['readiness', 'Readiness dashboard', 'Readiness', true], ['testrun', 'Hunker-Down Test and Emergency', 'Readiness', false],
  ['nutrition', 'Nutrition', 'Readiness', false], ['expiry', 'Expiry and rotation', 'Readiness', false],
  ['shopping', 'Shopping list', 'Planning', false], ['goals', 'Goals and budget', 'Planning', false],
  ['skills', 'Skills and certifications', 'Planning', false], ['giving', 'Compassion budget', 'Planning', false],
  ['locations', 'Inventory by location', 'Household', true], ['longevity', 'Longevity and maintenance', 'Household', false],
  ['medical', 'Medicines and medical safety', 'Household', true], ['plans', 'Emergency plans and drills', 'Household', true],
  ['honesty', 'Snoozes and lowered targets', 'Household', false],
  ['redundancies', 'Redundancies', 'Household', false], ['chiefs', 'Too Many Chiefs', 'Household', false],
  ['memory', 'In Memory', 'Household', false], ['judgments', 'Judgments and thresholds', 'Household', false], ['orientation', 'Welcome and Orientation', 'Household', false], ['calling', 'Calling lists', 'Household', false],
  ['cascades', 'Cascades', 'Complexity', false], ['diversity', 'Diversity of sources', 'Complexity', false],
  ['resilience', 'Specified and general resilience', 'Complexity', false], ['practice', 'Practice loop', 'Complexity', false],
  ['tipping', 'Tipping points', 'Complexity', false], ['domains', 'Kinds of situation', 'Complexity', false],
  ['core', '80/20: the core 20%', 'Readiness', true], ['after', 'After the emergency', 'Readiness', false],
  ['principles', 'The Eight Principles', 'Principles', false],
  ['p_systems', 'Systems Thinking (Prudence)', 'Principles', false], ['p_resilience', 'Resilience (Fortitude)', 'Principles', false],
  ['p_antifragility', 'Antifragility (Temperance)', 'Principles', false], ['p_community', 'Communitarianism (Charity and Justice)', 'Principles', false],
  ['p_ecology', 'Ecological Systems (Piety)', 'Principles', false], ['p_network', 'Network Science (Affability)', 'Principles', false],
  ['p_complexity', 'Complexity Science (Humility)', 'Principles', false], ['p_gametheory', 'Game Theory (Gratitude)', 'Principles', false],
  ['reciprocity', 'Reciprocity', 'Game theory', false], ['assurance', 'Assurance (the stag hunt)', 'Game theory', false],
  ['maximin', 'Worst cases (maximin)', 'Game theory', false], ['focal', 'Focal points', 'Game theory', true],
  ['bargaining', 'Bargaining position', 'Game theory', false], ['barter', 'Negotiation and barter', 'Game theory', false],
  ['defense', 'Defense and security readiness', 'Readiness', false],
  ['village_coverage', 'Village coverage', 'Village', false], ['village_gaps', 'Gaps no one covers', 'Village', false],
  ['village_fill', 'Who can fill whose gap', 'Village', false], ['village_solidarity', 'Solidarity and Subsidiarity', 'Village', false],
  ['village_swot', 'Village SWOT', 'Village', false], ['village_sim', 'Village simulation (Monte Carlo)', 'Village', false],
  ['village_principles', 'The Eight Principles in the Village', 'Village', false],
  ['s_position', 'Statement of position', 'Stewardship', false], ['s_flows', 'Statement of flows', 'Stewardship', false],
  ['s_reconcile', 'Reconciliation', 'Stewardship', false], ['s_report', "Steward's report", 'Stewardship', false],
];

export function reportsFake(honesty: () => Promise<HonestyReport>) {
  const exported: { key: string; path: string; format: string }[] = [];
  const list = (): ReportInfo[] => LIST.map(([key, title, group, binder]) => ({ key, title, group, binder, shows: title }));
  const report = async (key: string): Promise<Report> => {
    const info = list().find((r) => r.key === key)!;
    const base: Report = { key, title: info.title, group: info.group, madeOn: '2026-11-21', purpose: 'Test purpose.', exceptions: [], sections: [], trend: null, sources: [], howToRead: ['What it shows, and how to read it.'] };
    if (key === 'honesty') {
      const h = await honesty();
      base.exceptions = h.snoozes.filter((s) => s.repeated).map((s) => `"${s.title}" has been snoozed ${s.times} times.`);
      base.sections = [{
        title: 'Snoozes', note: null, lines: [],
        table: { columns: ['Reminder', 'Level', 'Times', 'Now', 'Reasons'], numeric: [false, false, true, false, false],
          rows: h.snoozes.map((s) => [s.title, s.tier, String(s.times), s.activeUntil ? `Snoozed until ${s.activeUntil}` : 'Back in the digest', s.history.map(([on, , why]) => `${on}: ${why}`).join('; ')]) },
      }];
    }
    if (key === 'readiness') {
      base.exceptions = ['Water: 2.0 days, under the 2 weeks target.'];
      base.recommendations = [
        { text: 'Raise Water to the 2 weeks target, a little each month.', screen: 'readiness', place: 'Readiness', goal: 'Water: reach 2 weeks', goalKind: 'stock', maslowTier: 1, because: 'Water: 2.0 days, under the 2 weeks target.' },
        { text: 'Do this month\'s check-in together.', screen: 'dashboard', place: 'Dashboard', goal: null, goalKind: 'other', maslowTier: 2, because: '' },
      ];
      base.trend = { title: 'Days covered, month by month', unit: 'days', series: [{ label: 'Food (normal rations)', points: [['2026-10-01', 10], ['2026-11-01', 12.5]] }], sinceLast: [['Food (normal rations)', 2.5]] };
      base.sections = [{ title: 'Days of coverage by lifeline', note: null, lines: [], table: { columns: ['Lifeline', 'Days'], numeric: [false, true], rows: [['Food, Water, Shelter', '2.0']] } }];
    }
    if (key === 'domains') {
      base.sections = [{ title: 'The four kinds, and the fit', note: null, lines: [], table: {
        columns: ['Kind', 'Times met', 'What fits it', 'The household has', 'Fits'], numeric: [false, true, false, false, false],
        rows: [['Clear', '0', 'A written plan with steps', '2 of 4 plans have written steps.', 'Yes']],
        links: [{ row: 0, col: 3, screen: 'plans' }],
      } }];
    }
    return base;
  };
  const thresholds: Threshold[] = [
    { key: 'vital_backups', name: 'Backups for a vital duty or need', value: 2, default: 2, unit: 'backups', usedIn: 'Redundancies', why: 'More for what is vital.', editable: true, min: 1, max: 5 },
    { key: 'reduced_rations', name: 'Reduced rations', value: 66.7, default: 66.7, unit: '%', usedIn: 'Readiness', why: 'Decided.', editable: false, min: 0, max: 0 },
  ];
  const checkins: Checkin[] = [];
  const traps: Trap[] = [];
  let favorites: string[] = [];
  return {
    checkins: async () => {
      // This month, as the app reckons it (local time), not a fixed month.
      const d = new Date();
      const m = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;
      const thisMonth = checkins.find((c) => c.month === m) ?? null;
      return { thisMonth: thisMonth ? { ...thisMonth } : null, due: !thisMonth, recent: [...checkins].reverse() };
    },
    saveCheckin: async (c: Checkin) => {
      const said = [c.morale, c.health, c.relationships, c.faith].some((v) => v != null) || [c.moraleNote, c.healthNote, c.relationshipsNote, c.faithNote].some((n) => n?.trim());
      if (!said) throw 'Write a note or choose a rating for at least one.';
      const i = checkins.findIndex((x) => x.month === c.month);
      if (i >= 0) checkins[i] = { ...c };
      else checkins.push({ ...c });
    },
    trapAlerts: async () => [...traps],
    /** Tests can add a trap alert. */
    addTrap: (t: Trap) => void traps.push(t),
    reportsList: async () => list(),
    reportFavorites: async () => [...favorites],
    setReportFavorite: async (key: string, on: boolean) => {
      if (!list().some((r) => r.key === key)) throw 'Unknown report.';
      favorites = favorites.filter((k) => k !== key);
      if (on) favorites.push(key);
      return [...favorites];
    },
    thresholds: async () => thresholds.map((t) => ({ ...t })),
    setThreshold: async (key: string, value: number | null) => {
      const t = thresholds.find((x) => x.key === key)!;
      if (value !== null && (value < t.min || value > t.max)) throw `${t.name}: choose from ${t.min} to ${t.max}.`;
      t.value = value ?? t.default;
      return thresholds.map((x) => ({ ...x }));
    },
    report,
    reportsHtml: async (keys: string[]) => `<!doctype html><title>${keys.join(',')}</title>`,
    exportReport: async (key: string, path: string, format: 'csv' | 'pdf') => void exported.push({ key, path, format }),
    chooseReportPath: async (name: string) => ['C:', 'Users', 'test', 'Documents', name].join(String.fromCharCode(92)),
    /** What was saved, for tests. */
    exportedReports: () => exported,
  };
}
