/**
 * Risk (author, 2026-12-07) for the fake backend: the tolerance, a small register and each adult's
 * check. The scoring itself is tested in Rust (src-tauri/src/risk/tests.rs); here only what the
 * screens show and send.
 */
import type { RiskAttitude, RiskChoice, RiskEntry, RiskEntryInput, RiskRegister, RiskTolerance } from '../src/lib/api';

type P = { id: string; name: string; ageYears?: number | null; deleted?: boolean };

const PRESET = { cautious: ['worst', 'long', 'low'], middle: ['likely', 'likely', 'moderate'], bold: ['best', 'short', 'high'] } as const;
const LIK = { highly_likely: 3, likely: 2, unlikely: 1 } as const;
const band = (s: number) => (s <= 3 ? 'low' : s <= 6 ? 'moderate' : s <= 9 ? 'high' : 'very high');
const rank = (b: string) => ['low', 'moderate', 'high', 'very high'].indexOf(b);

export const CHOICES: RiskChoice[] = [11.7, 8.3, 5.0, 1.6, -1.8, -5.1, -8.5, -11.8, -15.2, -18.5].map((difference, i) => {
  const n = i + 1;
  const side = (hi: string, lo: string) => (n === 10 ? `10/10 of $${hi}` : `${n}/10 of $${hi}, ${10 - n}/10 of $${lo}`);
  return { n, a: side('20.00', '16.00'), b: side('38.50', '1.00'), difference };
});

export function riskFake(people: () => P[]) {
  let tol: RiskTolerance = { tolerance: null, case: 'likely', length: 'likely' };
  const saved: Record<string, RiskEntryInput> = {};
  const checks: Record<string, string> = {};
  const base = [
    { scenario: 'winter_storm', name: 'Winter storm or blizzard', lengthDays: 4, first: 'Heat', day: 2, severity: 5 },
    { scenario: 'power_outage', name: 'Power outage', lengthDays: 3, first: null, day: null, severity: 1 },
  ];
  const adults = () => people().filter((p) => !p.deleted && (p.ageYears == null || p.ageYears >= 18));
  const attitude = (p: P): RiskAttitude => {
    const c = checks[p.id] ?? null;
    const safe = c ? c.split('').filter((x) => x === 'A').length : null;
    return {
      personId: p.id,
      name: p.name,
      choices: c,
      takenOn: c ? '2026-12-07' : null,
      safe,
      consistent: c ? !c.includes('BA') && c.endsWith('B') : null,
      rRange: safe == null ? null : safe === 5 ? '0.15 < r < 0.41' : 'see the table',
      lean: safe == null ? null : safe < 4 ? 'leans toward risk' : safe === 4 ? 'risk neutral' : 'risk averse',
    };
  };
  const view = (): RiskRegister => {
    const accepts = PRESET[tol.tolerance ?? 'middle'][2];
    const entries: RiskEntry[] = base
      .map((b) => {
        const s = saved[b.scenario] ?? ({} as RiskEntryInput);
        const score = s.likelihood ? LIK[s.likelihood] * b.severity : null;
        const bd = score == null ? null : band(score);
        const within = bd == null ? null : rank(bd) <= rank(accepts);
        const owner = people().find((p) => p.id === s.ownerId)?.name ?? null;
        return {
          ...b,
          lengthLabel: `${b.lengthDays} days`,
          likelihood: s.likelihood ?? null,
          score,
          band: bd,
          withinTolerance: within,
          response: s.response ?? null,
          ownerId: s.ownerId ?? null,
          owner,
          nextStep: s.nextStep ?? null,
          suggested: b.severity > 1 ? 'Get a safe indoor heat source' : null,
          warning: within === false && s.response === 'accept' ? `Accepted, but ${bd} is above what the household's tolerance accepts (${accepts}).` : within === false && !s.response ? "Above the household's tolerance, with no response chosen yet." : null,
        };
      })
      .sort((a, b) => (b.score ?? 0) - (a.score ?? 0) || b.severity - a.severity);
    return { tolerance: tol, accepts, entries, blocked: null, attitudes: adults().map(attitude), severityRule: 'Severity, 1 to 5 (Adjuvandum’s rule) …', bandRule: 'Score = likelihood × severity …', sources: ['FEMA, Local Mitigation Planning Handbook (June 2025)', 'NIST SP 800-39 (2011)'] };
  };
  return {
    riskView: async () => view(),
    riskTolerance: async () => tol,
    riskSaveTolerance: async (t: RiskTolerance) => {
      const level = t.tolerance ?? 'middle';
      tol = tol.tolerance !== level ? { tolerance: level, case: PRESET[level][0], length: PRESET[level][1] } : { ...t, tolerance: level };
      return tol;
    },
    riskSaveEntry: async (e: RiskEntryInput) => {
      saved[e.scenario] = e;
    },
    riskAttitudes: async (): Promise<[RiskChoice[], RiskAttitude[]]> => [CHOICES, adults().map(attitude)],
    riskSaveAttitude: async (personId: string, choices: string) => {
      if (!/^[AB]{10}$/.test(choices)) throw new Error('Choose A or B in each of the ten rows.');
      checks[personId] = choices;
    },
    riskClearAttitude: async (personId: string) => {
      delete checks[personId];
    },
  };
}
