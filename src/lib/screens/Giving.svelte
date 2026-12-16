<!--
  Giving: the compassion budget (spec, decided). What can be given now
  without ever taking the household below a 3-month supply: the giving
  reserve, near-expiry goods (first in, first out), surplus above the floor,
  skills and time from people who can teach, and money. Anyone can log
  near-expiry and reserve gifts; gifts from surplus need a head of
  household's approval. Every gift is recorded, inside the encrypted
  database only.
-->
<script lang="ts">
  import { currencyWords, loadMoney, money, otherCurrency } from '../stores/money.svelte';
  loadMoney();
  import { api, errorText, eventStamp, today, type Contact, type GiftInput, type GiftKind, type Giving } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, pending } from '../stores/nav.svelte';
  import { fmt, plural, containerWord } from '../entry';

  /** Circles a gift can go to (spec: circles of obligation), closest first. */
  const CIRCLES: [string, string][] = [
    ['c0000000-0000-4000-8000-000000000002', 'Extended family'],
    ['c0000000-0000-4000-8000-000000000007', 'Close friends'],
    ['c0000000-0000-4000-8000-000000000006', 'Friends'],
    ['c0000000-0000-4000-8000-000000000003', 'Neighbors'],
    ['c0000000-0000-4000-8000-000000000004', 'Parish, town and civic'],
  ];
  const KIND_NAME: Record<string, string> = {
    near_expiry: 'Near expiry', surplus: 'From surplus', reserve: 'From the giving reserve', skill: 'Skills and time', money: 'Money', donated: 'Donated (Take from stock)',
  };

  let g = $state<Giving | null>(null);
  let loadError = $state('');
  async function load() {
    try {
      g = await api.giving();
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  // Take › Give it (audit E2, 2026-12-11): start the gift from the list that holds the item, so the 3-month floor is
  // kept; an item with nothing above the floor says so instead.
  let floorNote = $state('');
  $effect(() => {
    const want = pending.give;
    if (!want || !g) return;
    pending.give = null;
    const n = g.nearExpiry.find((x) => x.productId === want.id);
    const r = g.reserve.find((x) => x.productId === want.id);
    const s = g.surplus.find((x) => x.productId === want.id);
    if (n) start('near_expiry', { productId: n.productId, lotId: n.lotId, max: n.givable, unit: n.unit, label: `Near expiry: ${n.name}` });
    else if (r) start('reserve', { productId: r.productId, max: r.givable, unit: r.unit, label: `From the reserve: ${r.name}` });
    else if (s) start('surplus', { productId: s.productId, max: s.givable, unit: s.unit, label: `From surplus: ${s.name}` });
    else {
      floorNote = `${want.name}: none can be given without going below the 3-month floor, so no gift was started.`;
      queueMicrotask(() => document.getElementById('floor-h')?.scrollIntoView({ block: 'start' }));
    }
  });

  const units = (unit: string, n: number) => (n === 1 ? containerWord(unit) : plural(containerWord(unit)));
  const days = (n: number | null) => (n === null ? 'not measured' : `${fmt(n, 0)} days`);

  // ----- the gift form
  type Form = GiftInput & { max: number | null; label: string; unit: string };
  let form = $state<Form | null>(null);
  let formErr = $state('');
  /** Who: a contact (the help is logged on their page), or a typed name, saved as a contact if ticked. */
  let contacts = $state<Contact[]>([]);
  let saveContact = $state(false);
  api.contacts().then((c) => (contacts = c.filter((x) => !x.household))).catch(() => {});
  function start(kind: GiftKind, opts: Partial<Form> = {}) {
    form = {
      kind, givenOn: today(), recipient: '', circleId: CIRCLES[1][0], quantity: opts.max ?? null, hours: null, amountUsd: null,
      description: null, approvedBy: null, personId: null, saveContactCircle: null, max: null, label: KIND_NAME[kind], unit: '', ...opts,
    };
    formErr = '';
    saveContact = false;
    queueMicrotask(() => document.getElementById('gift-who')?.focus());
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    formErr = '';
    const { max: _m, label: _l, unit: _u, ...gift } = $state.snapshot(form);
    try {
      await api.logGift({ ...gift, saveContactCircle: !gift.personId && saveContact ? gift.circleId ?? null : null, quantity: gift.quantity ? Number(gift.quantity) : null, hours: gift.hours ? Number(gift.hours) : null,
        amountUsd: gift.amountUsd ? Number(gift.amountUsd) : null, currency: gift.kind === 'money' ? otherCurrency(gift.currency) : null });
      announce(!form.approvedBy ? 'Gift recorded; it waits for a head of household to approve.' : 'Gift recorded and approved.');
      form = null;
      await load();
    } catch (err) {
      formErr = errorText(err);
    }
  }

  // ----- approvals
  let approver = $state('');
  async function decide(id: string, ok: boolean) {
    try {
      if (ok) await api.approveGift(id, approver);
      else await api.declineGift(id, approver);
      announce(ok ? 'Gift approved and taken from stock.' : 'Gift declined.');
      await load();
    } catch (err) {
      loadError = errorText(err);
    }
  }
  $effect(() => {
    if (g && !approver && g.heads.length) approver = g.heads[0].id;
  });
</script>

<h1 id="screen-title" tabindex="-1">Giving</h1>

{#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
{#if !g}
  {#if !loadError}<p role="status">Loading…</p>{/if}
{:else}
  <section class="card" aria-labelledby="floor-h">
    <h2 id="floor-h">The 3-month floor</h2>
    {#if floorNote}<p class="warn-text" role="alert">{floorNote}</p>{/if}
    <p>Giving never takes the household below {fmt(g.floorDays)} days of supply in any category. Food on hand: <strong>{days(g.foodDays)}</strong>; water: <strong>{days(g.waterDays)}</strong>.</p>
    <p class="hint">Near-expiry goods and the giving reserve can always be given. Anyone can log those; a head of household approves gifts from surplus.</p>
    {#if g.heads.length === 0}
      <p class="hint">No head of household is marked yet. <button type="button" class="link" onclick={() => go('household')}>Mark one in Household</button> to approve gifts from surplus.</p>
    {/if}
  </section>

  {#if g.pending.length}
    <section class="card" aria-labelledby="pending-h">
      <h2 id="pending-h">Waiting for approval</h2>
      {#if g.heads.length}
        <div class="field">
          <label for="approver">Approving as</label>
          <select id="approver" bind:value={approver}>{#each g.heads as h (h.id)}<option value={h.id}>{h.name}</option>{/each}</select>
        </div>
      {/if}
      <ul class="plain">
        {#each g.pending as p (p.id)}
          <li>
            {p.what} to <strong>{p.recipient}</strong> ({eventStamp(p.givenOn, p.recordedAt)})
            <div class="row">
              <button type="button" class="primary" disabled={!approver} onclick={() => decide(p.id!, true)} aria-label={`Approve: ${p.what} to ${p.recipient}`}>Approve</button>
              <button type="button" disabled={!approver} onclick={() => decide(p.id!, false)} aria-label={`Decline: ${p.what} to ${p.recipient}`}>Decline</button>
            </div>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if form}
    <form class="card" onsubmit={save} aria-labelledby="gift-h">
      <h2 id="gift-h">Record a gift: {form.label}</h2>
      <div class="grid">
        <div class="field">
          <label for="gift-who">Given to</label>
          <select id="gift-who" value={form.personId ?? ''} onchange={(e) => form && (form.personId = e.currentTarget.value || null)} aria-describedby="gift-who-h">
            <option value="">Someone not in my contacts</option>
            {#each contacts as c (c.id)}<option value={c.id}>{c.name} ({c.circle})</option>{/each}
          </select>
          <span class="hint" id="gift-who-h">For a contact, the help is logged on their page too.</span>
        </div>
        {#if !form.personId}
          <div class="field"><label for="gift-to">Their name</label><input id="gift-to" type="text" bind:value={form.recipient} placeholder="A name, family or group" /></div>
          <div class="field">
            <label for="gift-circle">Circle</label>
            <select id="gift-circle" value={form.circleId ?? ''} onchange={(e) => form && (form.circleId = e.currentTarget.value || null)}>
              {#each CIRCLES as [id, name] (id)}<option value={id}>{name}</option>{/each}
              <option value="">Other</option>
            </select>
          </div>
          <label class="check"><input type="checkbox" bind:checked={saveContact} disabled={!form.circleId} /> Save them as a contact</label>
        {/if}
        <div class="field"><label for="gift-on">Date</label><input id="gift-on" type="date" bind:value={form.givenOn} /></div>
        {#if form.kind === 'near_expiry' || form.kind === 'reserve' || form.kind === 'surplus'}
          <div class="field">
            <label for="gift-qty">How many ({plural(containerWord(form.unit))})</label>
            <input id="gift-qty" type="number" min="0" step="any" bind:value={form.quantity} aria-describedby="gift-qty-h" />
            <span class="hint" id="gift-qty-h">Up to {fmt(form.max ?? 0, 2)}.</span>
          </div>
        {:else if form.kind === 'skill'}
          <div class="field"><label for="gift-hours">Hours</label><input id="gift-hours" type="number" min="0" step="any" bind:value={form.hours} /></div>
          <div class="field"><label for="gift-what">What was taught or done</label><input id="gift-what" type="text" bind:value={form.description} /></div>
        {:else}
          <div class="field"><label for="gift-usd">Amount ({currencyWords(form.currency)})</label><input id="gift-usd" type="number" min="0" step="any" bind:value={form.amountUsd} /></div>
          <div class="field">
            <label for="gift-cur">Given in</label>
            <select id="gift-cur" value={form.currency ?? ''} onchange={(e) => form && (form.currency = e.currentTarget.value || null)}>
              <option value="">{currencyWords()} (this household's)</option>
              {#each money.list.filter((c) => c.code !== money.household) as c (c.code)}<option value={c.code}>{c.name} ({c.code})</option>{/each}
            </select>
          </div>
        {/if}
        {#if g}
          <div class="field">
            <label for="gift-approve">Approval</label>
            <select id="gift-approve" value={form.approvedBy ?? ''} onchange={(e) => form && (form.approvedBy = e.currentTarget.value || null)} aria-describedby="gift-approve-h">
              <option value="">Ask a head of household later</option>
              {#each g.heads as h (h.id)}<option value={h.id}>Approved now by {h.name}</option>{/each}
            </select>
            <span class="hint" id="gift-approve-h">Until approved, the gift waits and stock is untouched.</span>
          </div>
        {/if}
      </div>
      {#if formErr}<p class="error" role="alert">{formErr}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">Record gift</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {/if}

  <section class="card" aria-labelledby="near-h">
    <h2 id="near-h">Near expiry: give first</h2>
    <p class="hint">Good for 60 days or less, oldest first, less what the household will use before then.</p>
    {#if g.nearExpiry.length === 0}<p class="hint">Nothing near expiry.</p>{:else}
      <table class="data">
        <caption class="sr-only">Near-expiry goods that can be given</caption>
        <thead><tr><th scope="col">Item</th><th scope="col">Good through</th><th scope="col" class="num">Can give</th><th scope="col"><span class="sr-only">Give</span></th></tr></thead>
        <tbody>
          {#each g.nearExpiry as n (n.lotId)}
            <tr>
              <th scope="row">{n.name}</th><td>{n.goodThrough}</td><td class="num">{fmt(n.givable, 2)} {units(n.unit, n.givable)}</td>
              <td><button type="button" onclick={() => start('near_expiry', { productId: n.productId, lotId: n.lotId, max: n.givable, unit: n.unit, label: `Near expiry: ${n.name}` })} aria-label={`Give ${n.name}`}>Give</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  <section class="card" aria-labelledby="reserve-h">
    <h2 id="reserve-h">Giving reserve</h2>
    <p class="hint">Stock set aside to give (Held for: Giving reserve). Stock targets for food, water, hygiene and basic medicine include a 10% reserve.</p>
    {#if g.reserve.length === 0}<p class="hint">Nothing held as a giving reserve yet.</p>{:else}
      <table class="data">
        <caption class="sr-only">The giving reserve</caption>
        <thead><tr><th scope="col">Item</th><th scope="col">Category</th><th scope="col" class="num">Held</th><th scope="col"><span class="sr-only">Give</span></th></tr></thead>
        <tbody>
          {#each g.reserve as r (r.productId)}
            <tr>
              <th scope="row">{r.name}</th><td>{r.category}</td><td class="num">{fmt(r.givable, 2)} {units(r.unit, r.givable)}</td>
              <td><button type="button" onclick={() => start('reserve', { productId: r.productId, max: r.givable, unit: r.unit, label: `From the reserve: ${r.name}` })} aria-label={`Give ${r.name} from the reserve`}>Give</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>

  <section class="card" aria-labelledby="surplus-h">
    <h2 id="surplus-h">Surplus above the floor</h2>
    <p class="hint">What's left after keeping 3 months of use plus safety stock and spares. Needs a head of household's approval.</p>
    {#if g.surplus.length === 0}<p class="hint">No surplus above the floor yet.</p>{:else}
      <table class="data">
        <caption class="sr-only">Surplus that can be given, by item</caption>
        <thead><tr><th scope="col">Item</th><th scope="col">Category</th><th scope="col" class="num">On hand</th><th scope="col" class="num">Kept</th><th scope="col" class="num">Can give</th><th scope="col"><span class="sr-only">Give</span></th></tr></thead>
        <tbody>
          {#each g.surplus as s (s.productId)}
            <tr>
              <th scope="row">{s.name}</th><td>{s.category}</td><td class="num">{fmt(s.onHand, 2)}</td><td class="num">{fmt(s.keep, 2)}</td><td class="num">{fmt(s.givable, 2)} {units(s.unit, s.givable)}</td>
              <td><button type="button" onclick={() => start('surplus', { productId: s.productId, max: s.givable, unit: s.unit, label: `From surplus: ${s.name}` })} aria-label={`Give ${s.name} from surplus`}>Give</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    {#if g.unrated}<p class="hint">{g.unrated} item{g.unrated === 1 ? ' has' : 's have'} no use per week, so {g.unrated === 1 ? 'its' : 'their'} surplus can't be known. Set it in each product's Planning box.</p>{/if}
  </section>

  <section class="card" aria-labelledby="skills-h">
    <h2 id="skills-h">Skills, time and money</h2>
    {#if g.teachers.length}
      <p>Can teach: {g.teachers.map((t) => `${t.person} (${t.skill})`).join('; ')}.</p>
    {:else}
      <p class="hint">Nobody is marked "Can teach" yet (Skills).</p>
    {/if}
    <div class="row">
      <button type="button" onclick={() => start('skill')}>Record skills or time given</button>
      <button type="button" onclick={() => start('money')}>Record money given</button>
    </div>
  </section>

  <section class="card" aria-labelledby="history-h">
    <h2 id="history-h">Giving record</h2>
    {#if g.history.length === 0}<p class="hint">Nothing given yet.</p>{:else}
      <table class="data">
        <caption class="sr-only">Every gift, newest first</caption>
        <thead><tr><th scope="col">Date</th><th scope="col">To</th><th scope="col">What</th><th scope="col">Kind</th><th scope="col">Status</th></tr></thead>
        <tbody>
          {#each g.history as h, i (i)}
            <tr>
              <td>{eventStamp(h.givenOn, h.recordedAt)}</td><td>{h.recipient}{h.circle ? ` (${h.circle})` : ''}</td><td>{h.what}</td><td>{KIND_NAME[h.kind] ?? h.kind}</td>
              <td>{h.status === 'declined' ? 'Declined' : h.approvedBy ? `Approved by ${h.approvedBy}` : 'Given'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <p class="hint">Kept inside the encrypted database. Never shared with other households unless you choose to.</p>
  </section>
{/if}

<style>
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain li {
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--divider);
  }
  button.link {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--accent);
    text-decoration: underline;
  }
</style>
