<!--
  Stove and fuel choice (author, 2026-12-07: "similar to the USDA directory on Inventory Create New Entry";
  "Both; stoves as products"). Shown for Utilities › Fuel and › Cooking products, on Create new entry and
  Edit details. Saved in the product's attributes:

    cooking_kind   "fuel" or "stove"
    stove_row      a row of data/reference/stove-fuels.json
    fuel_per_meal, fuel_per_meal_unit   a stove's fuel for one cooked meal (yours, or a sourced estimate)

  Choosing a row fills Fuel type and Burns fuel (still editable) and shows the row's sourced figures in a
  grey box marked "from the table". A stove product is also one of Our stoves (inventory::stoves::sync_product)
  and never counts as fuel.
-->
<script lang="ts">
  import { api, type StovesView } from '../api';
  import { announce } from '../stores/announce.svelte';
  import StoveFacts from './StoveFacts.svelte';
  import { btu, fmt, heatFor } from '../fuelMath';

  /** Common sizes, named by what is printed on them (author, 2026-12-07: "look at the size of the fuel source and its kind"). */
  const SIZES: Record<string, [string, number, string][]> = {
    Propane: [['1-lb cylinder (16.4 oz)', 16.4, 'oz'], ['20-lb tank', 20, 'lb'], ['30-lb tank', 30, 'lb'], ['40-lb tank', 40, 'lb'], ['100-lb tank', 100, 'lb']],
    Butane: [['8-oz canister', 8, 'oz']],
    'Isobutane blend': [['100 g canister', 100, 'g'], ['230 g canister', 230, 'g'], ['450 g canister', 450, 'g']],
    'White gas': [['1 quart', 32, 'fl oz'], ['1 gallon', 1, 'gal']],
    Kerosene: [['1 gallon', 1, 'gal'], ['2-gallon can', 2, 'gal'], ['5-gallon can', 5, 'gal']],
    Gasoline: [['1 gallon', 1, 'gal'], ['2-gallon can', 2, 'gal'], ['5-gallon can', 5, 'gal']],
    Diesel: [['1 gallon', 1, 'gal'], ['5-gallon can', 5, 'gal']],
    Alcohol: [['1 quart', 32, 'fl oz'], ['1 gallon', 1, 'gal']],
  };

  let {
    attrs = $bindable(),
    idPrefix = 'stove',
    allowStove = true,
  }: { attrs: Record<string, unknown>; idPrefix?: string; allowStove?: boolean } = $props();

  let v = $state<StovesView | null>(null);
  api.stovesView().then((x) => (v = x)).catch(() => (v = null));

  const GROUPS = [
    ['standard', 'Standard stoves and fuels'],
    ['lesser', 'Lesser-known'],
    ['homestead', 'Survivalist and homestead fuels'],
  ] as const;
  const n2 = (x: number) => (Math.round(x * 100) / 100).toString();

  const kind = $derived(allowStove && attrs.cooking_kind === 'stove' ? 'stove' : 'fuel');
  const row = $derived(v?.rows.find((r) => r.id === attrs.stove_row) ?? null);
  const units = $derived(row?.unitFamily === 'weight' ? (v?.weightUnits ?? []) : row?.unitFamily === 'volume' ? (v?.volumeUnits ?? []) : []);
  const src = (id: string) => v?.sources[id]?.publisher ?? id;

  function setKind(k: 'fuel' | 'stove') {
    attrs.cooking_kind = k;
    if (k === 'fuel') {
      delete attrs.fuel_per_meal;
      delete attrs.fuel_per_meal_unit;
    }
    announce(k === 'stove' ? 'This item is a stove.' : 'This item is fuel.');
  }

  function pick(id: string) {
    if (!id) return clear();
    const r = v?.rows.find((x) => x.id === id);
    if (!r) return;
    attrs.stove_row = r.id;
    if (!attrs.cooking_kind) attrs.cooking_kind = 'fuel';
    const filled: string[] = [];
    if (r.fuelType) {
      attrs.fuel_type = r.fuelType;
      attrs.burns_fuel = true;
      filled.push(`Fuel type ${r.fuelType}`, 'Burns fuel');
    }
    if (attrs.fuel_per_meal_unit && !units.includes(String(attrs.fuel_per_meal_unit))) delete attrs.fuel_per_meal_unit;
    announce(`${r.name} from the stove and fuel table.${filled.length ? ` Filled in: ${filled.join(', ')}.` : ''} Its sourced figures are shown below.`);
  }

  function clear() {
    for (const k of ['stove_row', 'cooking_kind', 'fuel_per_meal', 'fuel_per_meal_unit']) delete attrs[k];
  }

  // A stove's fuel for one meal: your own figure, or an estimate from the row's burn time or fuel per liter.
  let minutes = $state<number | null>(null);
  let liters = $state<number | null>(null);
  const byMinutes = $derived(row?.fill && minutes ? { amount: (row.fill.amount * minutes) / row.fill.minutes, unit: row.fill.unit } : null);
  const byLiters = $derived(row?.perLiter && liters ? { amount: row.perLiter.amount * liters, unit: row.perLiter.unit } : null);
  function useEstimate(e: { amount: number; unit: string }) {
    attrs.fuel_per_meal = Math.round(e.amount * 100) / 100;
    attrs.fuel_per_meal_unit = e.unit;
    announce(`Fuel one meal takes: ${attrs.fuel_per_meal} ${e.unit}.`);
  }
  $effect(() => {
    if (kind === 'stove' && row && units.length && !units.includes(String(attrs.fuel_per_meal_unit ?? ''))) {
      attrs.fuel_per_meal_unit = row.fill?.unit ?? row.perLiter?.unit ?? units[0];
    }
  });
</script>

<fieldset class="ref">
  <legend>Stove and fuel table (optional)</legend>
  {#if !v}
    <p class="hint">Loading the table…</p>
  {:else}
    {#if allowStove}
      <div class="row" role="radiogroup" aria-label="This item is">
        <label class="check"><input type="radio" name={`${idPrefix}-kind`} checked={kind === 'fuel'} onchange={() => setKind('fuel')} /> Fuel</label>
        <label class="check"><input type="radio" name={`${idPrefix}-kind`} checked={kind === 'stove'} onchange={() => setKind('stove')} /> A stove</label>
      </div>
    {/if}
    <div class="field">
      <label for={`${idPrefix}-row`}>{kind === 'stove' ? 'Stove kind' : 'Fuel'}</label>
      <select id={`${idPrefix}-row`} value={String(attrs.stove_row ?? '')} onchange={(e) => pick(e.currentTarget.value)} aria-describedby={`${idPrefix}-row-h`}>
        <option value="">None chosen</option>
        {#each GROUPS as [g, label] (g)}
          <optgroup {label}>{#each v.rows.filter((r) => r.group === g) as r (r.id)}<option value={r.id}>{r.name}{r.pack ? ` (pack: ${r.pack})` : ''}</option>{/each}</optgroup>
        {/each}
      </select>
      <span class="hint" id={`${idPrefix}-row-h`}>
        {#if kind === 'stove'}
          A stove saved here is also listed on Fuel & Heating › 2. Burners, and its fuel is counted by it. Fuel in each container and Meals per
          canister below are for fuel: leave them blank for a stove.
        {:else}
          Fills Fuel type and Burns fuel below (you can still change them) and shows what named sources say about this fuel.
          {#if !allowStove}To enter a stove instead, choose the subcategory Cooking above.{/if}
        {/if}
      </span>
    </div>

    {#if row && kind === 'fuel' && row.fuelType}
      {#if SIZES[row.fuelType]}
        <div class="row" role="group" aria-label="Its size, as printed on it">
          {#each SIZES[row.fuelType] as [label, amount, unit] (label)}
            <button type="button" aria-pressed={attrs.fuel_amount === amount && attrs.fuel_amount_unit === unit} onclick={() => { attrs.fuel_amount = amount; attrs.fuel_amount_unit = unit; announce(`Fuel in each container: ${amount} ${unit}.`); }}>{label}</button>
          {/each}
        </div>
      {/if}
      {#if typeof attrs.fuel_amount === 'number' && typeof attrs.fuel_amount_unit === 'string'}
        {@const b = btu(row, attrs.fuel_amount, attrs.fuel_amount_unit)}
        {@const h = heatFor(row, attrs.fuel_amount_unit)}
        <p class="hint">
          {#if b && h}Each container: {attrs.fuel_amount} {attrs.fuel_amount_unit}, about {fmt(b)} Btu ({h.text}, {src(h.source)}).{:else}Each container: {attrs.fuel_amount} {attrs.fuel_amount_unit}; no named source gives this fuel's energy in these units.{/if}
          Fuel & Heating shows the meals and hours it gives on your stoves, heaters and lights.
        </p>
      {/if}
    {/if}
    {#if row}
      {#if kind === 'stove'}
        {#if row.unitFamily}
          {@const est = v.mealEstimates[row.id] ?? null}
          {#if est}
            <div class="table-est" role="group" aria-label="Fuel one meal takes, worked out for you">
              <p><strong>Worked out for you: about {n2(est.amount)} {est.unit} a meal</strong> for the household's {v.people} {v.people === 1 ? 'person' : 'people'}. Nothing to enter: the app uses this until you give your own figure.</p>
              <details><summary>How it was worked out</summary><p class="hint">{est.how}</p></details>
            </div>
          {:else if v.people === 0}
            <p class="hint">Add the household's people under Household first: the fuel a meal takes is worked out from how many eat. Or enter your own figure.</p>
          {/if}
          <div class="row">
            <div class="field">
              <label for={`${idPrefix}-meal`}>{est ? 'Your own measure (optional)' : 'Fuel one meal takes'}</label>
              <input id={`${idPrefix}-meal`} type="number" min="0" step="any" value={attrs.fuel_per_meal ?? ''}
                oninput={(e) => (e.currentTarget.value ? (attrs.fuel_per_meal = Number(e.currentTarget.value)) : delete attrs.fuel_per_meal)}
                aria-describedby={`${idPrefix}-meal-h`} />
            </div>
            <div class="field">
              <label for={`${idPrefix}-unit`}>Measured in</label>
              <select id={`${idPrefix}-unit`} value={String(attrs.fuel_per_meal_unit ?? '')} onchange={(e) => (attrs.fuel_per_meal_unit = e.currentTarget.value)}>
                {#each units as u (u)}<option value={u}>{u}</option>{/each}
              </select>
            </div>
          </div>
          <p class="hint" id={`${idPrefix}-meal-h`}>The surest figure is your own: weigh the canister or measure the fuel before and after one ordinary meal.</p>
          {#if row.fill}
            <div class="row est">
              <div class="field">
                <label for={`${idPrefix}-min`}>Minutes on the flame for one meal</label>
                <input id={`${idPrefix}-min`} type="number" min="0" step="any" bind:value={minutes} />
              </div>
              {#if byMinutes}
                <p class="hint">{row.fill.text} ({src(row.fill.source)}): about {n2(byMinutes.amount)} {byMinutes.unit} a meal.</p>
                <button type="button" onclick={() => useEstimate(byMinutes!)}>Use this estimate</button>
              {/if}
            </div>
          {/if}
          {#if row.perLiter}
            <div class="row est">
              <div class="field">
                <label for={`${idPrefix}-l`}>Liters of water heated for one meal</label>
                <input id={`${idPrefix}-l`} type="number" min="0" step="any" bind:value={liters} />
              </div>
              {#if byLiters}
                <p class="hint">{row.perLiter.text} ({src(row.perLiter.source)}): about {n2(byLiters.amount)} {byLiters.unit} a meal.</p>
                <button type="button" onclick={() => useEstimate(byLiters!)}>Use this estimate</button>
              {/if}
            </div>
          {/if}
          {#if !row.fill && !row.perLiter}<p class="hint">No named source gives a burn rate for this stove: measure one meal's fuel yourself.</p>{/if}
        {:else}
          <p class="hint">{row.name} burns no fuel, so it adds no cooking-fuel days; it saves the fuel of your other stoves.</p>
        {/if}
      {/if}
      <div class="table-est" role="group" aria-label={`${row.name}: from the table, sourced estimates`}>
        <p class="hint"><strong>From the table (estimates):</strong> what named sources say. Your own figures, typed in the fields, always win.</p>
        <StoveFacts r={row} sources={v.sources} />
      </div>
      <button type="button" onclick={clear}>Remove the table choice</button>
    {/if}
  {/if}
</fieldset>

<style>
  .ref {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin: 0 0 1rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .est {
    align-items: flex-end;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  /* Sourced figures: the same grey fill as USDA estimates (author, 2026-12-05), and the words say "estimates". */
  .table-est {
    background: var(--estimate-fill);
    --danger: var(--danger-on-estimate);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem;
    margin: 0.5rem 0;
    max-width: 52rem;
  }
</style>
