<!--
  Create New Entry (spec: "Create New Entry process (decided)").
  1. Search first: your own products, then the curated catalog, then "New product".
  2. A match prefills everything (all still editable); a new product picks its
     category and subcategory, then the template's fields.
  3. Quantity and lot details.  4. Split across locations.
  5. Save: catalog matches save directly with Undo; new products get a review
     screen first. Quick save needs only name, category, quantity (and location).

  Safety gates (never weakened): a catalog entry's look-alike warning must be
  read; a mushroom needs the identification checklist; a carrot-family plant
  can be logged only as bought or garden-grown, never foraged; dangerous rows
  can't be stocked. SafetyGates shows them; the backend checks them again
  (knowledge::safety), including for a plant typed in as a new product and
  for stock added later.
-->
<script lang="ts">
  import { api, errorText, type Category, type CatalogEntry, type FieldDef, type Gates, type Hit, type LocationRow, type ProductInput } from '../api';
  import { newAck, stockProblems } from '../safety';
  import SafetyGates from './SafetyGates.svelte';
  import { newLot, lotProblems, lotInput, splitsInput, usdaEstimates } from '../entry';
  import ReferenceFood from './ReferenceFood.svelte';
  import StovePicker from './StovePicker.svelte';
  import BurnerPick from './BurnerPick.svelte';
  import { announce } from '../stores/announce.svelte';
  import TemplateFields from './TemplateFields.svelte';
  import PlanningFields from './PlanningFields.svelte';
  import LotFields from './LotFields.svelte';
  import VendorCard from './VendorCard.svelte';

  let {
    categories,
    locations,
    onsaved,
    oncancel,
  }: { categories: Category[]; locations: LocationRow[]; onsaved: (productId: string) => void; oncancel: () => void } = $props();

  type Mode = 'search' | 'details' | 'restock' | 'review';
  let mode = $state<Mode>('search');
  let query = $state('');
  let hits = $state<Hit[]>([]);
  let searched = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  let p = $state<ProductInput>(blank());
  let attrs = $state<Record<string, unknown>>({});
  let fields = $state<FieldDef[]>([]);
  let lot = $state(newLot());
  let catalog = $state<CatalogEntry | null>(null);
  let restock = $state<{ id: string; name: string; unit: string } | null>(null);
  let errors = $state<string[]>([]);
  let busy = $state(false);
  // Where to buy it, saved with the new product (batch C).
  let vendorKind = $state('');
  let vendorStores = $state<string[]>([]);

  // Safety-gate state: what this plant or fungus requires, and what the person confirmed.
  let gates = $state<Gates | null>(null);
  let ack = $state(newAck());
  async function loadGates(q: { catalogItemId?: string | null; productId?: string | null; name?: string | null }) {
    ack = newAck();
    gates = await api.safetyGates(q).catch(() => null);
  }
  // A new product typed by hand still meets the gates if its name is a plant or fungus in the catalog.
  let nameTimer: ReturnType<typeof setTimeout> | undefined;
  function onNameInput() {
    if (catalog) return;
    clearTimeout(nameTimer);
    nameTimer = setTimeout(() => {
      api.safetyGates({ name: p.name }).then((g) => {
        if ((g?.name ?? null) !== (gates?.name ?? null)) {
          gates = g;
          ack = newAck();
        }
      }).catch(() => {});
    }, 300);
  }

  function blank(): ProductInput {
    return { name: '', brand: '', categoryId: '', subcategoryId: null, unit: 'each', renewable: 'unknown', critical: false, heldFor: 'household' };
  }

  const category = $derived(categories.find((c) => c.id === p.categoryId));

  // USDA estimates for empty nutrition fields, refreshed when the reference or serving size changes.
  let estimates = $state<Record<string, number>>({});
  let estimateErr = $state('');
  $effect(() => {
    void attrs.reference_fdc_id;
    void attrs.serving_size_g;
    usdaEstimates($state.snapshot(attrs)).then((e) => {
      estimates = e.values;
      estimateErr = e.error;
    });
  });

  // Load the template whenever category or subcategory changes.
  $effect(() => {
    const c = p.categoryId;
    const s = p.subcategoryId ?? null;
    if (!c) {
      fields = [];
      return;
    }
    api.templateFields(c, s).then((f) => (fields = f)).catch(() => (fields = []));
  });

  function onQuery() {
    clearTimeout(timer);
    const q = query.trim();
    if (q.length < 2) {
      hits = [];
      searched = false;
      return;
    }
    timer = setTimeout(async () => {
      try {
        hits = await api.search(q, ['product', 'catalog_item']);
      } catch {
        hits = [];
      }
      searched = true;
    }, 150);
  }

  async function pick(h: Hit) {
    errors = [];
    if (h.kind === 'product') {
      const d = await api.productDetail(h.id);
      const r = { id: d.id, name: d.brand ? `${d.brand} ${d.name}` : d.name, unit: d.unit ?? 'each' };
      restock = r;
      lot = newLot();
      await loadGates({ productId: d.id });
      mode = 'restock';
      announce(`Adding stock to ${r.name}`);
      return;
    }
    const c = await api.catalogEntry(h.id);
    catalog = c;
    await loadGates({ catalogItemId: c.id });
    p = { ...blank(), name: c.name, categoryId: c.categoryId, subcategoryId: c.subcategoryId, catalogItemId: c.id };
    attrs = {};
    mode = 'details';
    announce(`${c.name} from the catalog. Fields are filled in and can be changed.`);
  }

  function startNew() {
    catalog = null;
    p = { ...blank(), name: query.trim() };
    void loadGates({ name: p.name });
    attrs = {};
    mode = 'details';
    announce('New product');
  }

  // ----- safety gates -----
  const cautions = $derived(catalog?.extra?.['Cautions and interactions'] ?? null);
  const gateProblems = $derived(stockProblems(gates, ack));

  // ----- saving -----
  function problems(): string[] {
    const out: string[] = [];
    if (!p.name.trim()) out.push('Enter a name.');
    if (!p.categoryId) out.push('Choose a category.');
    out.push(...lotProblems(lot));
    out.push(...gateProblems);
    return out;
  }

  /** quick: Quick save. confirmed: the review screen was accepted. */
  async function save(quick: boolean, confirmed = false) {
    errors = problems();
    if (errors.length) {
      announce(`Not saved. ${errors.join(' ')}`);
      return;
    }
    if (!quick && !confirmed) {
      mode = 'review';
      announce('Check the new item, then confirm and save, go back and edit, or discard it.');
      return;
    }
    busy = true;
    try {
      const product: ProductInput = { ...p, attributes: quick ? {} : $state.snapshot(attrs), incomplete: quick, safety: gates ? $state.snapshot(ack) : null };
      const id = await api.createEntry(product, lotInput(lot), splitsInput(lot));
      if (vendorKind || vendorStores.length) await api.setProductVendor(id, vendorKind || null, $state.snapshot(vendorStores)).catch(() => {});
      const name = p.brand ? `${p.brand} ${p.name}` : p.name;
      announce(quick ? `Quick saved ${name}. It is marked incomplete until finished.` : `Saved ${name}.`);
      onsaved(id);
    } catch (e) {
      errors = [errorText(e)];
    } finally {
      busy = false;
    }
  }

  async function saveRestock() {
    errors = [...lotProblems(lot), ...stockProblems(gates, ack)];
    if (errors.length || !restock) return;
    busy = true;
    try {
      await api.addLots(restock.id, { ...lotInput(lot), safety: gates ? $state.snapshot(ack) : null }, splitsInput(lot));
      announce(`Added ${lot.quantity} to ${restock.name}.`);
      onsaved(restock.id);
    } catch (e) {
      errors = [errorText(e)];
    } finally {
      busy = false;
    }
  }


</script>

<section class="card" aria-labelledby="entry-h">
  <h2 id="entry-h">Create new entry</h2>

  {#if mode === 'search'}
    <div class="field">
      <label for="entry-search">Search by brand or product</label>
      <input id="entry-search" type="search" autocomplete="off" bind:value={query} oninput={onQuery} aria-describedby="entry-search-h" />
      <span class="hint" id="entry-search-h">Your own products come first, then the curated catalog.</span>
    </div>
    <p class="sr-only" role="status">{searched ? `${hits.length} suggestions` : ''}</p>
    {#if hits.length}
      <ul class="hits" aria-label="Suggestions">
        {#each hits as h (h.kind + h.id)}
          <li>
            <button type="button" onclick={() => pick(h)}>
              <span class="hit-name">{h.name}</span>
              <span class="hint">{h.kind === 'product' ? 'Yours · add stock' : h.detail}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="row">
      <button type="button" class="primary" onclick={startNew}>New product{query.trim() ? `: ${query.trim()}` : ''}</button>
      <button type="button" onclick={oncancel}>Cancel</button>
    </div>
  {:else if mode === 'restock' && restock}
    <h3>Add stock: {restock.name}</h3>
    {#if gates}<SafetyGates {gates} bind:ack idPrefix="restock-gate" />{/if}
    <LotFields bind:lot {locations} unit={restock.unit} idPrefix="restock" />
    {#if errors.length}<ul class="error-list" role="alert">{#each errors as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
    <div class="row">
      <button type="button" class="primary" disabled={busy} onclick={saveRestock}>Save</button>
      <button type="button" onclick={() => (mode = 'search')}>Back to search</button>
      <button type="button" onclick={oncancel}>Cancel</button>
    </div>
  {:else if mode === 'review'}
    <h3>Check the new item</h3>
    <dl class="review">
      <dt>Name</dt><dd>{p.brand ? `${p.brand} ` : ''}{p.name}</dd>
      <dt>Category</dt><dd>{category?.name}{p.subcategoryId ? ` › ${category?.subcategories.find((s) => s.id === p.subcategoryId)?.name}` : ''}</dd>
      <dt>Quantity</dt><dd>{lot.quantity} {p.unit}</dd>
      <dt>Stored at</dt>
      <dd>
        {#each lot.splits as s, i (i)}
          <span class="place">{locations.find((l) => l.id === s.locationId)?.path ?? 'No location set'}{lot.splits.length > 1 ? `: ${s.quantity}` : ''}</span>
        {/each}
      </dd>
      <dt>Expires</dt><dd>{lot.expiresOn || 'No date'}</dd>
      <dt>Details filled in</dt><dd>{Object.values(attrs).filter((v) => v !== undefined && v !== '').length} of {fields.length}</dd>
    </dl>
    {#if errors.length}<ul class="error-list" role="alert">{#each errors as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
    <div class="row">
      <button type="button" class="primary" disabled={busy} onclick={() => save(false, true)}>Confirm and save</button>
      <button type="button" onclick={() => (mode = 'details')}>Go back and edit</button>
      <button type="button" class="danger" onclick={() => { announce('Discarded. Nothing was saved.'); oncancel(); }}>Discard</button>
    </div>
  {:else}
    {#if catalog}
      <div class="catalog-note">
        <p><strong>From the catalog:</strong> {catalog.what ?? ''} {catalog.howUsed ? `— ${catalog.howUsed}` : ''}</p>
        {#if catalog.source}<p class="hint">Source: {catalog.source}</p>{/if}
      </div>
    {/if}

    {#if gates}<SafetyGates {gates} bind:ack idPrefix="new-gate" />{/if}
    {#if cautions && !/^none\b/i.test(cautions)}
      <div class="gate caution">
        <h3>Cautions and interactions</h3>
        <p>{cautions}</p>
        <p class="hint">Herbs never substitute for a prescription.</p>
      </div>
    {/if}
    <div class="grid">
      <div class="field">
        <label for="entry-name">Name</label>
        <input id="entry-name" type="text" bind:value={p.name} oninput={onNameInput} required />
      </div>
      <div class="field">
        <label for="entry-brand">Brand (optional)</label>
        <input id="entry-brand" type="text" bind:value={p.brand} />
      </div>
      <div class="field">
        <label for="entry-cat">Category</label>
        <select id="entry-cat" bind:value={p.categoryId} onchange={() => (p.subcategoryId = null)}>
          <option value="">Choose…</option>
          {#each categories as c (c.id)}<option value={c.id}>{c.code}. {c.name}</option>{/each}
        </select>
      </div>
      <div class="field">
        <label for="entry-sub">Subcategory</label>
        <select id="entry-sub" value={p.subcategoryId ?? ''} onchange={(e) => (p.subcategoryId = e.currentTarget.value || null)} disabled={!category} aria-describedby="entry-sub-h">
          <option value="">None</option>
          {#each category?.subcategories ?? [] as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </select>
        <span class="hint" id="entry-sub-h">The subcategory decides which detail fields appear, such as nutrition per serving for food.</span>
      </div>
      <div class="field">
        <label for="entry-unit">Unit</label>
        <input id="entry-unit" type="text" bind:value={p.unit} aria-describedby="entry-unit-h" />
        <span class="hint" id="entry-unit-h">each, can, lb, gal, box…</span>
      </div>
    </div>

    <LotFields bind:lot {locations} unit={p.unit ?? 'each'} idPrefix="new" />

    {#if fields.some((f) => f.key === 'serving_size_g')}
      <ReferenceFood bind:attrs idPrefix="new-ref" />
      {#if estimateErr}<p class="error" role="alert">{estimateErr}</p>{/if}
    {/if}
    {#if fields.some((f) => f.key === 'fuel_type') && fields.some((f) => f.key === 'hours_per_day')}
      <!-- A heater or a light: picked from the list of common burners (author, 2026-12-08); the fuel table is for fuel and stoves. -->
      <BurnerPick bind:attrs={attrs} purpose={fields.some((f) => f.key === 'btu_per_hour') ? 'heat' : 'light'} name={p.name} idPrefix="new-burner" />
    {:else if fields.some((f) => f.key === 'fuel_type')}
      {#if fields.some((f) => f.key === 'meals_per_canister')}<BurnerPick bind:attrs={attrs} purpose="cook" name={p.name} idPrefix="new-burner" />{/if}
      <StovePicker bind:attrs={attrs} idPrefix="new-stove" allowStove={fields.some((f) => f.key === 'meals_per_canister')} />
    {/if}
    {#if fields.some((f) => f.key === 'strength')}
      <!-- Walk-through F11 (author, 2026-12-08): without these Medicines can't count days. -->
      <fieldset class="sub" aria-describedby="new-med-h">
        <legend>The medicine</legend>
        <p class="hint" id="new-med-h">As printed on the label. Medicines counts the days left from these and the dose. The prescriber, pharmacy, prescription number and refills are asked once, on the Medicines screen.</p>
        <div class="row">
          <div class="field"><label for="new-med-strength">Strength</label><input id="new-med-strength" type="text" placeholder="500 mg" value={(attrs.strength as string) ?? ''} oninput={(e) => (attrs.strength = e.currentTarget.value)} /></div>
          <div class="field">
            <label for="new-med-count">How many in each {p.unit && !['each', ''].includes(p.unit) ? p.unit : 'bottle'}</label>
            <input id="new-med-count" type="number" min="0" step="1" value={(attrs.units_per_package as number) ?? ''} oninput={(e) => { const n = e.currentTarget.valueAsNumber; if (Number.isFinite(n) && n > 0) attrs.units_per_package = n; else delete attrs.units_per_package; }} />
          </div>
        </div>
      </fieldset>
    {/if}
    {#if fields.length}
      <TemplateFields fields={fields.filter((f) => f.key !== 'strength')} bind:values={attrs} idPrefix="tf" {estimates} />
    {/if}
    <PlanningFields bind:p idPrefix="new-plan" />
    <VendorCard bind:kind={vendorKind} bind:chosen={vendorStores} idPrefix="new-vendor" />

    {#if errors.length}<ul class="error-list" role="alert">{#each errors as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
    <div class="row">
      <button type="button" class="primary" disabled={busy} onclick={() => save(false)}>Save</button>
      <button type="button" disabled={busy} onclick={() => save(true)} aria-describedby="quick-h">Quick save</button>
      <button type="button" onclick={() => (mode = 'search')}>Back to search</button>
      <button type="button" onclick={oncancel}>Cancel</button>
    </div>
    <p class="hint" id="quick-h">Quick save keeps just the name, category, quantity and location, and marks the entry incomplete until you finish it.</p>
  {/if}
</section>

<style>
  .hits {
    list-style: none;
    padding: 0;
    margin: 0 0 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    max-width: 40rem;
  }
  .hits button {
    width: 100%;
    text-align: left;
    display: flex;
    justify-content: space-between;
    gap: 1rem;
  }
  .hit-name {
    font-weight: 700;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .gate {
    border: 2px solid var(--danger);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 1rem;
  }
  .gate.caution {
    border-color: var(--accent);
  }
  .gate h3 {
    margin: 0.2rem 0;
    font-weight: 700;
  }
  .catalog-note {
    margin-bottom: 1rem;
  }
  .review {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.3rem 1.5rem;
  }
  .review dd {
    margin: 0;
  }
  .place {
    display: block;
  }
  .error-list {
    list-style: none;
    padding: 0;
  }
</style>
