/**
 * Phase 3 in memory: a fixed digest that honors snooze and done, tasks that
 * post to the fake inventory, and a giving screen with one surplus item. The
 * real rules (rotation, seasons, the 3-month floor, approval) are checked in
 * src-tauri (rhythm/tests.rs); these fakes let the screens be tested.
 */
import type { Digest, GiftInput, GiftRow, Giving, HonestyReport, Person, Reminder, RunInput, RunRecord, Task, TaskInput } from '../src/lib/api';

type Prod = { id: string; name: string; unit?: string | null; lots: { onHand: number }[] };

export function rhythmFake(people: () => Person[], products: () => Prod[]) {
  let n = 0;
  const nid = (p: string) => `${p}-${++n}`;
  const acks: { key: string; action: 'done' | 'snooze'; until?: string; reason?: string; title: string; tier: string; on: string }[] = [];
  const TODAY = '2026-11-18';
  const base = (): Reminder[] => [
    { key: 'expired:lot-x', tier: 'critical', kind: 'expired', title: 'Expired: Ibuprofen', detail: '1 bottle past use-by 2026-11-10.', checklist: [], since: '2026-11-11',
      newSinceLast: true, screen: 'inventory', productId: null, canDone: false, maxSnoozeDays: 3 },
    { key: 'reorder:p-y', tier: 'warning', kind: 'reorder', title: 'Restock: Rice', detail: '2 on hand; reorder point 5.', checklist: [], since: null,
      newSinceLast: false, screen: 'inventory', productId: null, canDone: false, maxSnoozeDays: 14 },
    { key: 'rotation:0', tier: 'info', kind: 'rotation', title: "This week's category: 1. Food and Water", detail: 'About 15 minutes.', checklist: ['Count what is on hand'],
      since: '2026-11-16', newSinceLast: true, screen: 'inventory', productId: null, canDone: true, maxSnoozeDays: 14 },
    { key: 'seasonal:fall:2026', tier: 'warning', kind: 'seasonal', title: 'Fall heating and winter prep', detail: 'Overdue: the window closed 2026-10-31.',
      checklist: ['Generator test run under load'], since: '2026-10-01', newSinceLast: false, screen: 'dashboard', productId: null, canDone: true, maxSnoozeDays: 14 },
    ...tasks.filter((t) => t.due).map((t): Reminder => ({ key: `task:${t.id}:${t.nextDue}`, tier: 'info', kind: 'task', title: `Task due: ${t.name}`, detail: '', checklist: [],
      since: t.nextDue, newSinceLast: false, screen: 'tasks', productId: null, canDone: false, maxSnoozeDays: 14 })),
  ];
  const digest = (): Digest => {
    const all = base().filter((r) => !acks.some((a) => a.key === r.key && (a.action === 'done' || (a.until ?? '') > TODAY)));
    const snoozed = acks.filter((a) => a.action === 'snooze' && (a.until ?? '') > TODAY).map((a) => ({
      key: a.key, title: a.title, tier: a.tier as Reminder['tier'], until: a.until!, reason: a.reason!, times: acks.filter((x) => x.key === a.key && x.action === 'snooze').length,
    }));
    return { today: TODAY, lastOpened: '2026-11-17', awayDays: 1, catchUp: false, top: all.slice(0, 7), more: all.slice(7), snoozed,
      rotation: { code: 1, name: 'Food and Water', owed: acks.some((a) => a.key === 'rotation:0') ? 0 : 1, nextOn: '2026-11-23' } };
  };

  const tasks: Task[] = [];
  const runs: Record<string, RunRecord[]> = {};
  const gifts: (GiftRow & { productId?: string | null; quantity?: number | null })[] = [];

  const STARTER: Record<string, string[]> = {
    allergies: ['Milk', 'Eggs', 'Peanuts', 'Tree nuts', 'Sesame'], diet: ['Vegetarian', 'Gluten-free'], medical: ['Asthma'], hobbies: ['Fishing', 'Knitting', 'Beekeeping'],
  };
  const COL: Record<string, keyof Person> = { allergies: 'allergies', diet: 'dietRestrictions', medical: 'medicalHistory', hobbies: 'skillsHobbies' };
  const LIB = {
    status: 'draft, needs review',
    thinking: { B: 'Bodily (hands and movement)', N: 'Nature', S: 'Spatial', P: 'People' },
    capacities: { fine: 'Fine hand work', forage: 'Foraging and fieldcraft', care: 'Caregiving and first aid', machines: 'Power and machines' },
    serves: { food: 'Food', shelter: 'Shelter and clothing', medicine: 'Medicine' },
    entries: [
      { name: 'Fishing', kind: 'hobby' as const, family: 'Hunting, Trapping and Fishing', source: '', thinking: ['N'], capacities: ['forage'], serves: ['food'], maslowTier: 1, need: 'food' },
      { name: 'Knitting', kind: 'hobby' as const, family: 'Textiles and Sewing', source: '', thinking: ['B', 'S'], capacities: ['fine'], serves: ['shelter'], maslowTier: 3, need: null },
      { name: 'First aid', kind: 'skill' as const, family: 'First Aid and Medicine', source: '', thinking: ['B', 'P'], capacities: ['care'], serves: ['medicine'], maslowTier: 2, need: 'medicine',
        about: 'Treating injuries and sudden illness until help arrives.', start: 'Take a Red Cross or community first aid course and stock a kit.', read: { id: 'g-fm-4-25-11', title: 'FM 4-25.11 First Aid' } },
    ],
  };

  return {
    tagSuggestions: async (field: string) => {
      const used: [string, number][] = [];
      for (const p of people()) for (const t of String(p[COL[field]] ?? '').split(',').map((x) => x.trim()).filter(Boolean)) {
        const u = used.find((x) => x[0].toLowerCase() === t.toLowerCase());
        if (u) u[1]++;
        else used.push([t, 1]);
      }
      return { used, starter: STARTER[field].filter((s) => !used.some((u) => u[0].toLowerCase() === s.toLowerCase())) };
    },
    skillLibrary: async () => LIB,
    strengths: async () => {
      const caps: Record<string, string[]> = {};
      const ppl = people().map((p) => {
        const hob = String(p.skillsHobbies ?? '').split(',').map((x) => x.trim()).filter(Boolean);
        const thinking: Record<string, number> = {};
        const capacities: string[] = [];
        for (const h of hob) {
          const e = LIB.entries.find((x) => x.name.toLowerCase() === h.toLowerCase());
          if (!e) continue;
          for (const t of e.thinking) thinking[t] = (thinking[t] ?? 0) + 1;
          for (const c of e.capacities) { capacities.push(c); (caps[c] ??= []).push(p.name); }
        }
        return { person: p.name, thinking, capacities };
      }).filter((p) => p.capacities.length);
      return { people: ppl, capacities: caps, missing: Object.keys(LIB.capacities).filter((k) => !caps[k]), tags: {}, unmapped: [] };
    },
    openDigest: async () => digest(),
    digest: async () => digest(),
    snoozeReminder: async (key: string, days: number, reason: string) => {
      const r = base().find((x) => x.key === key)!;
      if (reason.trim().length < 3) throw 'Give a short reason for the snooze.';
      if (days > r.maxSnoozeDays) throw r.tier === 'critical' ? 'Critical items can be snoozed for no more than 3 days.' : 'Snooze for no more than 14 days.';
      const until = new Date(Date.parse(TODAY) + days * 864e5).toISOString().slice(0, 10);
      acks.push({ key, action: 'snooze', until, reason, title: r.title, tier: r.tier, on: TODAY });
      return until;
    },
    reminderDone: async (key: string) => {
      const r = base().find((x) => x.key === key)!;
      if (!r.canDone) throw 'This clears by itself once it is fixed.';
      acks.push({ key, action: 'done', title: r.title, tier: r.tier, on: TODAY });
    },
    honestyReport: async (): Promise<HonestyReport> => {
      const keys = [...new Set(acks.filter((a) => a.action === 'snooze').map((a) => a.key))];
      const snoozes = keys.map((k) => {
        const h = acks.filter((a) => a.key === k && a.action === 'snooze');
        return { key: k, title: h[0].title, tier: h[0].tier as Reminder['tier'], times: h.length, repeated: h.length > 1, activeUntil: h[h.length - 1].until ?? null,
          history: h.map((a) => [a.on, a.until!, a.reason!] as [string, string, string]).reverse() };
      });
      return { snoozes, repeated: snoozes.filter((s) => s.repeated).length, loweredTargets: [] };
    },

    tasks: async () => tasks.map((t) => ({ ...t, lines: t.lines.map((l) => ({ ...l, onHand: l.mode === 'consume' ? (products().find((p) => p.id === l.productId)?.lots.reduce((s, x) => s + x.onHand, 0) ?? 0) : null })) })),
    saveTask: async (id: string | null, t: TaskInput) => {
      if (!t.name.trim()) throw 'A task needs a name.';
      const lines = t.lines.map((l) => ({
        id: l.id ?? nid('line'), productId: l.productId, product: products().find((p) => p.id === l.productId)?.name ?? '', mode: l.mode, planned: l.planned,
        wearUnit: l.mode === 'wear' ? (l.wearUnit ?? 'hours') : null, unitLabel: l.mode === 'wear' ? (l.wearUnit ?? 'hours') : 'containers', onHand: null,
      }));
      const task: Task = { id: id ?? nid('task'), name: t.name, kind: t.kind, notes: t.notes ?? null, everyDays: t.everyDays ?? null, nextDue: t.nextDue ?? null,
        due: !!t.everyDays && (t.nextDue ?? TODAY) <= TODAY, overdue: false, lastRun: null, runs: 0, lines, families: t.families ?? [], antiVision: t.antiVision?.trim() || null, personIds: [...(t.personIds ?? [])] };
      const i = tasks.findIndex((x) => x.id === task.id);
      if (i >= 0) tasks[i] = task;
      else tasks.push(task);
      return task.id;
    },
    deleteTask: async (id: string) => {
      tasks.splice(tasks.findIndex((t) => t.id === id), 1);
    },
    runTask: async (id: string, run: RunInput) => {
      const t = tasks.find((x) => x.id === id)!;
      for (const l of t.lines.filter((x) => x.mode === 'consume')) {
        const p = products().find((x) => x.id === l.productId)!;
        let left = run.lines.find((r) => r.lineId === l.id)?.actual ?? l.planned;
        if (p.lots.reduce((s, x) => s + x.onHand, 0) < left) throw `Only ${p.lots.reduce((s, x) => s + x.onHand, 0)} containers of ${p.name} on hand.`;
        for (const lot of p.lots) {
          const q = Math.min(left, lot.onHand);
          lot.onHand -= q;
          left -= q;
        }
      }
      const rec: RunRecord = { id: nid('run'), runOn: run.runOn, notes: run.notes ?? null,
        lines: t.lines.map((l) => { const a = run.lines.find((r) => r.lineId === l.id)?.actual ?? l.planned; return { product: l.product, planned: l.planned, actual: a, variance: a - l.planned }; }) };
      (runs[id] ??= []).unshift(rec);
      for (const l of t.lines) l.planned = run.lines.find((r) => r.lineId === l.id)?.actual ?? l.planned;
      t.runs += 1;
      t.lastRun = run.runOn;
      t.due = false;
      return rec.id;
    },
    taskRuns: async (id: string) => runs[id] ?? [],
    productWear: async () => ({ hours: 0, uses: 0, lastOn: null }),

    giving: async (): Promise<Giving> => {
      const heads = people().filter((p) => p.headOfHousehold).map((p) => ({ id: p.id, name: p.name }));
      const candles = products().find((p) => p.name === 'Candles');
      const given = gifts.filter((g) => g.status === 'given' && g.productId === candles?.id).reduce((s, g) => s + (g.quantity ?? 0), 0);
      return {
        floorDays: 90, foodDays: 120, waterDays: 30, reserve: [], nearExpiry: [], unrated: 2, teachers: [{ person: 'Pat', skill: 'Canning' }], heads,
        surplus: candles ? [{ productId: candles.id, name: 'Candles', category: 'Utilities', unit: 'each', onHand: 120 - given, keep: 95, givable: 25 - given }] : [],
        pending: gifts.filter((g) => g.status === 'pending'), history: gifts.filter((g) => g.status !== 'pending'),
      };
    },
    logGift: async (g: GiftInput) => {
      if (!g.recipient.trim()) throw 'Who received it? A name, family or group is enough.';
      if (g.kind === 'surplus' && (g.quantity ?? 0) > 25) throw 'That would go below the 3-month floor. Up to 25 can be given from surplus.';
      const status = g.kind === 'surplus' && !g.approvedBy ? 'pending' : 'given';
      const what = g.kind === 'money' ? `$${g.amountUsd}` : g.kind === 'skill' ? `${g.hours} hours: ${g.description}` : `${g.quantity} each of Candles`;
      gifts.push({ id: nid('gift'), givenOn: g.givenOn, recipient: g.recipient, circle: null, kind: g.kind, what, status, approvedBy: null, productId: g.productId, quantity: g.quantity });
      return gifts[gifts.length - 1].id!;
    },
    approveGift: async (id: string, approver: string) => {
      const g = gifts.find((x) => x.id === id)!;
      g.status = 'given';
      g.approvedBy = people().find((p) => p.id === approver)!.name;
    },
    declineGift: async (id: string) => {
      gifts.find((x) => x.id === id)!.status = 'declined';
    },
  };
}
