/**
 * A fake of the Table's commands for the screen tests (the Table window and Go to the Table).
 * The real protocol, sealing, digest, floor, locks and preview are tested in Rust
 * (src-tauri/src/community/table_tests.rs and nearby.rs); this fake mirrors the rules closely
 * enough to drive the window: locks refuse, a floor warning asks for a reason, a proposal needs a
 * head ticked, the other side's moves arrive as events.
 */
import type { AddToInventory, ExchangeLine, PutAway, ReceivedGood, SealLine, SealPlan, ExchangeView, NearbyEvent, Placed, PutInput, TableItem, TablePreview, TableView, TheirSide, Tray } from '../src/lib/api';

type Peer = { id: string; name: string; revokedOn: string | null };

export function tableFake(peers: () => Peer[], heads: () => string[]) {
  let view: TableView | null = null;
  let others: TableView[] = [];
  let seatKind: 'table' | 'fellowship' | 'village' = 'table';
  let n = 0;
  const listeners = new Set<(e: NearbyEvent) => void>();
  const emergencyListeners = new Set<(on: boolean) => void>();
  const calls: string[] = [];
  let closed = false;
  let openedFor: string | null = null;
  const records: ExchangeView[] = [];
  // Inventory › Just received: what came from the Table and is not yet put away.
  const received: ReceivedGood[] = [];

  const emit = () => {
    if (!view) return;
    view.status = status(view);
    const v = structuredClone(view);
    listeners.forEach((f) => f({ kind: 'table', view: v }));
  };
  const status = (v: TableView): TableView['status'] => {
    if (v.cancelled) return 'cancelled';
    if (v.agreed && [...v.ours, ...v.theirs].every((p) => p.handedOn)) return 'completed';
    if (v.agreed) return 'agreed';
    if (v.proposal) return v.proposal.bySide === 'ours' ? 'proposed_by_you' : 'proposed_by_them';
    return v.countered ? 'countered' : 'draft';
  };
  const said = (side: 'ours' | 'theirs', text: string) => view!.said.push({ side, text });
  const changed = () => {
    if (view!.proposal) {
      view!.proposal = null;
      view!.countered = true;
    }
  };
  const need = () => {
    if (!view || view.phase !== 'seated') throw 'They are not at the table yet.';
    return view;
  };

  const tray: Tray = {
    goods: [
      { productId: 'p-beans', name: 'Beans', category: 'Food and Water', code: 1, subcategory: 'Canned', unit: 'can', onHand: 10, days: 12, cue: 'ok', kept: false, lock: null, reserve: true, givable: 0 },
      { productId: 'p-rx', name: 'Lisinopril', category: 'Medicine', code: 2, subcategory: 'Prescription medications', unit: 'tablet', onHand: 30, days: 30, cue: 'ok', kept: false, lock: 'Prescription items cannot be exchanged.', reserve: false, givable: 0 },
      { productId: 'p-ladder', name: 'Extension ladder', category: 'General', code: 8, subcategory: null, unit: 'each', onHand: 1, days: null, cue: 'ok', kept: true, lock: null, reserve: false, givable: 1 },
    ],
    skills: [{ skill: 'Canning', people: ['Mary'] }],
    prepared: [
      { id: 'vi-1', list: 'bring', what: 'Two dozen eggs', productId: null, quantity: 24, unit: 'each', tableKind: 'good' },
      { id: 'vi-2', list: 'promise', what: 'Help with the roof', productId: null, quantity: null, unit: null, tableKind: 'service' },
      { id: 'vi-3', list: 'promise', what: 'Teach canning', productId: null, quantity: null, unit: null, tableKind: 'skill' },
    ],
    firearmsAllowed: false,
  };
  const their: TheirSide = {
    receivedOn: '2026-11-29', stale: false,
    coverage: [{ lifeline: 'Water', days: 9, status: 'low' }],
    offers: ['Firewood'], needs: ['Water'], skills: [{ skill: 'Chainsaw care', people: [] }],
    relationship: 'Village', fingerprint: ['acid', 'acorn', 'acre', 'acts', 'afar', 'affix'], lastExchange: null,
  };

  const fake = {
    tableOpenSeats: async (kind: string, ps: string[]) => {
      calls.push(`seats:${kind}:${ps.join(",")}`);
    },
    tableOpen: async (peer: string) => {
      const p = peers().find((x) => x.id === peer && !x.revokedOn);
      if (!p) throw 'The Table is only for a household you have met and paired with in person. Meet them first.';
      openedFor = peer;
      view = {
        peerId: p.id, peer: p.name, phase: 'looking', note: null, news: false, ours: [], theirs: [], theirLists: { offers: [], needs: [] }, divisions: [],
        proposal: null, countered: false, agreed: null, cancelled: null, said: [], status: 'draft', history: [],
      };
    },
    tableView: async () => (view ? structuredClone(view) : null),
    // ----- seats (2026-12-01): one household by default; _tableSeveral adds two more at a Fellowship table.
    tableSeats: async () => {
      if (!view) return null;
      const tables = [structuredClone(view), ...others.map((o) => structuredClone(o))];
      return { kind: seatKind, focus: view.peerId, tables, unpaired: 0, max: seatKind === 'table' ? 2 : 9 };
    },
    tableFocus: async (peer: string) => {
      calls.push(`focus:${peer}`);
      const i = others.findIndex((o) => o.peerId === peer);
      if (i < 0) return;
      const was = view!;
      view = others[i];
      others[i] = was;
    },
    tableTheirSideOf: async (peer: string) => ({ ...structuredClone(their), offers: peer === 'p-brown' ? ['Firewood', 'Seed potatoes'] : ['Firewood'] }),
    tableGoes: async (errand: string, going: boolean) => {
      calls.push(`goes:${errand}:${going}`);
      const v = need();
      v.goes = (v.goes ?? []).filter((g) => !(g.side === 'ours' && g.errand === errand));
      if (going) v.goes.push({ side: 'ours', errand, by: 'Smith, Elm St.' });
      emit();
    },
    tableLeave: async () => {
      calls.push('leave');
      view = null;
    },
    tableTray: async () => structuredClone(tray),
    tableTheirSide: async () => structuredClone(their),
    tablePut: async (input: PutInput) => {
      const v = need();
      const g = tray.goods.find((x) => x.productId === input.productId);
      if (g?.lock) return { ok: false, refusal: { kind: 'locked' as const, text: g.lock } };
      if (input.item.kind === 'loan' && !input.item.due) return { ok: false, refusal: { kind: 'invalid' as const, text: `When should ${input.item.what} come back? A loan needs a date due back.` } };
      if (g && g.reserve && input.item.kind === 'good' && !input.reason?.trim())
        return { ok: false, refusal: { kind: 'warning' as const, warnings: [`Giving ${input.item.quantity} ${g.unit} of ${g.name} takes the household below its 3-month supply (the prudence floor): 0 can be given without going under it.`] } };
      if (input.reason) calls.push(`reason:${input.reason}`);
      // The same id changes the line (author, 2026-11-30): answers to it start over.
      const old = input.item.id ? [...v.ours, ...v.theirs].find((x) => x.item.id === input.item.id) : null;
      if (old) {
        old.item = { ...input.item };
        old.reply = null;
        changed();
        said('ours', `You changed it to ${input.item.quantity ?? ''} ${input.item.what}.`);
        emit();
        return { ok: true, refusal: null };
      }
      const item: TableItem = { ...input.item, id: `t-${++n}` };
      const p: Placed = { item, reply: null, placedBy: 'ours', handedOn: null };
      (item.requested ? v.theirs : v.ours).push(p);
      changed();
      said('ours', item.requested ? `You asked for ${item.what}.` : `You put ${item.what} on the table.`);
      emit();
      return { ok: true, refusal: null };
    },
    // Cut and choose: the same rules as the Rust engine (table_tests.rs), on this side only.
    tableDivide: async (what: string, shares: string[], dividerHolds: boolean, agreed: string[]) => {
      const v = need();
      if (!agreed.length) throw 'Tick your name first: John or Mary.';
      if (!what.trim()) throw 'Write a few words saying what is being divided.';
      if (shares.some((x) => !x.trim())) throw 'Write what is in each share.';
      v.divisions.push({ id: `d-${++n}`, what: what.trim(), shares: [shares[0].trim(), shares[1].trim()], dividedBy: 'ours', by: 'John', dividerHolds, chosen: null, chosenBy: null });
      changed();
      said('ours', `John divided ${what} into two shares.`);
      emit();
    },
    tableChoose: async (id: string, pick: number, agreed: string[]) => {
      const v = need();
      if (!agreed.length) throw 'Tick your name first: John or Mary.';
      const d = v.divisions.find((x) => x.id === id)!;
      if (d.dividedBy === 'ours') throw 'You divided this one, so they choose.';
      d.chosen = pick;
      d.chosenBy = 'John';
      // They divided; we chose. Whoever holds it gives the other its share.
      const holderOurs = !d.dividerHolds;
      const got = holderOurs ? 1 - pick : pick;
      const item: TableItem = { id: d.id, kind: 'good', what: `${d.what}: ${d.shares[got]}`, quantity: null, details: `Cut and choose: ${d.by} divided ${d.what}, and John chose. The other share stays with the giver: ${d.shares[1 - got]}.` };
      const line: Placed = { item, reply: { answer: 'yes', by: holderOurs ? d.by : 'John', waiting: false }, placedBy: holderOurs ? 'ours' : 'theirs', handedOn: null };
      (holderOurs ? v.ours : v.theirs).push(line);
      changed();
      said('ours', `John chose share ${pick + 1} of ${d.what}.`);
      emit();
    },
    tableTake: async (id: string) => {
      const v = need();
      v.divisions = v.divisions.filter((d) => d.id !== id);
      v.ours = v.ours.filter((p) => p.item.id !== id);
      v.theirs = v.theirs.filter((p) => p.item.id !== id);
      changed();
      said('ours', 'You took something off the table.');
      emit();
    },
    tableClear: async (side: 'ours' | 'theirs') => {
      const v = need();
      v[side] = v[side].filter((p) => p.placedBy !== 'ours');
      emit();
    },
    tableAnswer: async (id: string, answer: 'yes' | 'no' | 'talk', agreed: string[]) => {
      const v = need();
      if (!agreed.length) throw 'Tick your name first: John or Mary.';
      const p = [...v.ours, ...v.theirs].find((x) => x.item.id === id)!;
      p.reply = { answer, by: 'John', waiting: false };
      said('ours', `John said ${answer} to ${p.item.what}.`);
      emit();
    },
    tableSay: async (text: string) => {
      need();
      said('ours', `You: ${text}`);
      emit();
    },
    tablePropose: async (agreed: string[]) => {
      const v = need();
      if (!agreed.some((a) => heads().includes(a))) throw 'Tick your name first: John or Mary.';
      const open = v.divisions.find((d) => d.chosen == null);
      if (open) throw `${open.what} is divided but no share is chosen yet. Choose, or withdraw the division, before proposing.`;
      v.proposal = { bySide: 'ours', by: 'John', digest: 'd' };
      v.countered = false;
      said('ours', 'John proposed this exchange.');
      emit();
    },
    tableAccept: async (agreed: string[]) => {
      const v = need();
      if (!agreed.length) throw 'Tick your name first: John or Mary.';
      if (v.proposal?.bySide !== 'theirs') throw 'There is no proposal from them to accept.';
      v.agreed = { number: '482 913', digest: 'd', ourBy: 'John', theirBy: v.proposal.by, on: '2026-11-29' };
      said('ours', 'John accepted. Agreed: both screens show 482 913.');
      emit();
    },
    tableCounter: async () => {
      const v = need();
      v.proposal = null;
      v.countered = true;
      emit();
    },
    tableDecline: async (reason: string) => {
      const v = need();
      v.proposal = null;
      said('ours', `You declined the proposal: ${reason}`);
      emit();
    },
    tableHanded: async (id: string) => {
      const v = need();
      v.ours.find((p) => p.item.id === id)!.handedOn = '2026-11-29';
      said('ours', 'You handed it over.');
      emit();
    },
    // Seal and part (author, 2026-11-30): mirrors exchange::seal_plan / seal.
    tableSealPlan: async (): Promise<SealPlan> => {
      const v = need();
      if (!v.agreed) throw 'Nothing has been agreed yet.';
      const today = (p: Placed) => p.item.kind === 'loan' || (p.item.kind === 'good' && !p.item.due);
      const words = (p: Placed) => `${p.item.quantity != null ? `${p.item.quantity} ` : ''}${p.item.what}`;
      const all = [...v.ours.map((p) => ['ours', p] as const), ...v.theirs.map((p) => ['theirs', p] as const)].filter(([, p]) => p.item.kind !== 'info');
      const line = (giver: 'ours' | 'theirs', p: Placed, note: string): SealLine => ({ id: p.item.id, giver, kind: p.item.kind, what: words(p), note });
      return {
        exchangeId: 'ex-1', peer: v.peer, number: v.agreed.number,
        today: all.filter(([, p]) => today(p) && !p.handedOn).map(([g, p]) => line(g, p, g === 'ours' ? '1 → 0 on hand' : 'goes into your inventory at "Just received (to put away)" to be put away')),
        later: all
          .filter(([, p]) => p.item.kind === 'loan' || !today(p))
          .map(([g, p]) => line(g, p, p.item.kind === 'loan' ? (g === 'ours' ? `comes back to you by ${p.item.due}` : `you return it by ${p.item.due}`) : p.item.due ? `on ${p.item.due}` : 'date to agree')),
      };
    },
    tableSeal: async (addReceived: boolean) => {
      const v = need();
      calls.push(`seal:${addReceived}`);
      for (const p of [...v.ours, ...v.theirs]) if (p.item.kind === 'loan' || (p.item.kind === 'good' && !p.item.due)) p.handedOn = '2026-11-29';
      if (addReceived)
        for (const p of v.theirs.filter((x) => x.item.kind === 'good' && !x.item.due))
          received.push({
            lineId: p.item.id, exchangeId: 'ex-1', peer: v.peer, onDate: '2026-11-29', kind: p.item.kind, what: p.item.what, details: p.item.details ?? null,
            productId: 'p-recv', name: p.item.what, categoryId: null, subcategoryId: null, quantity: p.item.quantity ?? 1, unit: p.item.unit ?? null, expiresOn: null,
          });
      emit();
    },
    exchangeReceived: async () => structuredClone(received),
    exchangeLessonReceived: async (line: string) => {
      calls.push(`lesson:${line}`);
      records.flatMap((r) => r.lines).find((x) => x.id === line)!.arrivedOn = '2026-11-29';
    },
    exchangeDismissReceived: async (line: string) => {
      calls.push(`dismiss:${line}`);
      received.splice(received.findIndex((r) => r.lineId === line), 1);
    },
    exchangePutAway: async (input: PutAway) => {
      if (!input.categoryId) throw 'Choose a category.';
      if (!input.locationId) throw 'Choose where it is kept.';
      calls.push(`put:${input.name}:${input.locationId}`);
      received.splice(received.findIndex((r) => r.lineId === input.lineId), 1);
      return 'p-recv';
    },
    /** For tests: something received at the Table, waiting to be put away. */
    _received: (r: Partial<ReceivedGood> & { what: string }) => received.push({ lineId: `r-${++n}`, exchangeId: 'ex-1', peer: 'Jones, Oak Ave.', onDate: '2026-11-29', kind: 'good', details: null, productId: 'p-recv', name: r.what, categoryId: null, subcategoryId: null, quantity: 1, unit: null, expiresOn: null, ...r }),
    tableReopen: async (reason: string) => {
      const v = need();
      if (!v.agreed) throw 'Only an agreed table where nothing has been handed over yet can be reopened.';
      v.agreed = null;
      v.proposal = null;
      v.countered = true;
      said('ours', `You reopened the table to change something${reason ? `: ${reason}` : ''}.`);
      emit();
    },
    tableCancel: async (reason: string) => {
      const v = need();
      v.cancelled = reason;
      emit();
    },
    tableSaveDraft: async () => {
      calls.push('draft');
      return null as never;
    },
    tablePreview: async (): Promise<TablePreview> => ({
      scenario: 'Flood', scenarioId: 'flood', duration: '90 days', days: 90, summary: 'Flood (90 days): Food, Water, Shelter: day 21 → day 18. Runs short before the end.',
      lines: [{ lifeline: 'Food, Water, Shelter', before: 21, after: 18, cue: 'low', text: 'Food, Water, Shelter: day 21 → day 18. Runs short before the end.' }],
    }),
    tableFirearms: async () => tray.firearmsAllowed,
    tableSetFirearms: async (on: boolean) => {
      tray.firearmsAllowed = on;
    },
    exchanges: async () => structuredClone(records),
    exchangeHandOver: async (line: string) => {
      const l = records.flatMap((r) => r.lines).find((x) => x.id === line)!;
      l.handedOn = '2026-11-29';
      for (const r of records) if (r.lines.every((x) => x.handedOn)) r.status = 'completed';
    },
    exchangeArrived: async (line: string) => {
      records.flatMap((r) => r.lines).find((x) => x.id === line)!.arrivedOn = '2026-11-29';
    },
    exchangeAddInventory: async (input: AddToInventory) => {
      calls.push(`add:${input.name}:${input.quantity}:${input.locationId ?? ''}`);
      const l = records.flatMap((r) => r.lines).find((x) => x.id === input.lineId)!;
      l.addedProductId = 'p-new';
      l.arrivedOn ??= input.on;
      return 'p-new';
    },
    exchangeCancel: async (id: string, reason: string) => {
      if (!reason.trim()) throw 'Say why it is cancelled.';
      Object.assign(records.find((r) => r.id === id)!, { status: 'cancelled', cancelReason: reason });
    },
    exchangeNotes: async (id: string, _notes: string | null, review: string | null) => {
      records.find((r) => r.id === id)!.reviewNote = review;
    },
    /** For tests: an exchange agreed at the Table with the first paired household. */
    _exchangeRecord: () => {
      const p = peers()[0];
      const line = (id: string, giver: 'ours' | 'theirs', kind: ExchangeLine['kind'], what: string, extra: Partial<ExchangeLine> = {}): ExchangeLine => ({
        id, giver, kind, what, quantity: null, unit: null, due: null, details: null, categoryCode: null, subcategory: null, expiresOn: null,
        productId: null, floorReason: null, handedOn: null, arrivedOn: null, addedProductId: null, ...extra,
      });
      records.push({
        id: 'ex-1', peerId: p.id, peer: p.name, status: 'agreed', onDate: '2026-11-29', number: '482 913', ourBy: 'John and Mary', theirBy: 'Tom and Ann',
        notes: null, reviewNote: null, cancelReason: null, completedOn: null, history: ['2026-11-29T10:00:00Z John and Mary proposed this exchange.'],
        lines: [
          line('l-1', 'ours', 'service', 'Help split firewood', { due: '2026-12-02' }),
          line('l-2', 'theirs', 'good', 'Eggs', { quantity: 24, unit: 'each', categoryCode: 1, handedOn: '2026-11-29', expiresOn: '2026-12-20' }),
        ],
      });
    },
    onTable: async (cb: (e: NearbyEvent) => void) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    onEmergencyMode: async (cb: (on: boolean) => void) => {
      emergencyListeners.add(cb);
      return () => emergencyListeners.delete(cb);
    },
    announceEmergencyMode: async (on: boolean) => emergencyListeners.forEach((f) => f(on)),
    closeThisWindow: async () => {
      closed = true;
    },
    // ----- for tests: the other household -----
    _tableSeat: () => {
      view!.phase = 'seated';
      view!.news = true;
      view!.link = 'Bluetooth';
      view!.theirLists = { offers: [{ id: 'o1', kind: 'good', what: 'Firewood', quantity: 1, unit: 'cord', details: null }], needs: [{ id: 'n1', kind: 'good', what: 'Water', quantity: null, unit: null, details: null }] };
      emit();
    },
    _tableTheirPut: (item: Partial<TableItem> & { what: string }) => {
      const it: TableItem = { id: `x-${++n}`, kind: 'good', quantity: null, ...item };
      (it.requested ? view!.ours : view!.theirs).push({ item: it, reply: null, placedBy: 'theirs', handedOn: null });
      changed();
      said('theirs', `${view!.peer} put ${it.what} on the table.`);
      emit();
    },
    _tableTheirDivide: (what: string, shares: [string, string], dividerHolds: boolean) => {
      view!.divisions.push({ id: `d-${++n}`, what, shares, dividedBy: 'theirs', by: 'Tom', dividerHolds, chosen: null, chosenBy: null });
      changed();
      said('theirs', `Tom divided ${what} into two shares for you to choose.`);
      emit();
    },
    _tableTheirPropose: () => {
      view!.proposal = { bySide: 'theirs', by: 'Tom and Ann', digest: 'd' };
      said('theirs', 'Tom and Ann proposed this exchange.');
      emit();
    },
    _tableTheirAccept: () => {
      view!.agreed = { number: '482 913', digest: 'd', ourBy: 'John', theirBy: 'Tom and Ann', on: '2026-11-29' };
      emit();
    },
    _tableRefused: () => {
      view!.note = 'A message at the table was altered or not really from them. It was refused.';
      emit();
    },
    _tableOpenedFor: () => openedFor,
    /** For tests: a Fellowship table with two more households seated (Brown, and one not here yet). */
    _tableSeveral: () => {
      seatKind = 'fellowship';
      const mk = (peerId: string, peer: string, phase: TableView['phase']): TableView => ({
        ...structuredClone(view!), peerId, peer, phase, ours: [], theirs: [], said: [], history: [], goes: [],
        theirLists: { offers: [{ id: `o-${peerId}`, kind: 'good', what: 'Firewood', quantity: 1, unit: 'cord', details: null }], needs: [] },
      });
      others = [mk('p-brown', 'Brown, Pine Rd.', 'seated'), mk('p-white', 'White, Ash Ln.', 'looking')];
    },
    /** For tests: another household says it will go on an errand. */
    _tableTheirGoes: (errand: string) => {
      view!.goes = [...(view!.goes ?? []), { side: 'theirs', errand, by: view!.peer }];
      emit();
    },
    _tableClosed: () => closed,
    _tableCalls: () => calls,
  };
  return fake;
}
