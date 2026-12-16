<!--
  Batch C: Shopping trip mode. The stockpile's list (gaps to the target rung,
  then restocks), grouped by store and then by category, most basic need
  first inside each. The household says how much it will spend; the split
  gives each need tier a share, and money a tier does not need goes on to the
  next. Check things off as they go in the cart; Finish puts everything
  bought into the stockpile in one step.
-->
<script lang="ts">
  import { api, errorText, today, TIER_NAMES, type LocationRow, type ShopLine, type ShopList, type Store, type TierShare, type TripSummary } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, openGoals } from '../stores/nav.svelte';
  import { allocate, cents } from '../shopping';
  import { currencyWords, fmtMoney, loadMoney, money, otherCurrency } from '../stores/money.svelte';
  loadMoney();
  import { fmt } from '../entry';

  let list = $state<ShopList | null>(null);
  let stores = $state<Store[]>([]);
  let locations = $state<LocationRow[]>([]);
  let trips = $state<TripSummary[]>([]);
  let loadError = $state('');
  let err = $state('');
  let done = $state('');

  // The trip.
  let budget = $state('');
  let store = $state('');
  /** Shopping across a border: the trip's currency; '' for the household's. */
  let tripCurrency = $state('');
  const inTrip = (c: number) => fmtMoney(c, tripCurrency || null);
  let tripDate = $state(today());
  let split = $state<TierShare[]>([]);
  type Cart = { bought: boolean; qty: string; price: string; expires: string; location: string };
  let cart = $state<Record<string, Cart>>({});

  async function load(fresh = false) {
    try {
      const [l, s, loc, t] = await Promise.all([api.shoppingList(), api.stores(), api.locations(), api.shoppingTrips()]);
      list = l;
      stores = s;
      locations = loc;
      trips = t;
      split = l.split.map((x) => ({ ...x }));
      const c: Record<string, Cart> = {};
      for (const x of l.lines) c[x.key] = (!fresh && cart[x.key]) || { bought: false, qty: x.amount !== null && x.kind !== 'gap' ? String(x.amount) : '1', price: '', expires: '', location: '' };
      cart = c;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();
  /** A line added by hand (Readiness › Add to shopping trip, audit A1) can be taken off. */
  async function removeAdded(l: ShopLine) {
    try {
      await api.shopRemoveAdded(l.key.slice('added:'.length));
      announce(`${l.title} taken off the trip.`);
      await load();
    } catch (e) {
      loadError = errorText(e);
    }
  }

  const budgetCents = $derived(cents(budget) ?? 0);
  const costOf = (l: ShopLine) => {
    const typed = cents(cart[l.key]?.price);
    return typed ?? l.estCents;
  };
  const plan = $derived(list ? allocate(list.lines.map((l) => ({ key: l.key, tier: l.tier, costCents: costOf(l) })), budgetCents, split) : null);
  const splitTotal = $derived(split.reduce((a, s) => a + (Number(s.pct) || 0), 0));

  /** Grouped by the first store (else the kind of vendor), then by category. */
  const groups = $derived.by(() => {
    const g = new Map<string, Map<string, ShopLine[]>>();
    for (const l of list?.lines ?? []) {
      const where = l.stores[0] ?? (l.vendorKind ? `Any ${l.vendorKind.toLowerCase()}` : 'No store set');
      const cat = l.category ?? 'Other';
      if (!g.has(where)) g.set(where, new Map());
      const m = g.get(where)!;
      if (!m.has(cat)) m.set(cat, []);
      m.get(cat)!.push(l);
    }
    return [...g.entries()].map(([where, m]) => ({ where, cats: [...m.entries()] }));
  });

  function setPct(tier: number, v: string) {
    split = split.map((s) => (s.tier === tier ? { ...s, pct: Number(v) || 0 } : s));
  }
  function addTier(tier: number) {
    split = [...split, { tier, pct: 0 }].sort((a, b) => a.tier - b.tier);
  }
  const missingTiers = $derived([1, 2, 3, 4, 5].filter((t) => !split.some((s) => s.tier === t)));
  async function saveSplit(reset: boolean) {
    err = '';
    try {
      await api.saveShopSplit(reset ? null : $state.snapshot(split));
      announce(reset ? 'The split is back to the default.' : 'Your split is saved.');
      await load();
    } catch (e) {
      err = errorText(e);
    }
  }

  const checked = $derived((list?.lines ?? []).filter((l) => cart[l.key]?.bought));
  async function finish() {
    err = '';
    done = '';
    const lines = checked
      .filter((l) => l.productId)
      .map((l) => {
        const c = cart[l.key];
        return { productId: l.productId!, quantity: Number(c.qty) || 0, costCents: cents(c.price), expiresOn: c.expires || null, locationId: c.location || null };
      });
    try {
      const r = await api.finishTrip({ tripDate, store: store || null, budgetCents: cents(budget), currency: otherCurrency(tripCurrency), split: splitTotal === 100 ? $state.snapshot(split) : [], notes: null, lines });
      const notStocked = checked.filter((l) => !l.productId).map((l) => l.title);
      done =
        `${r.lots} item${r.lots === 1 ? '' : 's'} put away in the stockpile.` +
        (r.toFinish.length ? ` Add the dates at home for: ${r.toFinish.join(', ')} (marked to finish).` : '') +
        (notStocked.length ? ` Add these in Inventory: ${notStocked.join(', ')}.` : '');
      announce(done);
      await load(true);
    } catch (e) {
      err = errorText(e);
    }
  }

  const fitText = { fits: 'Fits the budget', over: 'Over this tier’s share', unpriced: 'No price yet' } as const;
</script>

<h1 id="screen-title" tabindex="-1">Shopping trip</h1>

<p class="hint lead">
  This list is for the <strong>stockpile</strong>. Your everyday groceries and supplies are not tracked in the app: in an emergency, use them up first,
  then draw on the stockpile. That keeps a buffer, and the buffer is resilience.
</p>
<p class="hint">The list comes from your target on <button type="button" class="linkish" onclick={() => openGoals('targets')}>Goals (stock targets) ›</button>: first the gaps to it, then restocks.</p>

{#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
{#if !list}
  {#if !loadError}<p role="status">Loading…</p>{/if}
{:else}
  <section class="card" aria-labelledby="spend-h">
    <h2 id="spend-h">How much will you spend on this trip?</h2>
    <div class="grid">
      <div class="field"><label for="trip-budget">Amount ({currencyWords(tripCurrency)})</label><input id="trip-budget" type="number" min="0" step="0.01" bind:value={budget} /></div>
      <div class="field">
        <label for="trip-cur">Paying in</label>
        <select id="trip-cur" bind:value={tripCurrency}>
          <option value="">{currencyWords()} (this household's)</option>
          {#each money.list.filter((c) => c.code !== money.household) as c (c.code)}<option value={c.code}>{c.name} ({c.code})</option>{/each}
        </select>
      </div>
      <div class="field">
        <label for="trip-store">Store</label>
        <input id="trip-store" type="text" list="trip-stores" bind:value={store} />
        <datalist id="trip-stores">{#each stores as s (s.id)}<option value={s.name}></option>{/each}</datalist>
      </div>
      <div class="field"><label for="trip-date">Date</label><input id="trip-date" type="date" bind:value={tripDate} /></div>
    </div>

    <h3>The split across needs</h3>
    <p class="hint">
      The order, water and food and medicine and warmth first, then safety, then the rest, comes from emergency preparedness sources (FEMA, Ready.gov,
      the survival "rule of threes"). No source publishes percentages, so the default ones are worked out from your own list: {list.splitBasis}
      Money a tier does not need goes on to the next. Change any percentage you like.
    </p>
    <table class="data">
      <caption class="sr-only">Share of the budget for each need tier</caption>
      <thead><tr><th scope="col">Need tier</th><th scope="col">Percent</th><th scope="col">Its share</th><th scope="col">With what earlier tiers left</th><th scope="col">Planned</th></tr></thead>
      <tbody>
        {#each split as s (s.tier)}
          {@const p = plan?.tiers.find((t) => t.tier === s.tier)}
          <tr>
            <th scope="row">{s.tier}. {TIER_NAMES[s.tier - 1]}</th>
            <td><label class="sr-only" for={`pct-${s.tier}`}>Percent for {TIER_NAMES[s.tier - 1]}</label><input id={`pct-${s.tier}`} class="narrow" type="number" min="0" max="100" step="1" value={s.pct} oninput={(e) => setPct(s.tier, e.currentTarget.value)} /> %</td>
            <td>{inTrip(p?.shareCents ?? 0)}</td>
            <td>{inTrip(p?.availCents ?? 0)}</td>
            <td>{inTrip(p?.usedCents ?? 0)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class:error={splitTotal !== 100} role={splitTotal !== 100 ? 'alert' : undefined}>Total: {splitTotal}%{splitTotal !== 100 ? ' (must add up to 100%)' : ''}</p>
    <div class="row">
      {#each missingTiers as t (t)}<button type="button" onclick={() => addTier(t)}>Add tier {t}: {TIER_NAMES[t - 1]}</button>{/each}
      <button type="button" onclick={() => saveSplit(false)} disabled={splitTotal !== 100}>Save as my split</button>
      {#if list.splitIsCustom}<button type="button" onclick={() => saveSplit(true)}>Go back to the default</button>{/if}
    </div>
  </section>

  <section class="card" aria-labelledby="list-h">
    <h2 id="list-h">The list</h2>
    {#if list.lines.length === 0}
      <p>Nothing to get: the stockpile meets its targets.</p>
    {/if}
    {#each groups as g (g.where)}
      <h3>{g.where}</h3>
      {#each g.cats as [cat, lines] (cat)}
        <h4>{cat}</h4>
        <ul class="plain">
          {#each lines as l (l.key)}
            {@const c = cart[l.key]}
            {@const f = plan?.fit[l.key]}
            <li class="shop-line" class:urgent={l.urgent}>
              <label class="check">
                <input type="checkbox" bind:checked={c.bought} />
                <strong>{l.title}</strong>{#if l.amount !== null && l.kind !== 'restock'}: {fmt(l.amount, 2)} {l.unit}{/if}
              </label>
              <span class="hint">{l.tier}. {TIER_NAMES[l.tier - 1]}. {l.why}{#if l.unitPriceCents !== null} Last price {fmtMoney(l.unitPriceCents)} each.{/if}</span>
              {#if l.kind === 'added'}<button type="button" class="linkish" onclick={() => removeAdded(l)} aria-label={`Take ${l.title} off the trip`}>Take it off</button>{/if}
              {#if budgetCents > 0 && f}<span class={`status ${f === 'fits' ? 'ok' : f === 'over' ? 'low' : 'info'}`}>{fitText[f]}</span>{/if}
              {#if c.bought}
                {#if l.productId}
                  <div class="grid">
                    <div class="field"><label for={`q-${l.key}`}>How many</label><input id={`q-${l.key}`} type="number" min="0" step="any" bind:value={c.qty} /></div>
                    <div class="field"><label for={`p-${l.key}`}>Price paid, all of them ({currencyWords(tripCurrency)})</label><input id={`p-${l.key}`} type="number" min="0" step="0.01" bind:value={c.price} /></div>
                    <div class="field"><label for={`e-${l.key}`}>Use by or best by</label><input id={`e-${l.key}`} type="date" bind:value={c.expires} /></div>
                    <div class="field">
                      <label for={`l-${l.key}`}>Put it in</label>
                      <select id={`l-${l.key}`} bind:value={c.location}>
                        <option value="">No place yet</option>
                        {#each locations as loc (loc.id)}<option value={loc.id}>{loc.path}</option>{/each}
                      </select>
                    </div>
                  </div>
                {:else}
                  <p class="hint">Not one product yet: add what you bought in Inventory when you are home.</p>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      {/each}
    {/each}
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    {#if done}<p role="status">{done}</p>{/if}
    <div class="row">
      <button type="button" class="primary" onclick={finish} disabled={checked.length === 0}>Finish the trip ({checked.length} checked)</button>
      <button type="button" class="link" onclick={() => go('inventory')}>Open Inventory</button>
    </div>
  </section>

  <section class="card" aria-labelledby="trips-h">
    <h2 id="trips-h">Recent trips</h2>
    {#if trips.length === 0}
      <p>No trips recorded yet.</p>
    {:else}
      <ul class="plain">
        {#each trips.slice(0, 5) as t (t.id)}
          <li>{t.tripDate}{t.store ? `, ${t.store}` : ''}: {fmtMoney(t.spentCents, t.currency)} spent{t.budgetCents !== null ? ` of ${fmtMoney(t.budgetCents, t.currency)} planned` : ''}, {t.items} item{t.items === 1 ? '' : 's'}</li>
        {/each}
      </ul>
      <p class="hint">The Shopping list report has every trip, and spending by month and need tier.</p>
    {/if}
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
  button.link {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--accent);
    text-decoration: underline;
  }
  .lead {
    max-width: 60rem;
  }
  .narrow {
    width: 5rem;
  }
  .shop-line {
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .shop-line.urgent strong::after {
    content: ' (urgent)';
  }
</style>
