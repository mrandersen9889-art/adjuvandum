<!--
  Inventory: every product by category, with status cues; Create New Entry
  and Quick save; one product's detail; Water (author, 2026-11-30: stored water by place, and its sources);
  Meals (author, 2026-12-05: plates built from stock, portion by portion, and what was eaten);
  the locations tree; and Just received, goods from the
  Table waiting to be checked and put away (shown only while something waits).
-->
<script lang="ts">
  import { api, errorText, today, type Category, type LocationRow, type ProductFocus, type ProductRow } from '../api';
  import { go, openGiving, openMeals, pending } from '../stores/nav.svelte';
  import { fmt } from '../entry';
  import EntryForm from '../components/EntryForm.svelte';
  import ProductView from '../components/ProductView.svelte';
  import StockDialog from '../components/StockDialog.svelte';
  import JustReceived from '../components/JustReceived.svelte';
  import WaterPage from '../components/WaterPage.svelte';
  import MealsPage from '../components/MealsPage.svelte';
  import RadioPage from '../components/RadioPage.svelte';

  /** The Take or Add window, opened from a row (process map, flows B and C). */
  let stockFor = $state<{ id: string; mode: 'take' | 'add' } | null>(null);
  let rowMsg = $state('');

  type View = { kind: 'list' } | { kind: 'new' } | { kind: 'product'; id: string } | { kind: 'received' } | { kind: 'water' } | { kind: 'meals' } | { kind: 'radio' };
  let view = $state<View>({ kind: 'list' });
  /** Set when the dashboard opens a product at a particular field. */
  let focus = $state<ProductFocus | null>(null);
  /** Within Giving's near-expiry window: 60 days (src-tauri/src/rhythm/giving.rs NEAR_EXPIRY_DAYS). */
  const soon = (d: string | null) => !!d && (Date.parse(d) - Date.parse(today())) / 86_400_000 <= 60;
  $effect(() => {
    if (!pending.meals) return;
    pending.meals = false;
    view = { kind: 'meals' };
  });
  $effect(() => {
    const p = pending.product;
    if (!p) return;
    pending.product = null;
    focus = p.focus;
    view = { kind: 'product', id: p.id };
    if (!p.focus) focusTitle();
  });

  let categories = $state<Category[]>([]);
  let locations = $state<LocationRow[]>([]);
  let rows = $state<ProductRow[]>([]);
  // Items lent through the Community aid ledger (Phase 9): product id → who has them.
  let loans = $state<Record<string, string[]>>({});
  // Longevity (batch F): each product's 0-100 score.
  let scores = $state<Record<string, number>>({});

  // The view (the author, 2026-11-25): Perishable and Non-perishable, each by the nine
  // categories. Any column header sorts: names A to Z, numbers greatest first, dates
  // soonest first; a second click reverses.
  type SortKey = 'name' | 'onHand' | 'days' | 'expiry' | 'longevity' | 'kind';
  let sortKey = $state<SortKey>('name');
  let sortDir = $state<1 | -1>(1);
  function sortBy(k: SortKey) {
    if (sortKey === k) sortDir = sortDir === 1 ? -1 : 1;
    else {
      sortKey = k;
      sortDir = 1;
    }
  }
  const label = (r: ProductRow) => `${r.brand ? `${r.brand} ` : ''}${r.name}`;
  const KIND_WORD = { used_up: 'Used up', kept: 'Kept and reused' } as const;
  function compare(a: ProductRow, b: ProductRow): number {
    // Missing values always sink to the bottom, whichever way it is sorted.
    const num = (x: number | null | undefined, y: number | null | undefined) => (x == null ? (y == null ? 0 : 1) : y == null ? -1 : sortDir * (y - x));
    switch (sortKey) {
      case 'onHand':
        return num(a.onHand, b.onHand);
      case 'days':
        return num(a.daysOfCoverage, b.daysOfCoverage);
      case 'longevity':
        return num(scores[a.id], scores[b.id]);
      case 'expiry':
        return a.nextExpiry == null ? (b.nextExpiry == null ? 0 : 1) : b.nextExpiry == null ? -1 : sortDir * a.nextExpiry.localeCompare(b.nextExpiry);
      case 'kind':
        return sortDir * (a.keepKind ?? 'zz').localeCompare(b.keepKind ?? 'zz');
      default:
        return sortDir * label(a).localeCompare(label(b), undefined, { sensitivity: 'base' });
    }
  }
  const groups = $derived.by(() =>
    [
      { id: 'perishable', title: 'Perishable', about: 'Dated, or food, water and medicine: they spoil.', rows: rows.filter((r) => r.perishable) },
      { id: 'lasting', title: 'Non-perishable', about: 'No date: used up (fuel, batteries, soap) or kept and reused (tools, equipment).', rows: rows.filter((r) => !r.perishable) },
    ].map((g) => ({
      ...g,
      cats: [...new Set(g.rows.map((r) => r.categoryCode))]
        .sort((x, y) => x - y)
        .map((code) => ({ code, name: g.rows.find((r) => r.categoryCode === code)!.category, rows: g.rows.filter((r) => r.categoryCode === code).sort(compare) })),
    })),
  );
  const ariaSort = (k: SortKey) => (sortKey === k ? (sortDir === 1 ? (k === 'name' || k === 'expiry' || k === 'kind' ? 'ascending' : 'descending') : k === 'name' || k === 'expiry' || k === 'kind' ? 'descending' : 'ascending') : 'none');
  let categoryId = $state('');
  let query = $state('');
  let error = $state('');
  let loaded = $state(false);

  async function loadAll() {
    try {
      [categories, locations] = await Promise.all([api.categories(), api.locations()]);
      await loadRows();
    } catch (e) {
      error = errorText(e);
    }
  }
  // Goods from the Table not yet put away (author, 2026-11-30).
  let waiting = $state(0);
  async function loadRows() {
    api.exchangeReceived().then((r) => (waiting = r.length)).catch(() => {});
    try {
      [rows, scores, loans] = await Promise.all([
        api.products(categoryId || null, query.trim() || null),
        api.longevityScores().catch(() => ({}) as Record<string, number>),
        api.communityLoansOut().catch(() => ({}) as Record<string, string[]>),
      ]);
      loaded = true;
    } catch (e) {
      error = errorText(e);
    }
  }
  loadAll();

  let timer: ReturnType<typeof setTimeout> | undefined;
  function onFilter() {
    clearTimeout(timer);
    timer = setTimeout(loadRows, 150);
  }

  function focusTitle() {
    queueMicrotask(() => document.getElementById('screen-title')?.focus());
  }
  function show(v: View) {
    focus = null;
    view = v;
    focusTitle();
  }
  async function afterSave(id: string) {
    await loadRows();
    show({ kind: 'product', id });
  }
</script>

<h1 id="screen-title" tabindex="-1">Inventory</h1>
<p class="hint"><strong>Inventory is for hunkering down</strong>: what you have to stay home on. What goes with you if you must leave is packed in <button type="button" class="linkish" onclick={() => go('kits')}>Kits (bugging out) ›</button></p>
<p class="hint"><strong>Track the stockpile here, not everyday supplies.</strong> In an emergency, use up the everyday pantry and supplies first, then draw on the stockpile: the gap between them is your buffer.</p>

{#if waiting > 0 && view.kind !== 'received'}
  <div class="card waiting" role="status">
    <p><strong>{waiting === 1 ? '1 thing' : `${waiting} things`} from the Table {waiting === 1 ? 'waits' : 'wait'} to be put away.</strong> Check each one's name, category and dates, and choose where it is kept.</p>
    <button type="button" class="primary" onclick={() => show({ kind: 'received' })}>Put them away</button>
  </div>
{/if}

<div class="row tabs" role="group" aria-label="Inventory views">
  <button type="button" aria-pressed={view.kind === 'list' || view.kind === 'product'} onclick={() => show({ kind: 'list' })}>Products</button>
  <button type="button" class="primary" aria-pressed={view.kind === 'new'} onclick={() => show({ kind: 'new' })}>Create new entry</button>
  <button type="button" aria-pressed={view.kind === 'water'} onclick={() => show({ kind: 'water' })}>Water</button>
  <button type="button" aria-pressed={view.kind === 'meals'} onclick={() => show({ kind: 'meals' })}>Meals</button>
  <button type="button" aria-pressed={view.kind === 'radio'} onclick={() => show({ kind: 'radio' })}>Radio</button>
  {#if waiting > 0 || view.kind === 'received'}
    <button type="button" aria-pressed={view.kind === 'received'} onclick={() => show({ kind: 'received' })}>Just received ({waiting})</button>
  {/if}
</div>

{#if error}<p class="error" role="alert">{error}</p>{/if}

{#if view.kind === 'new'}
  <EntryForm {categories} {locations} onsaved={afterSave} oncancel={() => show({ kind: 'list' })} />
{:else if view.kind === 'product'}
  {#key view.id}
    <ProductView productId={view.id} {categories} {locations} {focus} onback={() => show({ kind: 'list' })} onchanged={loadRows} />
  {/key}
{:else if view.kind === 'radio'}
  <RadioPage />
{:else if view.kind === 'meals'}
  <MealsPage onchanged={loadRows} />
{:else if view.kind === 'water'}
  <WaterPage {locations} onchanged={loadRows} />
{:else if view.kind === 'received'}
  <JustReceived {categories} {locations} onchanged={loadRows} />
{:else}
  <div class="row filters">
    <div class="field">
      <label for="inv-cat">Category</label>
      <select id="inv-cat" bind:value={categoryId} onchange={loadRows}>
        <option value="">All categories</option>
        {#each categories as c (c.id)}<option value={c.id}>{c.code}. {c.name}</option>{/each}
      </select>
    </div>
    <div class="field">
      <label for="inv-q">Filter by name or brand</label>
      <input id="inv-q" type="search" bind:value={query} oninput={onFilter} />
    </div>
  </div>
  <p class="hint">Click a column heading to sort by it; click again to reverse.</p>

  {#if rowMsg}<p class="success" role="status">{rowMsg}</p>{/if}
  {#if loaded && rows.length === 0}
    <section class="card">
      <h2>Nothing here yet</h2>
      <p>Use <strong>Create new entry</strong> to add the first item. Search finds your own products first, then the 1,163-item curated catalog.</p>
    </section>
  {:else if rows.length}
    {#each groups as g (g.id)}
      {#if g.rows.length}
        <details class="group" open>
          <summary><h2 class="gh">{g.title} <span class="hint">({g.rows.length}) {g.about}</span></h2></summary>
          {#each g.cats as c (c.code)}
            <h3 class="ch">{c.code}. {c.name} <span class="hint">({c.rows.length})</span></h3>
            <div class="scroll">
              <table class="data">
                <caption class="sr-only">{g.title}: {c.name}</caption>
                <thead>
                  <tr>
                    <th scope="col" aria-sort={ariaSort('name')}><button type="button" class="sorth" onclick={() => sortBy('name')}>Product{sortKey === 'name' ? (sortDir === 1 ? ' ▲' : ' ▼') : ''}</button></th>
                    <th scope="col" aria-sort={g.id === 'lasting' ? ariaSort('kind') : undefined}>{g.id === 'lasting' ? '' : 'Subcategory'}{#if g.id === 'lasting'}<button type="button" class="sorth" onclick={() => sortBy('kind')}>Kind{sortKey === 'kind' ? (sortDir === 1 ? ' ▲' : ' ▼') : ''}</button>{/if}</th>
                    <th scope="col" class="num" aria-sort={ariaSort('onHand')}><button type="button" class="sorth" onclick={() => sortBy('onHand')}>On hand{sortKey === 'onHand' ? (sortDir === 1 ? ' ▼' : ' ▲') : ''}</button></th>
                    <th scope="col" class="num" aria-sort={ariaSort('days')}><button type="button" class="sorth" onclick={() => sortBy('days')}>Days covered{sortKey === 'days' ? (sortDir === 1 ? ' ▼' : ' ▲') : ''}</button></th>
                    <th scope="col" aria-sort={ariaSort('expiry')}><button type="button" class="sorth" onclick={() => sortBy('expiry')}>Next expiry{sortKey === 'expiry' ? (sortDir === 1 ? ' ▲' : ' ▼') : ''}</button></th>
                    <th scope="col" class="num" aria-sort={ariaSort('longevity')}><button type="button" class="sorth" onclick={() => sortBy('longevity')}>Longevity{sortKey === 'longevity' ? (sortDir === 1 ? ' ▼' : ' ▲') : ''}</button></th>
                    <th scope="col">Status</th>
                    <th scope="col"><span class="sr-only">Take or add</span></th>
                  </tr>
                </thead>
                <tbody>
                  {#each c.rows as r (r.id)}
                    <tr>
                      <th scope="row">
                        <button type="button" class="link" onclick={() => show({ kind: 'product', id: r.id })}>{label(r)}</button>
                        {#if loans[r.id]?.length}<span class="loan">On loan: {loans[r.id].join('; ')}</span>{/if}
                      </th>
                      <td>
                        {#if g.id === 'lasting'}{r.keepKind ? KIND_WORD[r.keepKind] : 'Not set'}{:else}{r.subcategory ?? '—'}{/if}
                      </td>
                      <td class="num">{fmt(r.onHand)} {r.unit}</td>
                      <td class="num">{r.daysOfCoverage === null ? '—' : fmt(r.daysOfCoverage, 0)}</td>
                      <td>
                        {r.nextExpiry ?? (r.needsDate ? 'Add a date' : '—')}
                        <!-- Audit E3 (2026-12-11): within Giving's near-expiry window (60 days), use it or give it. -->
                        {#if soon(r.nextExpiry) && r.onHand > 0}
                          <br />{#if r.categoryCode === 1 && !['Water', 'Filters'].includes(r.subcategory ?? '')}<button type="button" class="linkish" onclick={() => openMeals()} aria-label={`Use ${label(r)} soon: plan it in a meal`}>Plan it in a meal ›</button> · {/if}<button type="button" class="linkish" onclick={() => openGiving(r.id, label(r))} aria-label={`Give ${label(r)} before it expires`}>Give it ›</button>
                        {/if}
                      </td>
                      <td class="num">{scores[r.id] ?? '—'}</td>
                      <td>
                        {#if r.incomplete}<span class="cue warn">Incomplete</span>{/if}
                        {#if r.belowReorderPoint}<span class="cue warn">Reorder</span> <button type="button" class="linkish" onclick={() => go('shopping')} aria-label={`${label(r)} is on the shopping trip: open it`}>On the shopping trip ›</button>{/if}
                        {#if r.needsSpare}<span class="cue warn">No spare</span>{/if}
                        {#if r.singlePlace}<span class="cue warn">One place</span>{/if}
                        {#if !r.incomplete && !r.belowReorderPoint && !r.needsSpare && !r.singlePlace}<span class="cue good">OK</span>{/if}
                      </td>
                      <td class="acts">
                        <button type="button" onclick={() => (stockFor = { id: r.id, mode: 'take' })} aria-label={`Take ${label(r)}`} disabled={r.onHand <= 0}>Take</button>
                        <button type="button" onclick={() => (stockFor = { id: r.id, mode: 'add' })} aria-label={`Add ${label(r)}`}>Add</button>
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/each}
        </details>
      {/if}
    {/each}
  {/if}
{/if}

{#if stockFor}
  {#key stockFor.id + stockFor.mode}
    <StockDialog
      productId={stockFor.id}
      mode={stockFor.mode}
      {categories}
      {locations}
      onclose={async (changed, m) => {
        stockFor = null;
        rowMsg = m ?? '';
        if (changed) await loadRows();
      }}
    />
  {/key}
{/if}

<style>
  .waiting {
    border-left: 4px solid var(--accent);
    margin-bottom: 0.75rem;
  }
  .tabs {
    margin-bottom: 1.25rem;
  }
  .tabs button[aria-pressed='true'] {
    border-color: var(--accent);
  }
  .acts {
    white-space: nowrap;
  }
  .acts button + button {
    margin-left: 0.3rem;
  }
  .filters {
    align-items: flex-end;
  }
  button.link {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--accent);
    text-decoration: underline;
    text-align: left;
  }
  .loan {
    display: inline-block;
    margin-left: 0.4rem;
    font-size: 0.8rem;
    font-weight: 600;
    border: 1px solid var(--accent);
    border-radius: 1rem;
    padding: 0 0.5rem;
  }
  .group > summary {
    cursor: pointer;
  }
  .gh {
    display: inline;
    font-size: 1.3rem;
  }
  .ch {
    margin: 0.9rem 0 0.3rem;
  }
  .sorth {
    background: none;
    border: 0;
    padding: 0;
    font: inherit;
    font-weight: 700;
    color: inherit;
    cursor: pointer;
    text-align: inherit;
  }
  .sorth:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }
  .scroll {
    overflow-x: auto;
  }
</style>
