<!--
  The Table: its own window (docs/features/exchange-table.md, decisions of 2026-11-29 in §12).

  Five regions, laid out like a table between two households (layout only; nothing copied):

    THEY HAVE          | THEIR CARD                 | YOU HAVE
    what they shared   | name, VERIFIED, six words, | our inventory, skills, prepared list
    and their lists    | relationship, status       | (local only; locks greyed with the reason)
    -------------------+----------------------------+-------------------
    THEY OFFER         | STATUS LINE AND ACTIONS    | YOU OFFER
    (on the table)     | approval, impact preview   | (on the table)

  Everything placed or said crosses sealed and signed (src-tauri/src/community/table.rs); this
  window only shows the table the backend holds and sends what the household chooses. In
  emergency mode it turns into a text screen: the same regions stacked, actions numbered.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    api,
    TABLE_KINDS,
    type CommunityView,
    type NearbyEvent,
    type Placed,
    type TableKind,
    type TablePreview,
    type TableView,
    type TheirSide,
    type Tray,
    type TrayGood,
    type SealPlan,
    type SeatsView,
    type Errand,
  } from '../api';
  import ApprovalBox from '../components/ApprovalBox.svelte';
  import { prefs } from '../stores/prefs.svelte';

  let ready = $state<'loading' | 'locked' | 'ready'>('loading');
  let view = $state<TableView | null>(null);
  let tray = $state<Tray | null>(null);
  let their = $state<TheirSide | null>(null);
  let comm = $state<CommunityView | null>(null);
  let agreed = $state<string[]>([]);
  let err = $state('');
  let notice = $state('');
  let preview = $state<TablePreview | null>(null);
  let emergency = $state(false);
  let declining = $state(false);
  let declineWhy = $state('');
  let cancelling = $state(false);
  let reopening = $state(false);
  let reopenWhy = $state('');
  let cancelWhy = $state('');
  let selected = $state<string | null>(null);
  let live = $state('');

  // ----- seats (author, 2026-11-30 and 2026-12-01): several households at one table, each pair on its own
  // sealed table. The window deals with one household at a time (the focus); "They have" shows everyone's.
  let seats = $state<SeatsView | null>(null);
  let views = $state<Record<string, TableView>>({});
  let theirAll = $state<Record<string, TheirSide>>({});
  let unpaired = $state(0);
  let errands = $state<Errand[]>([]);
  const several = $derived(!!seats && seats.kind !== 'table');
  const seatedViews = $derived(Object.values(views).filter((v) => v.phase === 'seated'));
  async function loadSeats() {
    seats = await api.tableSeats().catch(() => null);
    if (!seats) return;
    unpaired = seats.unpaired;
    const m: Record<string, TableView> = {};
    for (const t of seats.tables) m[t.peerId] = t;
    views = m;
    if (several) {
      errands = await api.errands().catch(() => []);
      for (const t of seats.tables.filter((t) => t.phase === 'seated')) loadTheirs(t.peerId);
    }
  }
  async function loadTheirs(peer: string) {
    try {
      theirAll = { ...theirAll, [peer]: await api.tableTheirSideOf(peer) };
    } catch {
      /* not yet seated */
    }
  }
  /** Deal with this household now. */
  async function focusOn(peer: string) {
    if (!seats || seats.focus === peer) return;
    try {
      await api.tableFocus(peer);
      seats = { ...seats, focus: peer };
      form = null;
      dividing = null;
      lastStatus = '';
      lastOurs = '';
      selected = null;
      if (views[peer]) onView(views[peer]);
      say(`Dealing with ${views[peer]?.peer ?? 'them'} now.`);
      await loadSides();
    } catch (e) {
      fail(e);
    }
  }
  /** Everything every seated household offers, with whose it is (one entry per thing). */
  type Offer = { what: string; kind: TableKind; quantity: number | null; unit: string | null; prepared: boolean; from: { peer: string; name: string }[] };
  const offersAll = $derived.by(() => {
    const m = new Map<string, Offer>();
    const add = (peer: string, name: string, what: string, kind: TableKind, quantity: number | null, unit: string | null, prepared: boolean) => {
      const k = `${kind}|${what.trim().toLowerCase()}`;
      const o = m.get(k) ?? { what, kind, quantity, unit, prepared, from: [] };
      if (!o.from.some((f) => f.peer === peer)) o.from.push({ peer, name });
      m.set(k, o);
    };
    for (const v of seatedViews) {
      for (const o of v.theirLists.offers) add(v.peerId, v.peer, o.what, o.kind, o.quantity ?? null, o.unit ?? null, true);
      for (const o of theirAll[v.peerId]?.offers ?? []) add(v.peerId, v.peer, o, 'good', null, null, false);
      for (const s of theirAll[v.peerId]?.skills ?? []) add(v.peerId, v.peer, `Teach us ${s.skill.toLowerCase()}`, 'skill', null, null, false);
    }
    return [...m.values()].sort((a, b) => a.what.localeCompare(b.what));
  });
  /** When two or more have the same thing: whose to ask (author: "a drop down menu to choose the attribution"). */
  let fromPick = $state<Record<string, string>>({});
  async function askFrom(o: Offer) {
    const k = `${o.kind}|${o.what.trim().toLowerCase()}`;
    const peer = fromPick[k] || o.from[0].peer;
    await focusOn(peer);
    askFor(o.kind, o.what, o.quantity, o.unit, o.prepared);
  }
  /** Who goes?: each errand, who said they will go, and our own word. */
  const goers = (errand: string) => {
    const out: { who: string; ours: boolean }[] = [];
    for (const v of seatedViews) {
      for (const g of v.goes ?? []) {
        if (!g.errand.toLowerCase().includes(errand.toLowerCase()) && !errand.toLowerCase().includes(g.errand.toLowerCase())) continue;
        const who = g.side === 'ours' ? 'You' : v.peer;
        if (!out.some((o) => o.who === who)) out.push({ who, ours: g.side === 'ours' });
      }
    }
    return out;
  };
  const goes = (errand: string, going: boolean) => act(() => api.tableGoes(errand, going), going ? `You said you will go: ${errand}.` : `You will not go: ${errand}.`);

  // The lay-down form: one line, ours to give or theirs asked for.
  type Form = {
    ask: boolean; kind: TableKind; what: string; quantity: number | null; unit: string; due: string; details: string;
    productId: string | null; prepared: boolean; warnings: string[] | null; reason: string; max: number | null;
    /** Changing a line already on the table (author, 2026-11-30): its id; null for a new line. */
    editId: string | null;
    /** Who teaches it, or who does the work (crosses with this line only, by our choice). */
    by: string;
  };
  let form = $state<Form | null>(null);

  const KIND = Object.fromEntries(TABLE_KINDS) as Record<TableKind, string>;
  const STATUS: Record<string, string> = {
    draft: 'Draft',
    proposed_by_you: 'Proposed by you',
    proposed_by_them: 'Proposed by them',
    countered: 'Countered',
    agreed: 'Agreed',
    completed: 'Completed',
    cancelled: 'Cancelled',
  };

  const open = $derived(!!view && view.phase === 'seated' && !view.agreed && !view.cancelled);
  const seated = $derived(view?.phase === 'seated');
  // Agreed, but nothing has changed hands yet (information counts as given when agreed).
  const canReopen = $derived(!!view?.agreed && !view.cancelled && [...view.ours, ...view.theirs].every((p) => p.item.kind === 'info' || !p.handedOn));
  const empty = $derived(!view || (view.ours.length === 0 && view.theirs.length === 0));
  const stack = $derived(prefs.textScale >= 150);
  const lastSaid = $derived(view?.said.length ? view.said[view.said.length - 1].text : null);

  function say(m: string) {
    live = '';
    tick().then(() => (live = m));
  }
  function fail(e: unknown) {
    err = String(e).replace(/^Error: /, '');
    say(err);
  }

  async function loadSides() {
    try {
      [tray, their] = await Promise.all([api.tableTray(), api.tableTheirSide()]);
    } catch (e) {
      fail(e);
    }
  }

  async function loadDeciders() {
    try {
      comm = await api.community();
    } catch {
      /* keep what we had */
    }
  }

  let lastStatus = '';
  let lastOurs = '';
  function onView(v: TableView) {
    const was = view;
    view = v;
    if (v.status !== lastStatus) {
      lastStatus = v.status;
      say(`Status: ${STATUS[v.status]}.${v.agreed && v.status === 'agreed' ? ` Both screens show ${v.agreed.number}.` : ''}${v.status === 'proposed_by_them' ? ' Tick your name, then Accept, Counter or Decline.' : ''}`);
      // Who may decide is read again when a proposal arrives (a head may have been marked
      // in the main window since this one opened).
      if (v.status === 'proposed_by_them') loadDeciders();
    }
    if (v.said.length && (!was || v.said.length !== was.said.length)) say(v.said[v.said.length - 1].text);
    if (v.note && v.note !== was?.note) say(v.note);
    if (v.link && v.phase === 'seated' && was?.link !== v.link) say(`Connected by ${v.link}.`);
    if (v.news && !was?.news) loadSides();
    // The impact preview follows what we put on the table.
    const ours = JSON.stringify(v.ours.filter((p) => !p.handedOn).map((p) => [p.item.id, p.item.quantity]));
    if (ours !== lastOurs) {
      lastOurs = ours;
      refreshPreview();
    }
    if (v.ours.some((p) => p.handedOn) || v.status === 'completed') loadSides();
  }

  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  function refreshPreview() {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(async () => {
      try {
        preview = view && view.ours.length ? await api.tablePreview() : null;
      } catch {
        preview = null;
      }
    }, 300);
  }

  onMount(() => {
    const stops: (() => void)[] = [];
    (async () => {
      try {
        const s = await api.status();
        if (s.phase !== 'unlocked') {
          ready = 'locked';
          return;
        }
        emergency = await api.emergencyMode().catch(() => false);
        comm = await api.community();
        const v = await api.tableView();
        if (v) onView(v);
        await loadSeats();
        await loadSides();
        ready = 'ready';
        stops.push(
          await api.onTable((e: NearbyEvent) => {
            if (e.kind === 'table') {
              const was = views[e.view.peerId];
              views = { ...views, [e.view.peerId]: e.view };
              if (several && e.view.phase === 'seated' && was?.phase !== 'seated') {
                loadTheirs(e.view.peerId);
                say(`${e.view.peer} sat down.`);
              }
              // Several at the table: only the household being dealt with fills the table.
              if (!several || !seats?.focus || e.view.peerId === seats.focus) onView(e.view);
            } else if (e.kind === 'unpaired') unpaired = e.count;
            else if (e.kind === 'network') {
              notice = e.text;
              say(e.text);
            }
            else if (e.kind === 'problem') {
              notice = e.text;
              say(e.text);
            }
          }),
        );
        stops.push(await api.onEmergencyMode((on) => (emergency = on)));
      } catch (e) {
        ready = 'ready';
        fail(e);
      }
    })();
    return () => stops.forEach((s) => s());
  });

  $effect(() => {
    const root = document.documentElement;
    if (emergency) root.dataset.emergency = 'on';
    else delete root.dataset.emergency;
  });

  // ----- laying things down -----
  function fresh(p: Partial<Form>): Form {
    return { ask: false, kind: 'good', what: '', quantity: 1, unit: '', due: '', details: '', productId: null, prepared: false, warnings: null, reason: '', max: null, editId: null, by: '', ...p };
  }
  async function openForm(f: Form) {
    form = f;
    err = '';
    await tick();
    (document.getElementById(f.what ? 'tw-put' : 'tw-what') as HTMLElement | null)?.focus();
  }
  function giveGood(g: TrayGood, loan = false) {
    if (g.lock) return;
    openForm(fresh({ kind: loan ? 'loan' : 'good', what: g.name, quantity: 1, unit: g.unit, productId: g.productId, max: g.onHand }));
  }
  function teach(skill: string) {
    openForm(fresh({ kind: 'skill', what: `Teach ${skill.toLowerCase()}`, quantity: null }));
  }
  function fromPrepared(p: Tray['prepared'][number]) {
    if (p.list === 'talk') {
      api.tableSay(p.what).catch(fail);
      return;
    }
    openForm(
      fresh({
        ask: p.list === 'ask',
        kind: preparedKind(p),
        what: p.what,
        quantity: p.quantity ?? (p.productId ? 1 : null),
        unit: p.unit ?? '',
        productId: p.list === 'ask' ? null : p.productId,
        prepared: true,
      }),
    );
  }
  /** What a prepared line is at the Table: as chosen when it was prepared; older lines are guessed. */
  function preparedKind(p: Tray['prepared'][number]): TableKind {
    // A lesson is a skill, however it was written down (hand-test 2026-11-30).
    if (!p.productId && /^(teach(ing)?|lesson)/i.test(p.what.trim())) return 'skill';
    if (p.tableKind) return p.tableKind;
    return p.productId || p.quantity != null ? 'good' : 'service';
  }
  /** A prepared line already laid down (by its words, as it was put down from the list). */
  function onTable(p: Tray['prepared'][number]): boolean {
    if (!view) return false;
    return [...view.ours, ...view.theirs].some((x) => x.placedBy === 'ours' && x.item.prepared && x.item.what === p.what);
  }
  const notYet = $derived((tray?.prepared ?? []).filter((p) => p.list !== 'talk' && !onTable(p)));
  /** Lay down the whole prepared list at once; anything that needs a reason is left to choose by hand. */
  async function layDownAll() {
    let laid = 0;
    const needReason: string[] = [];
    for (const p of notYet) {
      try {
        const r = await api.tablePut({
          item: {
            id: '', kind: preparedKind(p), what: p.what, quantity: p.quantity ?? (p.productId ? 1 : null),
            unit: p.unit ?? null, due: null, details: null, prepared: true, requested: p.list === 'ask',
          },
          productId: p.list === 'ask' ? null : p.productId,
          reason: null,
        });
        if (r.ok) laid++;
        else needReason.push(p.what);
      } catch (e) {
        needReason.push(p.what);
        fail(e);
      }
    }
    say(
      `${laid === 1 ? '1 thing' : `${laid} things`} from your list laid down.${needReason.length ? ` Choose these one at a time (they need a reason or a date): ${needReason.join(', ')}.` : ''}`,
    );
  }
  function askFor(kind: TableKind, what: string, quantity: number | null = null, unit: string | null = null, prepared = false) {
    openForm(fresh({ ask: true, kind, what, quantity, unit: unit ?? '', prepared }));
  }

  async function put() {
    if (!form) return;
    err = '';
    const f = form;
    try {
      const r = await api.tablePut({
        item: {
          id: f.editId ?? '',
          kind: f.kind,
          what: f.what,
          quantity: f.quantity && f.quantity > 0 ? f.quantity : null,
          unit: f.unit || null,
          due: f.due || null,
          details: withBy(f) || null,
          prepared: f.prepared,
          requested: f.ask,
        },
        productId: f.ask ? null : f.productId,
        reason: f.warnings ? f.reason : null,
      });
      if (r.ok) {
        say(f.editId ? `Changed: ${f.what}.` : f.ask ? `Asked for ${f.what}.` : `${f.what} is on the table.`);
        form = null;
        return;
      }
      const x = r.refusal!;
      if (x.kind === 'warning') {
        form = { ...f, warnings: x.warnings };
        say(`${x.warnings.join(' ')} Give a reason to go ahead.`);
        await tick();
        document.getElementById('tw-reason')?.focus();
      } else {
        fail(x.text);
      }
    } catch (e) {
      fail(e);
    }
  }

  // ----- on the table -----
  // "Taught by Tony Testy." / "Done by Tony Testy." lead the line's note, so the other household knows who.
  const BY = /^(?:Taught|Done) by ([^.]+)\.\s*/;
  function withBy(f: Form): string {
    const note = f.details.replace(BY, '').trim();
    if (!f.by || f.ask || (f.kind !== 'skill' && f.kind !== 'service')) return note;
    return `${f.kind === 'skill' ? 'Taught' : 'Done'} by ${f.by}.${note ? ` ${note}` : ''}`;
  }
  /** Who in this household holds the skill being taught (from the line's words, "Teach canning"). */
  const teachers = $derived.by(() => {
    if (!form || form.kind !== 'skill') return [] as string[];
    const w = form.what.replace(/^teach(ing)? /i, '').toLowerCase();
    return tray?.skills.find((x) => x.skill.toLowerCase() === w)?.people ?? [];
  });
  /** Typing a lesson under Goods: it is a skill (hand-test 2026-11-30). */
  function lessonCheck() {
    if (form && form.kind === 'good' && !form.productId && !form.ask && /^teach(ing)?\b/i.test(form.what.trim())) {
      form.kind = 'skill';
      form.what = '';
      say('Teaching is a skill: choose which one from your household’s skills.');
    }
  }
  /** Change a line we laid down: the same line, so any answer to it and any proposal start over. */
  function change(p: Placed) {
    const i = p.item;
    openForm(
      fresh({
        editId: i.id, ask: !!i.requested, kind: i.kind, what: i.what, quantity: i.quantity, unit: i.unit ?? '', due: i.due ?? '',
        details: (i.details ?? '').replace(BY, ''), by: i.details?.match(BY)?.[1] ?? '', prepared: !!i.prepared,
      }),
    );
  }
  async function take(p: Placed) {
    try {
      await api.tableTake(p.item.id);
    } catch (e) {
      fail(e);
    }
  }
  async function answer(p: Placed, a: 'yes' | 'no' | 'talk') {
    err = '';
    try {
      await api.tableAnswer(p.item.id, a, agreed);
    } catch (e) {
      fail(e);
    }
  }
  function lineKey(e: KeyboardEvent, p: Placed) {
    if ((e.key === 'Delete' || e.key === 'Backspace') && p.placedBy === 'ours' && open) {
      e.preventDefault();
      take(p);
    }
  }

  // ----- actions -----
  async function act(f: () => Promise<unknown>, done?: string) {
    err = '';
    try {
      await f();
      if (done) say(done);
    } catch (e) {
      fail(e);
    }
  }
  // ----- cut and choose (author, 2026-12-01): one divides a shared lot, the other chooses -----
  type DivideForm = { what: string; a: string; b: string; holds: 'us' | 'them' };
  let dividing = $state<DivideForm | null>(null);
  const divided = (id: string) => !!view?.divisions.some((d) => d.id === id);
  async function startDivide() {
    form = null;
    err = '';
    dividing = { what: '', a: '', b: '', holds: 'us' };
    await tick();
    document.getElementById('tw-div-what')?.focus();
  }
  async function divide() {
    if (!dividing) return;
    const d = dividing;
    await act(async () => {
      await api.tableDivide(d.what, [d.a, d.b], d.holds === 'us', agreed);
      dividing = null;
    }, `Divided. ${view?.peer ?? 'They'} choose a share.`);
  }
  const choose = (id: string, pick: number) => act(() => api.tableChoose(id, pick, agreed), `You chose share ${pick + 1}.`);
  const withdraw = (id: string) => act(() => api.tableTake(id), 'The division is withdrawn.');

  const propose = () => act(() => api.tablePropose(agreed));
  const accept = () => act(() => api.tableAccept(agreed));
  const counter = () => act(() => api.tableCounter());
  function askNeed() {
    const p = view?.ours.find((x) => x.item.id === selected) ?? view?.ours[0];
    if (!p) {
      fail('Choose one of your lines first: what would they need for it?');
      return;
    }
    act(() => api.tableSay(`What would you need for ${p.item.what}?`));
  }
  async function makeGift() {
    if (!view) return;
    await act(async () => {
      for (const p of view!.theirs.filter((x) => x.placedBy === 'ours')) await api.tableTake(p.item.id);
      await api.tableSay('Nothing needed in return: it is a gift.');
    });
  }
  async function decline() {
    await act(() => api.tableDecline(declineWhy), 'Declined.');
    declining = false;
    declineWhy = '';
  }
  async function reopen() {
    await act(() => api.tableReopen(reopenWhy), 'The table is open again. Change what you need, then propose again.');
    reopening = false;
    reopenWhy = '';
  }
  async function cancel() {
    await act(() => api.tableCancel(cancelWhy));
    cancelling = false;
    cancelWhy = '';
  }
  const saveDraft = () => act(() => api.tableSaveDraft(), 'Saved to your list for the next visit (Village › Start here › Prepare for a visit).');
  // ----- Seal and part (author, 2026-11-30): one step, with the terms shown first -----
  let seal = $state<SealPlan | null>(null);
  let addReceived = $state(true);
  let sealBox = $state<HTMLDialogElement | null>(null);
  async function openSeal() {
    try {
      seal = await api.tableSealPlan();
    } catch (e) {
      fail(e);
      return;
    }
    await tick();
    if (typeof sealBox?.showModal === 'function') sealBox.showModal();
    else sealBox?.setAttribute('open', '');
    (document.getElementById('tw-seal-go') as HTMLElement | null)?.focus();
  }
  function closeSeal() {
    if (typeof sealBox?.close === 'function') sealBox.close();
    else sealBox?.removeAttribute('open');
    seal = null;
  }
  async function confirmSeal() {
    try {
      await api.tableSeal(addReceived);
    } catch (e) {
      fail(e);
      return;
    }
    closeSeal();
    await leave();
  }
  const giveToday = $derived(seal?.today.filter((l) => l.giver === 'ours') ?? []);
  const getToday = $derived(seal?.today.filter((l) => l.giver === 'theirs') ?? []);
  const getGoods = $derived(getToday.filter((l) => l.kind === 'good' || l.kind === 'loan'));

  async function leave() {
    try {
      await api.tableLeave();
    } catch {
      /* already closed */
    }
    await api.closeThisWindow().catch(() => {});
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey && e.key === 'Enter') {
      e.preventDefault();
      if (view?.status === 'proposed_by_them') accept();
      else if (open) propose();
      return;
    }
    // Emergency text screen: the numbered actions answer to their number.
    if (emergency && !e.ctrlKey && !e.altKey && /^[1-9]$/.test(e.key)) {
      const t = e.target as HTMLElement;
      // Not while typing (a tick box is fine: a number means nothing to it).
      if ((t.tagName === 'INPUT' && !['checkbox', 'radio'].includes((t as HTMLInputElement).type)) || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT') return;
      const a = actions()[Number(e.key) - 1];
      if (a && !a.disabled) {
        e.preventDefault();
        a.run();
      }
    }
  }
  /** Arrow keys move within one panel's list (Tab moves between the panels). */
  function arrows(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const box = e.currentTarget as HTMLElement;
    const items = Array.from(box.querySelectorAll<HTMLElement>('[data-item]'));
    const i = items.indexOf(document.activeElement as HTMLElement);
    const next = items[Math.max(0, Math.min(items.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
    if (next) {
      e.preventDefault();
      next.focus();
    }
  }

  // What can be done now (author, 2026-11-30: easier to use). The ones that fit the moment are
  // shown; the rest wait under "More". In emergency mode all of them are numbered, in this order.
  type Action = { label: string; run: () => void; disabled?: boolean; primary?: boolean; more?: boolean };
  function actions(): Action[] {
    if (!view) return [];
    if (view.agreed && !view.cancelled) {
      const done = view.status === 'completed';
      return [
        { label: 'Seal and part', run: openSeal, primary: true },
        ...(done || !canReopen ? [] : [{ label: 'Reopen to change something…', run: () => (reopening = true) }]),
        ...(done ? [] : [{ label: 'Cancel this exchange…', run: () => (cancelling = true), more: true }]),
      ];
    }
    const leaveIt: Action = { label: 'Leave without sealing', run: leave, more: !empty };
    const extras: Action[] = [
      { label: 'Ask what they need for this', run: askNeed, disabled: !open || view.ours.length === 0, more: true },
      { label: 'Make it a gift', run: makeGift, disabled: !open || view.ours.length === 0, more: true },
      { label: 'Save as draft', run: saveDraft, disabled: empty, more: true },
    ];
    if (view.status === 'proposed_by_them') {
      return [
        { label: 'Accept', run: accept, primary: true, disabled: !seated },
        { label: 'Counter', run: counter, disabled: !open },
        { label: 'Decline', run: () => (declining = true), disabled: !open },
        ...extras,
        leaveIt,
      ];
    }
    if (view.status === 'proposed_by_you') {
      return [{ label: 'Withdraw my proposal', run: counter, disabled: !open }, ...extras, leaveIt];
    }
    return [{ label: 'Propose this exchange', run: propose, primary: true, disabled: !open || empty }, ...extras, leaveIt];
  }
  /** What the status means for you, in a few words, beside the buttons. */
  const nextStep = $derived.by(() => {
    if (!view || view.phase !== 'seated') return '';
    if (view.agreed && !view.cancelled) return view.status === 'completed' ? 'Everything is handed over.' : 'Agreed. Seal and part when you are ready, or reopen to fix a mistake.';
    if (view.status === 'proposed_by_them') return 'They proposed. Tick your name, then Accept, Counter or Decline.';
    if (view.status === 'proposed_by_you') return `Waiting for ${view.peer} to accept.`;
    if (empty) return 'Put something on the table, or ask for something of theirs.';
    return 'When the table looks right to you both, tick your name and propose.';
  });

  function amount(p: { quantity?: number | null; unit?: string | null }) {
    if (p.quantity == null) return '';
    return `${p.quantity}${p.unit ? ` ${p.unit}` : ''} `;
  }
  function when(p: Placed) {
    if (!p.item.due) return '';
    return p.item.kind === 'loan' ? `back by ${p.item.due}` : `on ${p.item.due}`;
  }
  function tag(p: Placed, side: 'ours' | 'theirs'): string | null {
    if (p.handedOn) return 'HANDED OVER';
    const yes = p.reply?.answer === 'yes' && !p.reply.waiting;
    if (p.item.requested && !yes) return side === 'theirs' ? 'REQUESTED' : 'THEY ASKED';
    if (p.reply?.answer === 'yes' && p.reply.waiting) return 'WAITING FOR THE OTHER HEAD';
    if (p.reply) return p.reply.answer === 'yes' ? 'YES' : p.reply.answer === 'no' ? 'NO' : "LET'S TALK";
    return null;
  }
  const goods = $derived(tray?.goods.filter((g) => !g.kept) ?? []);
  let findGood = $state('');
  const shownGoods = $derived(findGood.trim() ? goods.filter((g) => g.name.toLowerCase().includes(findGood.trim().toLowerCase())) : goods);
  const kept = $derived(tray?.goods.filter((g) => g.kept) ?? []);
  const cueWord = { ok: 'OK', low: 'LOW', out: 'OUT' } as const;
</script>

<svelte:window {onkeydown} />

<div class="sr-only" role="status" aria-live="polite" aria-atomic="true">{live}</div>

{#if ready === 'loading'}
  <main class="tw"><p role="status">Opening the Table…</p></main>
{:else if ready === 'locked'}
  <main class="tw"><h1>The Table</h1><p>Unlock Adjuvandum in its main window first, then go to the Table again.</p></main>
{:else if !view}
  <main class="tw">
    <h1>The Table</h1>
    <p>No table is open. Choose <strong>Go to the Table</strong> in the Village.</p>
    <button type="button" onclick={() => api.closeThisWindow()}>Close this window</button>
  </main>
{:else if emergency}
  <!-- Emergency mode: a text screen, the same regions stacked; actions by number. -->
  <main class="tw term" aria-label={`The Table with ${view.peer}, text view`}>
    <h1>The Table: {view.peer}</h1>
    {#if several}{@render seatStrip()}{/if}
    <p>{view.peer} · {their?.relationship ?? ''} · VERIFIED · {STATUS[view.status]}{view.agreed ? ` · ${view.agreed.number}` : ''}{view.link && view.phase === 'seated' ? ` · by ${view.link}` : ''}</p>
    {#if view.phase === 'looking'}<p role="status">Looking for {view.peer} on this network…</p>{/if}
    {#if view.note}<p class="warn">{view.note}</p>{/if}
    <h2>They have</h2>
    <ul>
      {#each view.theirLists.offers as o (o.id)}<li><button type="button" disabled={!open} onclick={() => askFor(o.kind, o.what, o.quantity, o.unit, true)}>{amount(o)}{o.what}</button></li>{/each}
      {#each their?.offers ?? [] as o (o)}<li><button type="button" disabled={!open} onclick={() => askFor('good', o)}>{o}</button></li>{/each}
      {#each view.theirLists.needs as n (n.id)}<li>▲ They need: {n.what}</li>{/each}
    </ul>
    <h2>You have</h2>
    <ul>
      {#each tray?.prepared ?? [] as p (p.id)}<li><button type="button" disabled={!open} onclick={() => fromPrepared(p)}>{p.list}: {amount(p)}{p.what}</button></li>{/each}
      {#each tray?.goods ?? [] as g (g.productId)}<li><button type="button" disabled={!open || !!g.lock} onclick={() => giveGood(g, g.kept)}>{g.name}: {g.onHand} {g.unit}{g.lock ? ` (locked: ${g.lock})` : ''}{g.reserve ? ' (RESERVE)' : ''}</button></li>{/each}
    </ul>
    <h2>On the table</h2>
    <p>They give:</p>
    <ul>{#each view.theirs as p (p.item.id)}<li>{KIND[p.item.kind]}: {amount(p.item)}{p.item.what} {when(p)} {tag(p, 'theirs') ?? ''}</li>{/each}</ul>
    <p>You give:</p>
    <ul>{#each view.ours as p (p.item.id)}<li>{KIND[p.item.kind]}: {amount(p.item)}{p.item.what} {when(p)} {tag(p, 'ours') ?? ''}</li>{/each}</ul>
    {#if preview}<p>Impact: {preview.summary}</p>{/if}
    {#if lastSaid}<p>{lastSaid}</p>{/if}
    {#if form}
      {@render layDown()}
    {/if}
    <ApprovalBox id="tw-e-approve" deciders={comm?.deciders ?? null} problem={comm?.decidersProblem ?? null} bind:agreed />
    {#if !view.agreed && !view.cancelled}{@render shared()}{/if}
    <h2>Actions</h2>
    <ol class="numbered">
      {#each actions() as a, i (a.label)}<li><button type="button" disabled={a.disabled} onclick={a.run}>{i + 1}. {a.label}</button></li>{/each}
    </ol>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
  </main>
{:else}
  <main class="tw grid" class:stack aria-label={`The Table with ${view.peer}`}>
    <!-- THEY HAVE -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the lines inside the panel) -->
    <section class="panel they-have" aria-labelledby="tw-th" tabindex="-1" onkeydown={arrows}>
      <h2 id="tw-th">They have</h2>
      {#if several}
        {@render everyoneHas()}
      {:else}
      {#if their?.receivedOn}
        <p class="hint">What they shared, {their.receivedOn}{#if their.stale}<span class="stale"> STALE</span>{/if}</p>
      {/if}
      {#if view.theirLists.offers.length}
        <h3>On their list for you</h3>
        <ul role="list">
          {#each view.theirLists.offers as o (o.id)}
            <li><button type="button" data-item disabled={!open} ondblclick={() => askFor(o.kind, o.what, o.quantity, o.unit, true)} onclick={() => askFor(o.kind, o.what, o.quantity, o.unit, true)} aria-label={`Ask for ${amount(o)}${o.what}`}>{amount(o)}{o.what}</button></li>
          {/each}
        </ul>
      {/if}
      {#each TABLE_KINDS as [k, label] (k)}
        {@const items = k === 'good' ? their?.offers ?? [] : k === 'skill' ? (their?.skills ?? []).map((s) => s.skill) : []}
        {#if items.length}
          <h3>{label}</h3>
          <ul role="list">
            {#each items as o (o)}
              <li><button type="button" data-item disabled={!open} onclick={() => askFor(k === 'skill' ? 'skill' : 'good', k === 'skill' ? `Teach us ${o.toLowerCase()}` : o)} aria-label={`Ask for ${o}`}>{o}</button></li>
            {/each}
          </ul>
        {/if}
      {/each}
      {#if view.theirLists.needs.length || their?.needs.length}
        <h3>They need</h3>
        <ul role="list">
          {#each view.theirLists.needs as n (n.id)}<li class="need">▲ {amount(n)}{n.what}</li>{/each}
          {#each their?.needs ?? [] as n (n)}<li class="need">▲ {n}</li>{/each}
        </ul>
      {/if}
      {#if their?.coverage.length}
        <h3>Their coverage</h3>
        <ul role="list" class="cov">
          {#each their.coverage as c (c.lifeline)}<li>{c.lifeline}: {c.days == null ? 'not measured' : `${Math.floor(c.days)} days`}</li>{/each}
        </ul>
      {/if}
      {/if}
      <button type="button" class="linkish" disabled={!open} onclick={() => openForm(fresh({ ask: true, kind: 'good', what: '' }))}>Ask {several ? view.peer : 'them'} for something else…</button>
    </section>

    <!-- THEIR CARD -->
    <section class="panel card-mid" aria-labelledby="tw-card">
      {#if several}{@render seatStrip()}{/if}
      <h1 id="tw-card">{view.peer}</h1>
      <p><span class="verified">● VERIFIED</span> <span class="hint">Paired in person</span></p>
      {#if their}
        <p class="words" aria-label="Their six words">{their.fingerprint.join(' ')}</p>
        <p>{their.relationship}{their.lastExchange ? ` · last exchange ${their.lastExchange}` : ' · first exchange at the Table'}</p>
      {/if}
      <p class="status-word" aria-live="polite">{STATUS[view.status]}</p>
      {#if view.link && view.phase === 'seated'}<p class="hint">Connected by {view.link}</p>{/if}
      {#if view.phase === 'looking'}
        <p role="status" class="looking">Looking for {view.peer}… Ask them to press <strong>Go to the Table</strong> too, on the same Wi-Fi.</p>
      {:else if view.phase === 'left' || view.phase === 'closed'}
        <p class="warn">{view.note ?? 'The table is closed.'}</p>
      {/if}
      {#if view.agreed}
        <p class="number" aria-label={`Agreed. The closing number is ${view.agreed.number}`}>{view.agreed.number}</p>
        <p class="hint">Both screens should show this number. If they differ, cancel and sit down again.</p>
      {/if}
    </section>

    <!-- YOU HAVE -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the lines inside the panel) -->
    <section class="panel you-have" aria-labelledby="tw-yh" tabindex="-1" onkeydown={arrows}>
      <h2 id="tw-yh">You have</h2>
      <p class="hint">Only on this screen. Choose something to put it on the table.</p>
      {#if tray?.prepared.length}
        <h3>Prepared for this visit</h3>
        {#if notYet.length > 1}
          <button type="button" class="primary" disabled={!open} onclick={layDownAll}>Lay down the whole list ({notYet.length})</button>
        {/if}
        <ul role="list">
          {#each tray.prepared as p (p.id)}
            {@const down = p.list !== 'talk' && onTable(p)}
            <li>
              <button type="button" data-item disabled={!open || down} onclick={() => fromPrepared(p)} ondblclick={() => fromPrepared(p)}>{p.list === 'ask' ? 'Ask: ' : p.list === 'talk' ? 'Talk over: ' : ''}{amount(p)}{p.what}{#if down}{" "}<span class="tag">ON THE TABLE</span>{/if}</button>
            </li>
          {/each}
        </ul>
      {/if}
      <h3>Goods</h3>
      {#if goods.length > 8}
        <label class="find"><span class="sr-only">Find in your goods</span><input type="search" placeholder="Find…" bind:value={findGood} /></label>
      {/if}
      <ul role="list">
        {#each shownGoods as g (g.productId)}
          <li class:locked={!!g.lock} class:reserve={g.reserve}>
            <button type="button" data-item disabled={!open || !!g.lock} onclick={() => giveGood(g)} ondblclick={() => giveGood(g)} aria-label={`${g.name}, ${g.onHand} ${g.unit}, ${cueWord[g.cue]}${g.lock ? `, locked: ${g.lock}` : ''}${g.reserve ? ', reserve' : ''}`}>
              {#if g.lock}<span aria-hidden="true">🔒 </span>{/if}{g.name}
              <span class="meta">{g.onHand} {g.unit}{g.days != null ? ` · ${Math.floor(g.days)} days` : ''}</span>
              <span class={`status ${g.cue}`}>{cueWord[g.cue]}</span>
              {#if g.reserve}<span class="res">RESERVE</span>{/if}
            </button>
            {#if g.lock}<span class="hint lockwhy">{g.lock}</span>{/if}
          </li>
        {/each}
      </ul>
      {#if kept.length}
        <h3>Loans (kept and reused)</h3>
        <ul role="list">
          {#each kept as g (g.productId)}
            <li class:locked={!!g.lock}>
              <button type="button" data-item disabled={!open || !!g.lock} onclick={() => giveGood(g, true)} aria-label={`Lend ${g.name}${g.lock ? `, locked: ${g.lock}` : ''}`}>{g.name} <span class="meta">{g.onHand} {g.unit}</span></button>
            </li>
          {/each}
        </ul>
      {/if}
      {#if tray?.skills.length}
        <h3>Skills</h3>
        <ul role="list">
          {#each tray.skills as s (s.skill)}
            <li><button type="button" data-item disabled={!open} onclick={() => teach(s.skill)}>{s.skill} <span class="meta">{s.people.join(', ')}</span></button></li>
          {/each}
        </ul>
      {/if}
      <h3>Services, information</h3>
      <div class="row">
        <button type="button" disabled={!open} onclick={() => openForm(fresh({ kind: 'service', what: '', quantity: null }))}>Offer work…</button>
        <button type="button" disabled={!open} onclick={() => openForm(fresh({ kind: 'info', what: '', quantity: null }))}>Share information…</button>
      </div>
    </section>

    <!-- THEY OFFER -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the lines inside the panel) -->
    <section class="panel they-offer" aria-labelledby="tw-to" onkeydown={arrows}>
      <h2 id="tw-to">They offer</h2>
      {@render lines(view.theirs, 'theirs')}
      <button type="button" disabled={!open || !view.theirs.some((p) => p.placedBy === 'ours')} onclick={() => act(() => api.tableClear('theirs'), 'Your requests are off the table.')}>Take back all our requests</button>
      <p class="hint">Their own lines are theirs to change: answer No, or Let's talk.</p>
    </section>

    <!-- CONVERSATION AND ACTIONS -->
    <section class="panel talk" aria-labelledby="tw-act">
      <h2 id="tw-act" class="sr-only">Conversation and actions</h2>
      <p class="said" aria-live="polite">{lastSaid ?? (view.phase === 'seated' ? 'Seated. Put something on the table.' : '')}</p>
      {#if view.note && view.phase === 'seated'}<p class="warn" role="alert">{view.note}</p>{/if}
      {#if notice}<p class="hint">{notice}</p>{/if}
      <!-- Always shown while the table is open, even with a lay-down form half-filled: their
           proposal can arrive at any moment and the names must be there to tick. -->
      {#if !view.agreed && !view.cancelled}
        <ApprovalBox id="tw-approve" deciders={comm?.deciders ?? null} problem={comm?.decidersProblem ?? null} bind:agreed />
      {/if}
      {#if form}
        {@render layDown()}
        {#if view.status === 'proposed_by_them'}
          <p class="hint">They have proposed. You can accept now; this form waits.</p>
        {/if}
      {:else}
        {#if declining}
          <div class="field">
            <label for="tw-decline">Why not? (optional)</label>
            <input id="tw-decline" bind:value={declineWhy} />
            <button type="button" onclick={decline}>Decline</button>
            <button type="button" onclick={() => (declining = false)}>Never mind</button>
          </div>
        {/if}
        {#if reopening}
          <div class="field">
            <label for="tw-reopen">What needs changing? (optional; both of you see it)</label>
            <input id="tw-reopen" bind:value={reopenWhy} />
            <button type="button" onclick={reopen}>Reopen the table</button>
            <button type="button" onclick={() => (reopening = false)}>Never mind</button>
          </div>
        {/if}
        {#if cancelling}
          <div class="field">
            <label for="tw-cancel">Why cancel? (kept in both records)</label>
            <input id="tw-cancel" bind:value={cancelWhy} />
            <button type="button" onclick={cancel}>Cancel the exchange</button>
            <button type="button" onclick={() => (cancelling = false)}>Never mind</button>
          </div>
        {/if}
      {/if}
      {#if !view.agreed && !view.cancelled}{@render shared()}{/if}
      {#if several}{@render whoGoes()}{/if}
      <!-- The actions stay in reach while a form is open: Accept must not hide behind it. -->
      {#if nextStep}<p class="next">{nextStep}</p>{/if}
      <ul class="actions" role="list" aria-label="Actions">
        {#each actions().filter((a) => !a.more) as a (a.label)}
          <li><button type="button" class:primary={a.primary} disabled={a.disabled} onclick={a.run} aria-keyshortcuts={a.label.startsWith('Propose') || a.label === 'Accept' ? 'Control+Enter' : undefined}>{a.label}{a.label.startsWith('Propose') ? ' (Ctrl+Enter)' : ''}</button></li>
        {/each}
      </ul>
      {#if actions().some((a) => a.more)}
        <details class="more">
          <summary>More</summary>
          <ul class="actions" role="list" aria-label="More actions">
            {#each actions().filter((a) => a.more) as a (a.label)}
              <li><button type="button" disabled={a.disabled} onclick={a.run}>{a.label}</button></li>
            {/each}
          </ul>
        </details>
      {/if}
      {#if preview}
        <div class="preview" aria-label="Impact preview">
          <h3>If this goes ahead</h3>
          <p class="hint">{preview.scenario}, {preview.duration}</p>
          {#if preview.lines.length}
            <ul role="list">{#each preview.lines as l (l.lifeline)}<li><span class={`status ${l.cue}`}>{cueWord[l.cue]}</span> {l.text}</li>{/each}</ul>
          {:else}
            <p>No change to how long you would last.</p>
          {/if}
        </div>
      {/if}
      {#if err}<p class="error" role="alert">{err}</p>{/if}
      <details class="log">
        <summary>What was said ({view.said.length})</summary>
        <ol>{#each view.said as s, i (i)}<li class={s.side}>{s.text}</li>{/each}</ol>
      </details>
    </section>

    <!-- YOU OFFER -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the lines inside the panel) -->
    <section class="panel you-offer" aria-labelledby="tw-yo" onkeydown={arrows}>
      <h2 id="tw-yo">You offer</h2>
      {@render lines(view.ours, 'ours')}
      <button type="button" disabled={!open || !view.ours.some((p) => p.placedBy === 'ours')} onclick={() => act(() => api.tableClear('ours'), 'Everything you offered is off the table.')}>Take back everything we offer</button>
    </section>
  </main>
{/if}

{#if seal}
  <dialog bind:this={sealBox} class="seal" aria-labelledby="tw-seal-h" oncancel={(e) => { e.preventDefault(); closeSeal(); }}>
    <h2 id="tw-seal-h">Seal and part with {seal.peer}</h2>
    <p>Closing number <strong>{seal.number}</strong>. Check what happens now and what is owed later, then seal.</p>
    <section aria-labelledby="tw-seal-now">
      <h3 id="tw-seal-now">Handed over today</h3>
      {#if giveToday.length === 0 && getToday.length === 0}
        <p>Nothing changes hands today.</p>
      {/if}
      {#if giveToday.length}
        <p class="who">You give, and it leaves your inventory now:</p>
        <ul role="list">{#each giveToday as l (l.id)}<li><strong>{l.what}</strong> <span class="hint">{l.note}</span></li>{/each}</ul>
      {/if}
      {#if getToday.length}
        <p class="who">You receive:</p>
        <ul role="list">{#each getToday as l (l.id)}<li><strong>{l.what}</strong>{#if l.kind === 'good' || l.kind === 'loan'}<span class="hint"> {addReceived ? l.note : 'not added to the inventory'}</span>{/if}</li>{/each}</ul>
        {#if getGoods.length}
          <label class="check"><input type="checkbox" bind:checked={addReceived} /> Put what we receive into our inventory now, at <em>Just received</em>, to check and put away later (Inventory › Just received)</label>
        {/if}
      {/if}
    </section>
    <section aria-labelledby="tw-seal-later">
      <h3 id="tw-seal-later">Owed later: the terms of this arrangement</h3>
      {#if seal.later.length === 0}
        <p>Nothing is owed later: everything is settled today.</p>
      {:else}
        <ul role="list">
          {#each seal.later as l (l.id)}<li>{l.giver === 'ours' ? (l.kind === 'loan' ? 'Lent by you' : 'You owe') : l.kind === 'loan' ? 'Lent to you' : 'They owe'}: <strong>{l.what}</strong>, {l.note}</li>{/each}
        </ul>
        <p class="hint">These stay in Village › Records › Exchanges until they are done, and the "!" window reminds both households as the day comes.</p>
      {/if}
    </section>
    <div class="row">
      <button type="button" id="tw-seal-go" class="primary" onclick={confirmSeal}>Seal and part</button>
      <button type="button" onclick={closeSeal}>Not yet</button>
    </div>
  </dialog>
{/if}

{#snippet lines(list: Placed[], side: 'ours' | 'theirs')}
  {#if list.length === 0}
    <p class="hint">{side === 'ours' ? 'Nothing yet.' : 'Nothing from them yet.'}</p>
  {:else}
    <ul role="list" class="placed">
      {#each list as p (p.item.id)}
        {@const t = tag(p, side)}
        <li class="line" class:sel={selected === p.item.id}>
          <button type="button" class="what" data-item onkeydown={(e) => lineKey(e, p)} onclick={() => (selected = p.item.id)} aria-label={`${KIND[p.item.kind]}: ${amount(p.item)}${p.item.what}${when(p) ? `, ${when(p)}` : ''}${t ? `, ${t}` : ''}${p.placedBy === 'ours' && open ? '. Delete to take it back.' : ''}`}>
            <span class="kind">{KIND[p.item.kind]}</span>
            {amount(p.item)}{p.item.what}
            {#if when(p)}<span class="meta">{when(p)}</span>{/if}
            {#if t}<span class="tag">{t}</span>{/if}
          </button>
          {#if p.item.details}<p class="details">{p.item.details}</p>{/if}
          {#if p.reply}<p class="hint">{p.reply.by}</p>{/if}
          <div class="row">
            {#if open && divided(p.item.id)}
              <!-- A chosen share is not changed afterwards; either household may withdraw the division. -->
              <button type="button" onclick={() => withdraw(p.item.id)} aria-label={`Withdraw the division: ${p.item.what}`}>Withdraw the division</button>
            {:else if open && p.placedBy === 'ours'}
              <button type="button" onclick={() => change(p)} aria-label={`Change ${p.item.what}`}>Change</button>
              <button type="button" onclick={() => take(p)}>Take back</button>
            {:else if open}
              <button type="button" onclick={() => answer(p, 'yes')}>Yes</button>
              <button type="button" onclick={() => answer(p, 'no')}>No</button>
              <button type="button" onclick={() => answer(p, 'talk')}>Let's talk</button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

{#snippet seatStrip()}
  <nav class="seats" aria-label="Households at the table">
    <p class="hint">{seats?.kind === 'village' ? 'A Village meeting' : `A Fellowship table, up to ${seats?.max ?? 9} households`}: you deal with one household at a time; each pair keeps its own record.</p>
    <ul role="list">
      {#each Object.values(views) as v (v.peerId)}
        <li>
          <button type="button" aria-pressed={seats?.focus === v.peerId} disabled={v.phase !== 'seated' && seats?.focus !== v.peerId} onclick={() => focusOn(v.peerId)}>
            {v.peer}
            <span class="meta">{v.phase === 'seated' ? STATUS[v.status] : v.phase === 'looking' ? 'not here yet' : 'left'}</span>
          </button>
        </li>
      {/each}
    </ul>
    {#if Object.keys(views).length === 0}<p role="status">Waiting for paired households to come to the table…</p>{/if}
    {#if seats?.kind === 'village' && unpaired > 0}
      <p class="hint">Also here, not paired with you: {unpaired} household{unpaired === 1 ? '' : 's'}. You can see and deal only with households you have met; meet them first (Village › 1, Meet nearby).</p>
    {/if}
  </nav>
{/snippet}

{#snippet everyoneHas()}
  <p class="hint">Everyone at the table, with whose it is. When two or more have the same thing, choose whose to ask.</p>
  {#if offersAll.length === 0}<p class="hint">Nothing shared yet.</p>{/if}
  <ul role="list" class="everyone">
    {#each offersAll as o (`${o.kind}|${o.what}`)}
      {@const k = `${o.kind}|${o.what.trim().toLowerCase()}`}
      <li>
        <span class="what">{amount(o)}{o.what}</span>
        {#if o.from.length > 1}
          <label class="from"><span>From</span>
            <select value={fromPick[k] ?? o.from[0].peer} onchange={(e) => (fromPick = { ...fromPick, [k]: e.currentTarget.value })}>
              {#each o.from as f (f.peer)}<option value={f.peer}>{f.name}</option>{/each}
            </select>
          </label>
        {:else}
          <span class="meta">{o.from[0].name}</span>
        {/if}
        <button type="button" data-item onclick={() => askFrom(o)} aria-label={`Ask ${o.from.length > 1 ? 'the chosen household' : o.from[0].name} for ${o.what}`}>Ask</button>
      </li>
    {/each}
  </ul>
  {#each seatedViews.filter((v) => v.theirLists.needs.length || theirAll[v.peerId]?.needs.length) as v (v.peerId)}
    <p class="need">▲ {v.peer} needs: {[...v.theirLists.needs.map((n) => n.what), ...(theirAll[v.peerId]?.needs ?? [])].join(', ')}</p>
  {/each}
{/snippet}

{#snippet whoGoes()}
  <section class="shared" aria-labelledby="tw-go-h">
    <h3 id="tw-go-h">Who goes?</h3>
    <p class="hint">Errands that serve everyone. Say "We'll go" so no one waits on someone else.</p>
    {#if errands.length === 0}<p class="hint">No errands listed (Readiness › Who goes?).</p>{/if}
    <ul role="list" class="plain">
      {#each errands as e (e.id)}
        {@const g = goers(e.name)}
        <li>
          <strong>{e.name}</strong>:
          {g.length ? `${g.map((x) => x.who).join(', ')} will go.` : 'no one yet.'}
          {#if g.some((x) => x.ours)}
            <button type="button" onclick={() => goes(e.name, false)}>Not going after all</button>
          {:else}
            <button type="button" onclick={() => goes(e.name, true)}>We'll go</button>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/snippet}

{#snippet shared()}
  {#if view}
    <section class="shared" aria-labelledby="tw-div-h">
      <h3 id="tw-div-h">Something we share: cut and choose</h3>
      {#each view.divisions as d (d.id)}
        <div class="division">
          {#if d.chosen != null}
            <p>{d.what}: {d.chosenBy} chose share {d.chosen + 1}, <strong>{d.shares[d.chosen]}</strong>. {d.by} divided it. The line is on the table.</p>
          {:else if d.dividedBy === 'ours'}
            <p>You divided <strong>{d.what}</strong>: (1) {d.shares[0]}; (2) {d.shares[1]}.</p>
            <p class="hint">Waiting for {view.peer} to choose.</p>
            <button type="button" disabled={!open} onclick={() => withdraw(d.id)}>Withdraw the division</button>
          {:else}
            <p>{view.peer} divided <strong>{d.what}</strong>. You choose first. Tick your name, then take the share you want:</p>
            <div class="row">
              {#each d.shares as s, i (i)}
                <button type="button" class="primary" disabled={!open} onclick={() => choose(d.id, i)}>Take share {i + 1}: {s}</button>
              {/each}
            </div>
            <button type="button" class="linkish" disabled={!open} onclick={() => withdraw(d.id)}>Withdraw the division</button>
          {/if}
        </div>
      {/each}
      {#if dividing}
        <form class="laydown" aria-labelledby="tw-div-form-h" onsubmit={(e) => { e.preventDefault(); divide(); }}>
          <h4 id="tw-div-form-h">Divide it for them to choose</h4>
          <p class="hint">Make the two shares as even as you can: {view.peer} chooses first and takes either one, and you keep the other.</p>
          <div class="field">
            <label for="tw-div-what">What you share</label>
            <input id="tw-div-what" bind:value={dividing.what} placeholder="the buck we took together" required />
          </div>
          <div class="field">
            <label for="tw-div-a">Share 1</label>
            <input id="tw-div-a" bind:value={dividing.a} placeholder="the hindquarters" required />
          </div>
          <div class="field">
            <label for="tw-div-b">Share 2</label>
            <input id="tw-div-b" bind:value={dividing.b} placeholder="the forequarters and backstrap" required />
          </div>
          <fieldset class="field">
            <legend>Who has it now?</legend>
            <label class="check"><input type="radio" name="tw-div-holds" value="us" bind:group={dividing.holds} /> We do (we hand over their share)</label>
            <label class="check"><input type="radio" name="tw-div-holds" value="them" bind:group={dividing.holds} /> They do (they hand over ours)</label>
          </fieldset>
          <div class="row">
            <button type="submit" class="primary" disabled={!open}>Divide for them to choose</button>
            <button type="button" onclick={() => (dividing = null)}>Never mind</button>
          </div>
        </form>
      {:else}
        <button type="button" disabled={!open} onclick={startDivide}>Divide something we share…</button>
        {#if !view.divisions.length}
          <p class="hint">A deer taken together, a cord of wood, a bulk sack: one household divides, the other chooses.</p>
        {/if}
      {/if}
    </section>
  {/if}
{/snippet}

{#snippet layDown()}
  {#if form}
    <form class="laydown" aria-labelledby="tw-form-h" onsubmit={(e) => { e.preventDefault(); put(); }}>
      <h3 id="tw-form-h">{form.editId ? `Change ${form.what}` : form.ask ? 'Ask them for' : 'Put on the table'}</h3>
      {#if form.editId}<p class="hint">Changing a line clears any answer to it and withdraws a proposal: you both look at it again.</p>{/if}
      <div class="field">
        <label for="tw-kind">Kind</label>
        <select id="tw-kind" bind:value={form.kind} disabled={!!form.productId} onchange={() => { if (form && form.kind === 'skill' && !form.ask && !/^Teach /.test(form.what)) form.what = ''; }}>
          {#each TABLE_KINDS as [k, l] (k)}
            {#if !form.productId || k === 'good' || k === 'loan'}<option value={k}>{l}</option>{/if}
          {/each}
        </select>
      </div>
      {#if form.kind === 'skill' && !form.ask}
        <div class="field">
          <label for="tw-what">Skill to teach</label>
          {#if tray?.skills.length}
            <select id="tw-what" bind:value={form.what} required>
              <option value="">Choose…</option>
              {#each tray.skills as s (s.skill)}<option value={`Teach ${s.skill.toLowerCase()}`}>{s.skill} ({s.people.join(', ')})</option>{/each}
            </select>
          {:else}
            <p class="warn" id="tw-what">No one in this household has a skill recorded at "practiced" or better yet. Add it on the person's page (Household), then teach it here.</p>
          {/if}
        </div>
        {#if teachers.length}
          <div class="field">
            <label for="tw-by">Who will teach (optional; they will see the name)</label>
            <select id="tw-by" bind:value={form.by}>
              <option value="">Decide later</option>
              {#each teachers as t (t)}<option value={t}>{t}</option>{/each}
            </select>
          </div>
        {/if}
      {:else}
        <div class="field">
          <label for="tw-what">What</label>
          <input id="tw-what" bind:value={form.what} required oninput={lessonCheck} />
        </div>
        {#if form.kind === 'service' && !form.ask}
          <div class="field">
            <label for="tw-by">Who will do it (optional; they will see the name)</label>
            <input id="tw-by" bind:value={form.by} />
          </div>
        {/if}
      {/if}
      {#if form.kind === 'good' || form.kind === 'loan'}
        <div class="field">
          <label for="tw-qty">How many{form.unit ? ` (${form.unit})` : ''}{form.max != null ? `, of ${form.max}` : ''}</label>
          <input id="tw-qty" type="number" min="0" step="any" bind:value={form.quantity} />
        </div>
      {/if}
      {#if form.kind !== 'good' && form.kind !== 'info'}
        <div class="field">
          <label for="tw-due">{form.kind === 'loan' ? 'Due back' : 'When'}</label>
          <input id="tw-due" type="date" bind:value={form.due} required={form.kind === 'loan'} />
        </div>
      {/if}
      <div class="field">
        <label for="tw-details">{form.kind === 'info' ? 'The information' : 'Note for them (optional)'}</label>
        <textarea id="tw-details" rows="2" bind:value={form.details}></textarea>
      </div>
      {#if form.warnings}
        <div class="warnbox" role="alert">
          {#each form.warnings as w (w)}<p class="warn">▲ {w}</p>{/each}
          <label for="tw-reason">Why give it anyway? (kept with the record, never sent)</label>
          <textarea id="tw-reason" rows="2" bind:value={form.reason} required></textarea>
        </div>
      {/if}
      <div class="row">
        <button type="submit" id="tw-put" class="primary">{form.editId ? 'Save the change' : form.ask ? 'Ask for it' : 'Put it on the table'}</button>
        <button type="button" onclick={() => (form = null)}>Never mind</button>
      </div>
    </form>
  {/if}
{/snippet}

<style>
  .seats ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    list-style: none;
    padding: 0;
    margin: 0.3rem 0 0.6rem;
  }
  .seats button[aria-pressed='true'] {
    outline: 2px solid var(--accent);
  }
  .everyone {
    list-style: none;
    padding: 0;
  }
  .everyone li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    padding: 0.2rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .everyone .what {
    flex: 1;
  }
  .everyone .from {
    display: inline-flex;
    gap: 0.3rem;
    align-items: center;
  }
  .next {
    font-weight: 600;
    margin: 0.4rem 0 0.2rem;
  }
  .more summary {
    cursor: pointer;
    margin: 0.2rem 0;
  }
  .find input {
    width: 100%;
    margin-bottom: 0.3rem;
  }
  .seal {
    max-width: 38rem;
    border: 1px solid var(--divider);
    border-radius: 0.4rem;
    background: var(--surface, var(--bg));
    color: var(--text);
    padding: 1rem 1.25rem;
  }
  .seal::backdrop {
    background: rgb(0 0 0 / 0.5);
  }
  .seal .who {
    margin: 0.5rem 0 0.2rem;
  }
  .tw {
    padding: 1rem;
    min-height: 100vh;
    box-sizing: border-box;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(min(14rem, 100%), 1fr) minmax(min(18rem, 100%), 1.3fr) minmax(min(14rem, 100%), 1fr);
    grid-template-rows: minmax(16rem, auto) auto;
    grid-template-areas:
      'have card you'
      'offer talk yours';
    gap: 0.75rem;
  }
  .grid.stack {
    grid-template-columns: 1fr;
    grid-template-areas: 'card' 'have' 'you' 'offer' 'yours' 'talk';
  }
  @media (max-width: 900px) {
    .grid {
      grid-template-columns: 1fr;
      grid-template-areas: 'card' 'have' 'you' 'offer' 'yours' 'talk';
    }
  }
  .panel {
    background: var(--surface);
    border: 2px solid var(--divider);
    border-radius: 0.4rem;
    padding: 0.75rem 0.9rem;
    overflow: auto;
    max-height: 70vh;
  }
  .panel h2 {
    font-size: 1.15rem;
    color: var(--accent);
    border-bottom: 1px solid var(--divider);
    padding-bottom: 0.3rem;
  }
  .panel h3 {
    font-size: 0.95rem;
    margin: 0.6rem 0 0.3rem;
    color: var(--text-muted);
  }
  .they-have {
    grid-area: have;
  }
  .you-have {
    grid-area: you;
  }
  .card-mid {
    grid-area: card;
    text-align: center;
    border-color: var(--accent);
  }
  .they-offer {
    grid-area: offer;
  }
  .you-offer {
    grid-area: yours;
  }
  .talk {
    grid-area: talk;
  }
  ul[role='list'] {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  ul[role='list'] li {
    margin: 0.15rem 0;
  }
  [data-item] {
    width: 100%;
    text-align: left;
    background: var(--surface-2);
    border: 1px solid transparent;
  }
  .meta {
    color: var(--text-muted);
    font-size: 0.85rem;
    margin-left: 0.3rem;
  }
  .locked [data-item] {
    opacity: 0.6;
  }
  .reserve .res {
    color: var(--accent);
    font-weight: 700;
    margin-left: 0.3rem;
  }
  .lockwhy {
    display: block;
    margin-left: 1.5rem;
  }
  .need {
    color: var(--accent);
  }
  .stale {
    color: var(--danger);
    font-weight: 700;
  }
  .verified {
    color: var(--ok);
    font-weight: 700;
  }
  .words {
    font-family: 'Big Shoulders Stencil', sans-serif;
    letter-spacing: 0.08em;
  }
  .status-word {
    font-size: 1.25rem;
    font-weight: 700;
    color: var(--accent);
  }
  .number {
    font-family: 'Big Shoulders Stencil', sans-serif;
    font-size: 3rem;
    letter-spacing: 0.1em;
    margin: 0.25rem 0;
    color: var(--accent-strong);
  }
  .line {
    border-bottom: 1px solid var(--divider);
    padding: 0.35rem 0;
  }
  .line.sel .what {
    border-color: var(--accent);
  }
  .kind {
    font-size: 0.75rem;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-right: 0.4rem;
  }
  .tag {
    font-size: 0.75rem;
    font-weight: 700;
    margin-left: 0.4rem;
    color: var(--accent);
  }
  .details {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0.2rem 0;
  }
  .said {
    font-weight: 700;
    min-height: 1.5em;
  }
  .actions li {
    display: inline-block;
    margin: 0.2rem 0.3rem 0.2rem 0;
  }
  .preview {
    border-top: 1px solid var(--divider);
    margin-top: 0.5rem;
    padding-top: 0.5rem;
  }
  .warnbox .warn,
  .warn {
    color: var(--accent);
    font-weight: 700;
  }
  .laydown .field {
    margin: 0.3rem 0;
    display: grid;
    gap: 0.2rem;
  }
  .log ol {
    font-size: 0.85rem;
    padding-left: 1.2rem;
  }
  .log li.theirs {
    color: var(--text-muted);
  }
  /* Lively in everyday use: a line slides onto the table. Never under reduce motion or in an emergency. */
  .placed .line {
    animation: slide 0.25s ease-out;
  }
  @keyframes slide {
    from {
      transform: translateY(-0.4rem);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .placed .line {
      animation: none;
    }
  }
  :global(html[data-emergency='on']) .placed .line {
    animation: none;
  }
  .term {
    font-family: 'Cascadia Mono', Consolas, monospace;
    max-width: 60rem;
  }
  .term h2 {
    font-size: 1rem;
    margin-top: 1rem;
    border-bottom: 1px solid var(--divider);
  }
  .term ul {
    list-style: none;
    padding: 0;
  }
  .numbered {
    list-style: none;
    padding: 0;
  }
</style>
