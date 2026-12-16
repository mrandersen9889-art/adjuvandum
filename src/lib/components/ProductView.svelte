<!--
  One product: what is on hand and where, the flow numbers (burn rate, lead
  time, reorder point, days of coverage), robustness cues, taking stock away
  (with a reason, oldest lot first), adding stock, editing, and links.
-->
<script lang="ts">
  import { api, errorText, eventStamp, today, type ProductBugout, type Category, type FieldDef, type LocationRow, type Nutrition, type ProductDetail, type ProductFocus, type ProductInput, type Wear } from '../api';
  import { fmt, usdaEstimates, plural, containerWord } from '../entry';
  import ReferenceFood from './ReferenceFood.svelte';
  import StovePicker from './StovePicker.svelte';
  import BurnerPick from './BurnerPick.svelte';
  import { announce } from '../stores/announce.svelte';
  import TemplateFields from './TemplateFields.svelte';
  import PlanningFields from './PlanningFields.svelte';
  import PlanningCard from './PlanningCard.svelte';
  import LinksPanel from './LinksPanel.svelte';
  import BugoutCard from './BugoutCard.svelte';
  import StockDialog from './StockDialog.svelte';
  import RepairsCard from './RepairsCard.svelte';
  import VendorCard from './VendorCard.svelte';
  import LongevityCard from './LongevityCard.svelte';
  import OnLoanCard from './OnLoanCard.svelte';
  import KeepKindCard from './KeepKindCard.svelte';
  import Cue from './Cue.svelte';
  import { weightText } from '../units';

  let {
    productId,
    categories,
    locations,
    onback,
    onchanged,
    focus = null,
  }: { productId: string; categories: Category[]; locations: LocationRow[]; onback: () => void; onchanged: () => void; focus?: ProductFocus | null } = $props();

  /** The dashboard's focus applies on arrival only, not after each reload. */
  let loads = $state(0);

  let d = $state<ProductDetail | null>(null);
  let loadError = $state('');
  let panel = $state<'none' | 'edit'>('none');
  /** The Take or Add window (process map, flows B and C). */
  let stock = $state<'take' | 'add' | null>(null);
  /** What the last Take or Add did, and which shelf it came from. */
  let stockMsg = $state('');

  let nutrition = $state<Nutrition | null>(null);
  /** Hours and uses logged by tasks (Phase 3), toward wear and maintenance. */
  let wear = $state<Wear | null>(null);
  /** Weight, kits and the grab mark, for At a glance. */
  let bo = $state<ProductBugout | null>(null);
  /** The Planning and Weight sections inside the one Edit form; it saves them together. */
  let planRef = $state<{ changes: () => any } | null>(null);
  /** What is typed in the Planning card now, for the "When to buy more" sentence. */
  let planLive = $state<{ perWeek: number | null; perPack: number | null; critical: boolean; hold: number | null; container: string } | null>(null);
  let boRef = $state<{ commit: () => Promise<void> } | null>(null);
  async function load() {
    try {
      d = await api.productDetail(productId);
      wear = await api.productWear(productId).catch(() => null);
      bo = await api.productBugout(productId).catch(() => null);
      loads++;
      nutrition = d.fields.some((f) => f.key === 'calories') ? await api.productNutrition(productId).catch(() => null) : null;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();
  // A dashboard action ("Set use for …") opens the item with Edit open at that field.
  let focusUsed = false;
  $effect(() => {
    if (focus && !focusUsed && loads === 1 && d && panel !== 'edit') {
      focusUsed = true;
      startEdit();
    }
  });

  const title = $derived(d ? (d.brand ? `${d.brand} ${d.name}` : d.name) : 'Product');
  /** Lots with anything left; used-up lots stay in the history, out of view. */
  const current = $derived((d?.lots ?? []).filter((l) => l.onHand > 1e-9));
  /** One line per location with its total. */
  const byPlace = $derived.by(() => {
    const m = new Map<string, number>();
    for (const l of current) m.set(l.location ?? 'No location set', (m.get(l.location ?? 'No location set') ?? 0) + l.onHand);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  });

  /** Inner units (pills in a bottle), if the item has them, and the container word, plural ("bottles"). */
  const innerName = $derived(d?.flow.unitsPerPackage ? (d.flow.unitName ?? 'unit') : null);
  const containers = $derived(plural(containerWord(d?.unit)));
  /** What use per week is counted in, for display. */
  const rateIn = $derived(innerName ? ` ${plural(innerName)}` : ` ${containers}`);

  // ----- move or correct a lot -----
  let changing = $state<string | null>(null);
  let mvTo = $state('');
  let mvQty = $state('');
  let ltAcq = $state('');
  let ltExp = $state('');
  let ltType = $state('best_by');
  let lotErr = $state('');
  function startChange(id: string) {
    const l = d?.lots.find((x) => x.id === id);
    if (!l) return;
    changing = id;
    mvTo = '';
    mvQty = String(l.onHand);
    ltAcq = l.acquiredOn;
    ltExp = l.expiresOn ?? '';
    ltType = l.dateType === 'none' ? 'best_by' : l.dateType;
    lotErr = '';
    queueMicrotask(() => document.getElementById('mv-to')?.focus());
  }
  async function moveLot(e: SubmitEvent) {
    e.preventDefault();
    if (!changing) return;
    const l = d?.lots.find((x) => x.id === changing);
    lotErr = '';
    try {
      const q = Number(mvQty);
      await api.moveLot(changing, mvTo || null, l && Math.abs(q - l.onHand) < 1e-9 ? null : q);
      const to = locations.find((x) => x.id === mvTo)?.path ?? 'no location';
      announce(`Moved ${mvQty} to ${to}.`);
      changing = null;
      await load();
      onchanged();
    } catch (err) {
      lotErr = errorText(err);
    }
  }
  async function saveDates() {
    if (!changing) return;
    lotErr = '';
    try {
      await api.updateLotDates(changing, ltAcq, ltExp || null, ltExp ? ltType : 'none');
      announce('Lot dates saved.');
      changing = null;
      await load();
      onchanged();
    } catch (err) {
      lotErr = errorText(err);
    }
  }

  // ----- edit (also how a Quick save is finished) -----
  let edit = $state<ProductInput | null>(null);
  let editAttrs = $state<Record<string, unknown>>({});
  let editFields = $state<FieldDef[]>([]);
  let editErr = $state('');
  function startEdit() {
    if (!d) return;
    edit = {
      catalogItemId: d.catalogItemId, name: d.name, brand: d.brand, categoryId: d.categoryId, subcategoryId: d.subcategoryId, unit: d.unit,
      condition: d.condition, notes: d.notes, minOnHand: d.minOnHand, burnRateEstimate: d.burnRateEstimate, leadTimeDays: d.leadTimeDays,
      renewable: d.renewable, critical: d.critical, redundancyTarget: d.redundancyTarget, safetyStock: d.safetyStock, usesCount: d.usesCount,
      planTag: d.planTag, heldFor: d.heldFor, incomplete: d.incomplete,
    };
    editAttrs = { ...d.attributes };
    editFields = d.fields;
    panel = 'edit';
    // The panel opens at the top of the page; take the reader there (unless a field is asked for).
    if (!focus || loads > 1) queueMicrotask(() => document.getElementById('edit-h')?.focus());
  }
  $effect(() => {
    if (panel !== 'edit' || !edit?.categoryId) return;
    api.templateFields(edit.categoryId, edit.subcategoryId ?? null).then((f) => (editFields = f)).catch(() => {});
  });
  async function saveEdit(finish: boolean) {
    if (!edit) return;
    editErr = '';
    const plan = planRef?.changes();
    if (plan && 'error' in plan) {
      editErr = plan.error;
      return;
    }
    try {
      const attrs = $state.snapshot(editAttrs) as Record<string, unknown>;
      await api.updateProduct(productId, {
        ...edit,
        ...(plan ? plan.fields : {}),
        attributes: plan ? plan.attrs(attrs) : attrs,
        incomplete: finish ? false : (edit.incomplete ?? false),
      });
      await boRef?.commit();
      announce(finish ? 'Entry finished and saved.' : 'Changes saved.');
      panel = 'none';
      await load();
      onchanged();
    } catch (err) {
      editErr = errorText(err);
    }
  }
  let editEstimates = $state<Record<string, number>>({});
  let estimateErr = $state('');
  $effect(() => {
    if (panel !== 'edit') return;
    void editAttrs.reference_fdc_id;
    void editAttrs.serving_size_g;
    usdaEstimates($state.snapshot(editAttrs)).then((e) => {
      editEstimates = e.values;
      estimateErr = e.error;
    });
  });
  const editCategory = $derived(categories.find((c) => c.id === edit?.categoryId));
</script>

<div class="row head">
  <button type="button" onclick={onback}>← Back to inventory</button>
</div>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if d}
  <h2 id="product-h">{title}</h2>
  <p class="hint">{d.category}{d.subcategory ? ` › ${d.subcategory}` : ''}</p>
  {#if stockMsg}<p class="success" role="status">{stockMsg}</p>{/if}
  {#if d.needsRepair}<p><Cue status="low" label="NEEDS REPAIR" /> {fmt(d.needsRepair)} set aside: owned, not counted as ready.</p>{/if}

  {#if panel === 'edit' && edit}
    <section class="card" aria-labelledby="edit-h">
      <h3 id="edit-h" tabindex="-1">{d.incomplete ? 'Finish entry' : 'Edit details'}</h3>
      <div class="grid">
        <div class="field"><label for="ed-name">Name</label><input id="ed-name" type="text" bind:value={edit.name} /></div>
        <div class="field"><label for="ed-brand">Brand</label><input id="ed-brand" type="text" bind:value={edit.brand} /></div>
        <div class="field">
          <label for="ed-cat">Category</label>
          <select id="ed-cat" bind:value={edit.categoryId} onchange={() => edit && (edit.subcategoryId = null)}>
            {#each categories as c (c.id)}<option value={c.id}>{c.code}. {c.name}</option>{/each}
          </select>
        </div>
        <div class="field">
          <label for="ed-sub">Subcategory</label>
          <select id="ed-sub" value={edit.subcategoryId ?? ''} onchange={(e) => edit && (edit.subcategoryId = e.currentTarget.value || null)}>
            <option value="">None</option>
            {#each editCategory?.subcategories ?? [] as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
        </div>
        <div class="field"><label for="ed-unit">Unit</label><input id="ed-unit" type="text" bind:value={edit.unit} /></div>
      </div>
      <PlanningCard bind:this={planRef} bind:live={planLive} {d} embedded focus={loads === 1 ? focus : null} />
      <PlanningFields bind:p={edit} idPrefix="ed-plan" core={false} live={planLive} measured={d.flow.burnRateActual} />
      <BugoutCard bind:this={boRef} {productId} unit={d.unit ?? 'each'} />
      {#if editFields.some((f) => f.key === 'serving_size_g')}
        <ReferenceFood bind:attrs={editAttrs} idPrefix="ed-ref" />
        {#if estimateErr}<p class="error" role="alert">{estimateErr}</p>{/if}
      {/if}
      {#if editFields.some((f) => f.key === 'fuel_type') && editFields.some((f) => f.key === 'hours_per_day')}
        <!-- A heater or a light: picked from the list of common burners (author, 2026-12-08); the fuel table is for fuel and stoves. -->
        <BurnerPick bind:attrs={editAttrs} purpose={editFields.some((f) => f.key === 'btu_per_hour') ? 'heat' : 'light'} name={edit?.name ?? ''} idPrefix="ed-burner" />
      {:else if editFields.some((f) => f.key === 'fuel_type')}
        {#if editFields.some((f) => f.key === 'meals_per_canister')}<BurnerPick bind:attrs={editAttrs} purpose="cook" name={edit?.name ?? ''} idPrefix="ed-burner" />{/if}
        <StovePicker bind:attrs={editAttrs} idPrefix="ed-stove" allowStove={editFields.some((f) => f.key === 'meals_per_canister')} />
      {/if}
      <TemplateFields fields={editFields} bind:values={editAttrs} idPrefix="ed" estimates={editEstimates} />
      <div class="field"><label for="ed-notes">Notes</label><textarea id="ed-notes" rows="3" value={edit.notes ?? ''} oninput={(e) => edit && (edit.notes = e.currentTarget.value || null)}></textarea></div>
      {#if editErr}<p class="error" role="alert">{editErr}</p>{/if}
      <div class="row">
        {#if d.incomplete}
          <button type="button" class="primary" onclick={() => saveEdit(true)}>Save as finished</button>
          <button type="button" onclick={() => saveEdit(false)}>Save, still incomplete</button>
        {:else}
          <button type="button" class="primary" onclick={() => saveEdit(false)}>Save changes</button>
        {/if}
        <button type="button" onclick={() => (panel = 'none')}>Cancel</button>
      </div>
    </section>
  {/if}

  <p class="cues">
    {#if d.incomplete}<span class="cue warn">Incomplete: finish this entry</span>{/if}
    {#if d.flow.belowReorderPoint}<span class="cue warn">Below reorder point</span>{/if}
    {#if d.flow.hasSpare === false}<span class="cue warn">No spare (two is one, one is none)</span>{/if}
    {#if d.dispersal.atRisk}<span class="cue warn">All in one place</span>{/if}
    {#if d.critical && d.flow.hasSpare && !d.dispersal.atRisk}<span class="cue good">Spare held in separate places</span>{/if}
    {#if d.heldFor !== 'household'}<span class="cue info">{d.heldFor === 'lendable' ? 'Lendable' : 'Giving reserve'}</span>{/if}
  </p>


  <section class="card" aria-labelledby="flow-h">
    <h3 id="flow-h">At a glance</h3>
    <div class="row actions">
      <button type="button" class="primary" onclick={() => (stock = 'take')} disabled={d.flow.onHand <= 0}>Take</button>
      <button type="button" onclick={() => (stock = 'add')}>Add</button>
      <button type="button" onclick={() => (panel === 'edit' ? (panel = 'none') : startEdit())} aria-expanded={panel === 'edit'}>{d.incomplete ? 'Finish entry' : 'Edit details'}</button>
    </div>
    <dl class="flow">
      <dt>On hand</dt><dd>{fmt(d.flow.onHand, 2)} {containers}{#if d.flow.onHandUnits !== null}{' '}({fmt(d.flow.onHandUnits)} {plural(innerName ?? 'unit')}){/if}</dd>
      <dt>Critical</dt><dd>{d.critical ? 'Yes' : 'No'}</dd>
      <dt>Use per week</dt>
      <dd>
        {#if d.flow.burnRateScheduled != null && (d.flow.burnRateActual == null || d.flow.burnRateScheduled >= d.flow.burnRateActual)}{fmt(d.flow.burnRateScheduled, 2)}{rateIn} (from the doses in Medicines){:else if d.flow.burnRateActual !== null}{fmt(d.flow.burnRateActual, 2)}{rateIn} (measured){:else if d.flow.burnRateEstimate !== null}{fmt(d.flow.burnRateEstimate, 2)}{rateIn} (estimate; measured after 2 weeks of use){:else}Not set: <strong>Edit details</strong>{/if}
      </dd>
      <dt>Days of coverage</dt><dd>{d.flow.daysOfCoverage === null ? '—' : `${fmt(d.flow.daysOfCoverage, 0)} days`}</dd>
      <dt>Lead time</dt><dd>{d.flow.leadTimeDays === null ? 'Not set' : `${fmt(d.flow.leadTimeDays)} days`}</dd>
      <dt>Reorder point</dt><dd>{fmt(d.flow.reorderPoint, 2)} {containers}{d.flow.safetyStock ? ` (includes safety stock ${fmt(d.flow.safetyStock)})` : ''}</dd>
      {#if d.flow.redundancyTarget !== null}<dt>Units to hold</dt><dd>{d.flow.redundancyTarget}</dd>{/if}
      {#if wear && (wear.hours > 0 || wear.uses > 0)}
        <dt>Wear logged</dt>
        <dd>{[wear.hours > 0 ? `${fmt(wear.hours, 1)} hours` : '', wear.uses > 0 ? `${fmt(wear.uses)} uses` : ''].filter(Boolean).join(', ')}{wear.lastOn ? `, last ${wear.lastOn}` : ''}</dd>
      {/if}
      <dt>Places</dt><dd>{byPlace.length ? byPlace.map(([pl, q]) => `${pl} (${fmt(q)})`).join('; ') : '—'}</dd>
      <dt>Weight</dt>
      <dd>{#if bo?.unitWeightG != null}{weightText(bo.unitWeightG)} each{bo.fromLabel ? ' (from the label)' : ''}; {weightText(bo.unitWeightG * d.flow.onHand)} in all{:else}Not set: <strong>Edit details</strong>{/if}</dd>
      {#if bo && (bo.packed.length || bo.grab.grab)}
        <dt>Bug-out</dt>
        <dd>{[...bo.packed.map(([k, q]) => `${fmt(q)} in ${k}`), bo.grab.grab ? 'grab when leaving' : ''].filter(Boolean).join('; ')}</dd>
      {/if}
    </dl>
  </section>

  {#if nutrition}
    {@const order = (k: string) => { const i = d!.fields.findIndex((f) => f.key === k); return i < 0 ? 1e9 : i; }}
    {@const shown = nutrition.perServing.filter((v) => v.amount !== null).sort((a, b) => order(a.key) - order(b.key))}
    {@const unknown = nutrition.perServing.filter((v) => v.amount === null)}
    {@const label = (k: string) => d!.fields.find((f) => f.key === k)}
    <details class="card fold">
      <summary><span id="nut-h">Nutrition per serving{nutrition.servingSizeG ? ` (${fmt(nutrition.servingSizeG)} g)` : ''}</span></summary>
      {#if nutrition.reference}<p class="hint">USDA reference food: {nutrition.reference}</p>{/if}
      {#if shown.length}
        <table class="data nut">
          <caption class="sr-only">Nutrition per serving, with where each value comes from</caption>
          <thead><tr><th scope="col">Nutrient</th><th scope="col" class="num">Amount</th><th scope="col">From</th></tr></thead>
          <tbody>
            {#each shown as v (v.key)}
              <tr>
                <th scope="row">{label(v.key)?.label ?? v.key}</th>
                <td class="num">{fmt(v.amount, v.amount! < 10 ? 2 : 0)} {label(v.key)?.unit ?? ''}</td>
                <td>{#if v.from === 'label'}<span class="cue good">Label</span>{:else}<span class="cue info">USDA estimate</span>{/if}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if unknown.length}<p class="hint">Unknown: {unknown.map((v) => label(v.key)?.label ?? v.key).join(', ')}.</p>{/if}
      {#if nutrition.note}<p class="hint">{nutrition.note} Use <strong>Edit details</strong>.</p>{/if}
    </details>
  {/if}


  <details class="card fold" open={changing !== null}>
    <summary><span id="lots-h">Where it is: lots, moves and dates</span></summary>
    {#if current.length === 0}
      <p class="hint">None on hand.</p>
    {:else}
      <table class="data by-place">
        <caption class="sr-only">On hand by location</caption>
        <thead><tr><th scope="col">Location</th><th scope="col" class="num">On hand, by container ({containers})</th></tr></thead>
        <tbody>
          {#each byPlace as [place, qty] (place)}
            <tr><th scope="row">{place}</th><td class="num">{fmt(qty)}</td></tr>
          {/each}
        </tbody>
        <tfoot><tr><th scope="row">Total</th><td class="num">{fmt(d.flow.onHand)}</td></tr></tfoot>
      </table>

      <h4>Lots, oldest first</h4>
      <p class="hint">A lot is one purchase at one place. Stock moved to a place that already holds the same purchase joins that lot.</p>
      <table class="data">
        <caption class="sr-only">Lots of {title}, oldest first</caption>
        <thead><tr><th scope="col">Location</th><th scope="col" class="num">On hand</th><th scope="col">Acquired</th><th scope="col">Expires</th><th scope="col"><span class="sr-only">Change</span></th></tr></thead>
        <tbody>
          {#each current as l (l.id)}
            <tr>
              <td>{l.location ?? 'No location set'}</td>
              <td class="num">{fmt(l.onHand)}</td>
              <td>{eventStamp(l.acquiredOn, l.recordedAt)}</td>
              <td>{l.expiresOn ? `${l.expiresOn} (${l.dateType === 'use_by' ? 'use by' : 'best by'})` : '—'}</td>
              <td>
                {#if l.onHand > 0}
                  <button type="button" onclick={() => startChange(l.id)} aria-expanded={changing === l.id}
                    aria-label={`Move or edit the lot at ${l.location ?? 'no location'}, ${fmt(l.onHand)} on hand`}>Move or edit</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if changing}
      {@const cl = d.lots.find((x) => x.id === changing)}
      <div class="change" role="group" aria-labelledby="chg-h">
        <h4 id="chg-h">Lot at {cl?.location ?? 'no location'} ({fmt(cl?.onHand)} on hand)</h4>
        <form class="row" onsubmit={moveLot} aria-label="Move this lot">
          <div class="field">
            <label for="mv-to">Move to</label>
            <select id="mv-to" bind:value={mvTo}>
              <option value="">No location set</option>
              {#each locations as loc (loc.id)}<option value={loc.id}>{loc.path}</option>{/each}
            </select>
          </div>
          <div class="field">
            <label for="mv-qty">How many</label>
            <input id="mv-qty" type="number" min="0" step="any" bind:value={mvQty} aria-describedby="mv-qty-h" />
            <span class="hint" id="mv-qty-h">Fewer than all splits the lot; dates travel with them.</span>
          </div>
          <button type="submit" class="primary">Move</button>
        </form>
        <div class="row">
          <div class="field"><label for="lt-acq">Date acquired</label><input id="lt-acq" type="date" bind:value={ltAcq} /></div>
          <div class="field"><label for="lt-exp">Expiration date</label><input id="lt-exp" type="date" bind:value={ltExp} /></div>
          <div class="field">
            <label for="lt-type">Date type</label>
            <select id="lt-type" bind:value={ltType}>
              <option value="best_by">Best by (quality)</option>
              <option value="use_by">Use by (safety)</option>
            </select>
          </div>
          <button type="button" onclick={saveDates}>Save dates</button>
        </div>
        {#if lotErr}<p class="error" role="alert">{lotErr}</p>{/if}
        <button type="button" onclick={() => (changing = null)}>Close</button>
      </div>
    {/if}

  </details>

  <RepairsCard repairs={d.repairs ?? []} onchanged={async () => { await load(); onchanged(); }} />

  <VendorCard productId={d.id} />
  <OnLoanCard productId={d.id} />
  <!-- Non-perishables only: no dated lot, and not food, water or medicine (codes 1 and 2). -->
  {#if ![1, 2].includes(categories.find((c) => c.id === d!.categoryId)?.code ?? 0) && !d.lots.some((l) => l.onHand > 0 && l.expiresOn)}
    <KeepKindCard productId={d.id} bind:kind={d.keepKind} {onchanged} />
  {/if}
  <LongevityCard productId={d.id} />

  <LinksPanel entityType="product" entityId={d.id} bind:links={d.links} />

  {#if stock}
    <StockDialog {productId} mode={stock} {categories} {locations} onclose={async (changed, m) => { stock = null; stockMsg = m ?? ''; if (changed) { await load(); onchanged(); } }} />
  {/if}
{:else}
  <p role="status">Loading…</p>
{/if}

<style>
  .fold > summary {
    cursor: pointer;
    font-weight: 700;
    font-size: 1.05rem;
    padding: 0.2rem 0;
  }
  .fold[open] > summary {
    margin-bottom: 0.5rem;
  }
  .head {
    margin-bottom: 0.5rem;
  }
  .cues {
    min-height: 1.5rem;
  }
  .flow {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.3rem 1.5rem;
    margin: 0;
  }
  .flow dt {
    font-weight: 700;
  }
  .flow dd {
    margin: 0;
  }
  .actions {
    margin-top: 1rem;
  }
  .nut {
    max-width: 36rem;
  }
  .by-place {
    max-width: 28rem;
    margin-bottom: 1rem;
  }
  .by-place tfoot th,
  .by-place tfoot td {
    font-weight: 700;
    border-bottom: none;
  }
  .change {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin-top: 1rem;
  }
  .change .row {
    align-items: flex-end;
  }
  .change h4 {
    margin: 0.3rem 0 0.6rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  textarea {
    width: 100%;
    max-width: 40rem;
  }
</style>
