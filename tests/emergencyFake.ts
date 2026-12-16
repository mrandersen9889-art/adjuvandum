/**
 * Phase 7 in memory: plans (the real starting plans from data/reference/plans.json),
 * roles, comms, pickup, shutoffs, drills and the emergency state, with a canned
 * ration figure. The ration arithmetic and escalation are checked in
 * src-tauri (emergency/tests.rs); this lets the screens be tested.
 */
import type {
  Calling, Comms, Drill, DrillInput, DrillLogInput, EmergencyState, EmergencyView, EndInput, Pickup, PickupInput, Plan, PlanInput, PlanRole, PlansView,
  Rations, RoleInput, Route, RouteInput, Shutoff, ShutoffInput, DurationKey, Trust,
} from '../src/lib/api';
import defaults from '../data/reference/plans.json';
import library from '../data/reference/scenarios.json';

type Named = { id: string; name: string };

type Outside = Named & { circle: string; trust: Trust | null };

export function emergencyFake(people: () => Named[], outside: () => Outside[] = () => []) {
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const DUTIES: [PlanRole['duty'], string][] = [
    ['children', 'Gets the children'], ['go_bags', 'Gets the go-bags'], ['medicine', 'Gets the medicine'], ['documents', 'Gets the documents'],
    ['pets', 'Gets the pets'], ['shutoffs', 'Shuts off the utilities'], ['communications', 'Calls the out-of-town contact'], ['care', 'Cares for someone who needs care'], ['heat', 'Keeps the heat and fuel'], ['other', 'Other'],
  ];
  /** As emergency::protect_default says it (tested in Rust): on for leaving, off otherwise here (no scenario lengths in the fake). */
  const protect = (event: string, own: boolean | null | undefined) =>
    own != null ? { on: own, own: true, why: `${own ? 'on' : 'off'} by the plan's own choice` } : /evacuat/.test(event) ? { on: true, own: false, why: 'on by default for leaving home' } : { on: false, own: false, why: 'off by default for a short hunker-down' };
  const plans: Plan[] = defaults.plans.map((p) => ({
    protect: protect(p.event, null), protectLeaving: null,
    id: nid('plan'), event: p.event, title: p.title, scenarios: p.scenarios, steps: p.steps, afterSteps: p.after_steps, shelterSpot: null, exits: null, meetNear: null, meetFar: null,
    destination: null, routes: null, notes: null, modifiedAt: '2026-11-20T00:00:00Z',
  }));
  const roles: PlanRole[] = [];
  const ended: EndInput[] = [];
  let comms: Comms = { radioChannels: null, checkinTimes: null, outOfTownId: null, outOfTownNote: null, callingOrder: [], notes: null };
  const pickups: Pickup[] = [];
  const shutoffs: Shutoff[] = [];
  const drills: Drill[] = plans.map((p) => ({ id: nid('drill'), planId: p.id, kind: 'drill', name: `${p.title} drill`, everyDays: 182, nextDue: '2026-12-20', notes: null, plan: p.title, overdue: false, logs: [] }));
  /** Emergency mode as last left (the app reopens the same way). */
  let mode = false;
  let state: EmergencyState = { active: false, scenario: null, scenarioName: '', expected: '', expectedDays: 0, expectedLabel: '', startedAt: '', startedOn: '', rations: 'normal', rationsAt: null, stressEventId: '', phase: '', impact: null, aftermathOn: null, aftermathAt: null };

  const nameOf = (id: string) => people().find((p) => p.id === id)?.name ?? outside().find((p) => p.id === id)?.name ?? '';
  // Phase 8 network inputs.
  const routes: Route[] = [];
  let succession: string[] = [];
  let tiered = true;
  let reached: string[] = [];
  const calling = (): Calling => {
    const ln = (p: { id: string; name: string; circle?: string; trust?: Trust | null }) => ({
      id: p.id, name: p.name, phone: null, radio: null, circle: p.circle ?? 'Household', trust: p.trust ?? null, reached: reached.includes(p.id),
    });
    const bridges = [...comms.callingOrder, ...(comms.outOfTownId && !comms.callingOrder.includes(comms.outOfTownId) ? [comms.outOfTownId] : [])]
      .map((id) => outside().find((o) => o.id === id)).filter((o): o is Outside => !!o);
    const wider = outside().filter((o) => !bridges.some((x) => x.id === o.id) && o.trust !== "no");
    const outsideReached = outside().some((o) => reached.includes(o.id));
    return {
      on: tiered,
      tiers: [
        { key: 'household', title: '1. The household', people: people().map(ln) },
        { key: 'bridges', title: '2. Your bridges: the calling order and out-of-town contact', people: bridges.map(ln) },
        { key: 'wider', title: '3. The wider circles', people: wider.map(ln) },
      ],
      outsideReached,
      warning: tiered && state.active && !outsideReached ? 'No one outside the household has been reached yet. Keep at least one outside connection: work down the calling tiers.' : null,
    };
  };
  /** As emergency::undesignated works it out (tested in Rust), cut down: communications for every plan, until held. */
  const undesignated = () =>
    roles.some((r) => r.duty === 'communications' && !r.planId) ? [] : [{ duty: 'communications', dutyLabel: 'Calls the out-of-town contact', why: 'every plan needs someone to call the out-of-town contact', plans: plans.map((p) => p.title) }];
  const line = (id: string) => ({ id, name: nameOf(id), phone: id ? '402-555-0100' : null, radio: null });
  const view = (): PlansView => structuredClone({
    plans, roles, pickups, shutoffs, drills, duties: DUTIES, sources: defaults.sources, undesignated: undesignated(),
    comms: { plan: comms, outOfTown: comms.outOfTownId ? line(comms.outOfTownId) : null, callingOrder: comms.callingOrder.map(line) },
  });
  const rations = (): Rations => {
    const reduced = state.rations === 'reduced';
    return {
      level: state.active ? state.rations : 'normal',
      people: [{ name: 'Jacob', normalKcal: 2700, reducedKcal: 1800 }, { name: 'Kaia', normalKcal: 2100, reducedKcal: 1400 }],
      incompleteProfiles: [], needKcalDay: 4800, planKcalDay: reduced ? 3200 : 4800, foodDays: 3.3, foodDaysReduced: 5, limiting: 'Calories', shelfStableOnly: state.active,
      actualKcalDay: null, paceDays: null, day: state.active && state.phase !== 'hits' ? 1 : 0, expectedDays: state.expectedDays, remainingDays: state.expectedDays, waterDays: 7.5,
      suggestion: state.active && !reduced ? { to: 'reduced', why: `Food lasts 3.3 days at normal rations, but ${state.scenarioName} is expected to last ${state.expectedDays} more days. At 2/3 rations it lasts 5 days.` } : null,
      notes: ['Water is never rationed: drink to need.'],
    };
  };

  return {
    /** For other fakes (batch H triggers): the plans as they stand. */
    _plans: () => plans,
    emergencyPlans: async () => view(),
    savePlan: async (id: string | null, p: PlanInput) => {
      if (!p.title.trim()) throw 'Give the plan a name, such as "Tornado".';
      const steps = p.steps.map((s) => s.trim()).filter(Boolean);
      const afterSteps = (p.afterSteps ?? []).map((s) => s.trim()).filter(Boolean);
      if (id) {
        const x = plans.find((x) => x.id === id)!;
        Object.assign(x, { ...p, steps, afterSteps, protect: protect(p.event || x.event, p.protectLeaving) });
        return id;
      }
      const nidp = nid('plan');
      plans.push({ ...p, steps, afterSteps, protect: protect(p.event, p.protectLeaving), id: nidp, event: p.event || p.title.toLowerCase().replace(/ /g, '_'), modifiedAt: new Date().toISOString() });
      return nidp;
    },
    deletePlan: async (id: string) => {
      plans.splice(plans.findIndex((p) => p.id === id), 1);
    },
    undesignatedRoles: async () => structuredClone(undesignated()),
    savePlanRole: async (_id: string | null, r: RoleInput) => {
      if (!r.personId) throw 'Choose who does it.';
      const id = nid('role');
      roles.push({ ...r, id, person: nameOf(r.personId), dutyLabel: DUTIES.find((d) => d[0] === r.duty)![1] });
      return id;
    },
    deletePlanRole: async (id: string) => {
      roles.splice(roles.findIndex((r) => r.id === id), 1);
    },
    saveComms: async (c: Comms) => {
      comms = structuredClone(c);
    },
    routes: async () => structuredClone(routes),
    saveRoute: async (_id: string | null, r: RouteInput) => {
      if (!r.name.trim()) throw 'A route needs a name.';
      const id = nid('route');
      const labels: Record<string, string> = { meet_near: 'Meeting spot near home', meet_far: 'Meeting point outside the neighborhood', destination: 'Out-of-region destination', hospital: 'Hospital or clinic', shelter: 'Public shelter', other: 'Somewhere else' };
      routes.push({ ...r, id, goesToLabel: labels[r.goesTo] });
      return id;
    },
    deleteRoute: async (id: string) => void routes.splice(routes.findIndex((r) => r.id === id), 1),
    succession: async () => succession.map((id) => ({ id, name: nameOf(id), household: people().some((p) => p.id === id) })),
    saveSuccession: async (ids: string[]) => void (succession = [...new Set(ids)]),
    calling: async () => calling(),
    setTieredCalling: async (on: boolean) => {
      tiered = on;
      return calling();
    },
    setReached: async (personId: string, on: boolean) => {
      if (!state.active) throw 'No emergency is in progress.';
      reached = reached.filter((x) => x !== personId);
      if (on) reached.push(personId);
      return calling();
    },
    savePickup: async (_id: string | null, k: PickupInput) => {
      if (!k.place.trim()) throw 'Name the school or daycare.';
      const id = nid('pick');
      pickups.push({ ...k, id, child: nameOf(k.childId), authorizedNames: k.authorized.map(nameOf) });
      return id;
    },
    deletePickup: async (id: string) => {
      pickups.splice(pickups.findIndex((k) => k.id === id), 1);
    },
    saveShutoff: async (_id: string | null, s: ShutoffInput) => {
      const id = nid('shut');
      shutoffs.push({ ...s, id, name: s.name || `${s.utility[0].toUpperCase()}${s.utility.slice(1)} shutoff`, location: null, tool: null, toolMissing: false });
      return id;
    },
    deleteShutoff: async (id: string) => {
      shutoffs.splice(shutoffs.findIndex((s) => s.id === id), 1);
    },
    saveDrill: async (_id: string | null, d: DrillInput) => {
      if (!d.name.trim()) throw 'Name the drill.';
      const id = nid('drill');
      drills.push({ ...d, id, plan: plans.find((p) => p.id === d.planId)?.title ?? null, overdue: false, logs: [] });
      return id;
    },
    deleteDrill: async (id: string) => {
      drills.splice(drills.findIndex((d) => d.id === id), 1);
    },
    logDrill: async (l: DrillLogInput) => {
      const d = drills.find((x) => x.id === l.drillId)!;
      const id = nid('log');
      d.logs.unshift({ id, drillId: d.id, doneAt: '2026-11-20T15:04:05Z', minutes: l.minutes, wentWrong: l.wentWrong, why: l.why, whatChanges: l.whatChanges, cynefin: l.cynefin ?? null });
      d.nextDue = '2027-05-21';
      d.overdue = false;
      return id;
    },
    deleteDrillLog: async () => {},
    planWalk: async (scenario: string) =>
      plans.filter((p) => p.scenarios.includes(scenario)).map((p) => ({
        planId: p.id, title: p.title, steps: p.steps, afterSteps: p.afterSteps, roles: [], lastDrill: null, drillOverdue: false,
        gaps: [...(p.shelterSpot ? [] : ['No shelter spot named.']), 'No roles: who gets the children, go-bags, medicine and documents.'],
      })),
    emergencyState: async () => structuredClone(state),
    /** Ending an emergency leaves the mode (see endEmergency). */
    emergencyMode: async () => mode,
    setEmergencyMode: async (on: boolean) => void (mode = on),
    emergencyView: async (): Promise<EmergencyView> => ({
      state: structuredClone(state), rations: rations(), plans: view(),
      critical: state.active
        ? [{ key: 'water:x', tier: 'critical', kind: 'water', title: 'Water below target', detail: 'Raised to critical during the emergency.', checklist: [], since: null, newSinceLast: false, screen: 'inventory', productId: null, canDone: false, maxSnoozeDays: 3 }]
        : [],
    }),
    startEmergency: async (scenario: string | null, expected: DurationKey) => {
      if (state.active) throw 'An emergency is already in progress. End it first.';
      mode = true;
      const bug = scenario === 'bug_out';
      const found = library.scenarios.find((x) => x.id === scenario);
      const s = bug ? { name: 'Evacuation (bug out)', impact: 'Leaving the house: grab what is on the grab list, in tier order, then go.' } : found;
      const d = bug ? { days: Number(expected), label: `${expected} days` } : found ? (found.durations as Record<string, { days: number; label: string }>)[expected] : { days: 14, label: '2 weeks' };
      state = {
        active: true, scenario, scenarioName: s?.name ?? 'Emergency', expected, expectedDays: d.days, expectedLabel: d.label,
        startedAt: '2026-11-20T15:04:05Z', startedOn: '2026-11-20', rations: 'normal', rationsAt: null, stressEventId: 'ev-1',
        phase: s?.impact ? 'hits' : 'aftermath', impact: s?.impact ?? null,
        aftermathOn: s?.impact ? null : '2026-11-20', aftermathAt: s?.impact ? null : '2026-11-20T15:04:05Z',
      };
      return structuredClone(state);
    },
    endEmergency: async (r: EndInput) => {
      if (!state.active) throw 'No emergency is in progress.';
      state = { ...state, active: false };
      mode = false;
      ended.push(structuredClone(r));
      reached = [];
      return 'ev-1';
    },
    /** Reviews sent with "End the emergency", for tests. */
    endedReviews: () => ended,
    emergencyPassed: async () => {
      if (state.phase !== 'hits') throw 'The emergency is already in its aftermath.';
      state = { ...state, phase: 'aftermath', aftermathOn: '2026-11-20', aftermathAt: '2026-11-20T16:00:00Z' };
      return structuredClone(state);
    },
    setEmergencyStage: async (stage: 'acute' | 'recovery' | 'rebuilding') => {
      if (!state.active) throw 'No emergency is in progress.';
      if (state.phase === 'hits') throw 'First mark that it has passed.';
      state = { ...state, stage, stages: [...(state.stages ?? []), [stage, '2026-11-21T10:00:00Z']] };
      return structuredClone(state);
    },
    /** A canned Network assessment: the real figures are checked in src-tauri network/tests.rs. */
    networkAssessment: async () => ({
      stages: [
        { key: 'preparedness', label: 'Preparedness', what: 'Ordinary time.' }, { key: 'event', label: 'Event', what: 'It hits.' },
        { key: 'acute', label: 'Acute', what: 'The first days.' }, { key: 'recovery', label: 'Recovery', what: 'Weeks.' },
        { key: 'rebuilding', label: 'Rebuilding', what: 'Months.' }, { key: 'adaptation', label: 'Adaptation', what: 'After.' },
      ],
      currentStage: state.active ? ((state.stage || 'acute') as 'acute') : 'preparedness',
      arcs: [],
      singlePoints: [{ kind: 'skill', text: 'Only Kaia has first aid at Proficient or higher.', action: 'Cross-train a second person in first aid', goalKind: 'skill' }],
      bridges: outside().map((o, i) => ({ id: o.id, name: o.name, circle: o.circle, score: 10 - i, why: ['Knows 1 other you know'] })),
      withoutTop: outside().length >= 2 ? { removed: outside().slice(0, 3).map((o) => o.name), reliableLeft: 0, reliableBefore: 2, skillsLost: [], resourcesLost: [], linkingLeft: 0, summary: `Without ${outside().slice(0, 3).map((o) => o.name).join(', ')}: 0 of 2 contacts who would show up remain.` } : null,
      ties: outside().map((o) => ({ id: o.id, name: o.name, circle: o.circle, trust: o.trust, trustLabel: o.trust ?? 'Not rated', given: 0, received: 0, lastExchange: null, note: 'Trusted, but never tested: no help exchanged yet.', flag: true })),
      balance: { bonding: [], bridging: outside().map((o) => o.name), linking: [], eiIndex: outside().length ? 1 : null, warnings: ['No linking ties: add the county’s emergency management, the utility, a clinic or a relief group as organizations.'] },
      succession: { order: succession.map(nameOf), warning: succession.length ? null : "Nobody is named to take charge if the head of household can't." },
      repairs: [], drills: [], contacts: outside().length, trajectory: null,
    }),
    setRations: async (level: 'normal' | 'reduced') => {
      state.rations = level;
      return structuredClone(state);
    },
  };
}
