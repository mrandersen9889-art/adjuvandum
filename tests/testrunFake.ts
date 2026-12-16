/**
 * Phase 6 in memory: the scenario library (the real JSON), a canned run
 * result, saved runs, approvals and reviews. The engine's figures are
 * checked by hand in src-tauri (testrun/tests.rs); this lets the Hunker-Down Test
 * screen be tested.
 */
import type { Assumptions, CaseFigures, DurationKey, Review, ReviewInput, RunResult, SavedRun, TestScenario } from '../src/lib/api';
import library from '../data/reference/scenarios.json';

export function testrunFake() {
  let scenarios = (library.scenarios as unknown as TestScenario[]).slice();
  const runs: { id: string; result: RunResult; approved: string[] }[] = [];
  const reviews: Review[] = [];
  const goals: string[] = [];
  let n = 0;
  const sources = [{ n: 1, title: 'Ready.gov, "Water"', url: 'https://www.ready.gov/water', says: 'At least 1 gallon per person per day.' }];

  function result(s: TestScenario, d: DurationKey, previous: RunResult['previous']): RunResult {
    const own = !(d in s.durations);
    const days = own ? Number(d) : s.durations[d as keyof typeof s.durations].days;
    return {
      scenario: s, duration: d, durationDays: days, durationLabel: own ? `${days} days (your own length)` : s.durations[d as keyof typeof s.durations].label, durationEstimate: !own && !!s.durations[d as keyof typeof s.durations].estimate,
      runOn: '2026-11-19', runAt: '2026-11-19T15:04:05Z', members: 2, cold: true,
      failures: [
        { key: 'heat', name: 'Heat', lifeline: 'energy', need: 'heat', detail: 'No heat source that works without the grid', productId: null, day: 1, best: 1, worst: 1, remedies: ['Heat and shelter'], people: [] },
        { key: 'water', name: 'Water', lifeline: 'food_water_shelter', need: 'water', detail: '30 gal stored at 4.0 gal a day', productId: null, day: 10, best: 15, worst: 9, remedies: ['Make water safe in an emergency'], people: ['Ruth (Neighbors): Has: Hand-pump well'] },
      ],
      limits: ['Heat runs out on day 1', 'after fixing that, water is next on day 10'],
      limiting: 'Heat',
      timeline: [
        { day: 1, text: 'Grid power is lost', kind: 'system' },
        { day: 1, text: 'Heat runs out', kind: 'failure' },
        { day: 10, text: 'Water runs out', kind: 'failure' },
      ],
      lifelines: [
        { id: 'food_water_shelter', name: 'Food, Water, Shelter', maslowTier: 1, failDay: 10, measured: true },
        { id: 'energy', name: 'Energy', maslowTier: 1, failDay: 1, measured: true },
        { id: 'communications', name: 'Communications', maslowTier: 2, failDay: null, measured: false },
      ],
      holds: [{ key: 'food', name: 'Food', lifeline: 'food_water_shelter', daysLeft: 20.5 }],
      assumptions: ['2 household members, as their profiles stand today.', 'No resupply: the household lives on what it holds for the whole run.'],
      swot: {
        strengths: ['Food outlasts the run with about 20 days to spare.'],
        weaknesses: ['Day 1: Heat runs out (No heat source that works without the grid).', 'Day 10: Water runs out (30 gal stored at 4.0 gal a day).'],
        opportunities: ['For water: Ruth (Neighbors): Has: Hand-pump well'],
        threats: ['Carbon monoxide from heaters and generators run indoors or near windows'],
      },
      actions: [
        { key: 'heat', title: 'Lay in heat that works without the grid for 4 more days', detail: 'A wood stove with seasoned wood.', lifeline: 'energy', maslowTier: 1, kind: 'pathway' },
        { key: 'water', title: 'Store about 4 more gallons of water', detail: 'Water runs out on day 10.', lifeline: 'food_water_shelter', maslowTier: 1, kind: 'stock' },
        { key: 'ask:water', title: 'Talk now with Ruth', detail: 'Likely available in this scenario.', lifeline: 'food_water_shelter', maslowTier: 3, kind: 'pathway' },
      ],
      previous,
      sources,
      cases: [
        { case: "best", first: "Heat", day: 1, headline: "Heat runs out on day 1", how: "Reduced rations, filters count." },
        { case: "likely", first: "Heat", day: 1, headline: "Heat runs out on day 1", how: "Normal meals." },
        { case: "worst", first: "Heat", day: 1, headline: "Heat runs out on day 1", how: "Use up by a quarter." },
      ],
    };
  }

  const saved = (): SavedRun[] =>
    runs.map((r) => ({
      id: r.id, scenario: r.result.scenario.id, scenarioName: r.result.scenario.name, duration: r.result.duration, durationLabel: r.result.durationLabel,
      runOn: r.result.runOn, runAt: r.result.runAt, firstFailure: r.result.failures[0]?.day ?? null, limiting: r.result.limiting, approved: r.approved,
    })).reverse();

  const fig = (o: Partial<CaseFigures> = {}): CaseFigures => ({
    reducedRations: true, waterGal: 1, coldHoldHours: 48, itemRate: 1, filtersCount: true, phonesAfterGridDays: 1,
    waterLostEarlierDays: 0, heaterHours: 8, daysPerCord: 45, solarWhPerWatt: 3.9, ...o,
  });
  const defaults = (): Assumptions => ({
    best: fig(),
    likely: fig({ coldHoldHours: 24, filtersCount: false, phonesAfterGridDays: 0, waterLostEarlierDays: 1, daysPerCord: 36, solarWhPerWatt: 2.3 }),
    worst: fig({ reducedRations: false, waterGal: 1.25, coldHoldHours: 4, itemRate: 1.25, filtersCount: false, phonesAfterGridDays: 0, waterLostEarlierDays: 1, heaterHours: 16, daysPerCord: 30, solarWhPerWatt: 2.3 }),
  });
  let current = defaults();

  return {
    testRunAssumptions: async () => ({ current: structuredClone(current), defaults: defaults(), sources }),
    saveTestRunAssumptions: async (a: Assumptions) => {
      if (a.worst.waterGal < 0.5) throw new Error('Worst case: water must be between 0.5 and 5 gallons per person a day.');
      current = structuredClone(a);
    },
    resetTestRunAssumptions: async () => {
      current = defaults();
    },
    savedAssumptions: () => current,
    goalsFromTestRuns: () => goals,
    testRunScenarios: async () => scenarios,
    saveScenarioOrder: async (ids: string[]) => {
      scenarios = ids.map((id) => scenarios.find((s) => s.id === id)!);
    },
    runTest: async (scenario: string, duration: DurationKey): Promise<[string, RunResult]> => {
      const s = scenarios.find((x) => x.id === scenario)!;
      const prev = [...runs].reverse().find((r) => r.result.scenario.id === scenario);
      const id = `run-${++n}`;
      const res = result(s, duration, prev ? { id: prev.id, runOn: prev.result.runOn, runAt: prev.result.runAt, firstFailure: prev.result.failures[0]?.day ?? null, duration: prev.result.duration, durationLabel: prev.result.durationLabel } : null);
      runs.push({ id, result: res, approved: [] });
      return [id, res];
    },
    savedTestRuns: async () => saved(),
    testRun: async (id: string) => runs.find((r) => r.id === id)!.result,
    deleteTestRun: async (id: string) => {
      runs.splice(runs.findIndex((r) => r.id === id), 1);
    },
    approveTestRunActions: async (id: string, keys: string[]) => {
      const r = runs.find((x) => x.id === id)!;
      const fresh = keys.filter((k) => !r.approved.includes(k));
      r.approved.push(...fresh);
      for (const k of fresh) goals.push(r.result.actions.find((a) => a.key === k)!.title);
      return fresh.map((k) => `goal-${k}`);
    },
    saveReview: async (v: ReviewInput) => {
      if (!v.whatHappened.trim()) throw 'Say what happened.';
      const id = `rv-${++n}`;
      reviews.push({ ...v, id });
      return id;
    },
    reviews: async (runId: string | null) => reviews.filter((v) => runId === null || v.runId === runId),
    deleteReview: async (id: string) => {
      reviews.splice(reviews.findIndex((v) => v.id === id), 1);
    },
  };
}
