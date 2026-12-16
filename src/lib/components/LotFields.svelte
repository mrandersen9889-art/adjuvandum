<!--
  Quantity and lot details, then the split across locations
  (spec, Create New Entry steps 3 and 4: "8 to Pantry, 4 to Basement Shelf B").
  Cost is optional, folded away, in the household's currency (or another), stored in cents.
-->
<script lang="ts">
  import { api, errorText, type LocationRow } from '../api';
  import { announce } from '../stores/announce.svelte';
  import type { LotState } from '../entry';
  import CostBox from './CostBox.svelte';

  let {
    lot = $bindable(),
    locations,
    unit = 'each',
    idPrefix = 'lot',
    showDates = true,
  }: { lot: LotState; locations: LocationRow[]; unit?: string; idPrefix?: string; showDates?: boolean } = $props();

  const id = (k: string) => `${idPrefix}-${k}`;
  const total = $derived(Number(lot.quantity) || 0);
  const splitSum = $derived(lot.splits.reduce((s, x) => s + (Number(x.quantity) || 0), 0));
  const mismatch = $derived(lot.splits.length > 1 && Math.abs(splitSum - total) > 1e-9);

  // With one location, it always takes the whole quantity.
  $effect(() => {
    if (lot.splits.length === 1) lot.splits[0].quantity = lot.quantity;
  });

  // A place added here, without leaving the form (audit 2026-12-14: going to Locations lost what was typed).
  let added = $state<LocationRow[]>([]);
  const places = $derived([...locations, ...added.filter((a) => !locations.some((l) => l.id === a.id))]);
  let newPlace = $state({ open: false, name: '', parentId: '', err: '' });
  async function addPlace() {
    newPlace.err = '';
    const name = newPlace.name.trim();
    if (!name) return void (newPlace.err = 'Enter a name.');
    try {
      const parent = places.find((l) => l.id === newPlace.parentId);
      const kind = parent ? 'room' : 'place';
      const lid = await api.createLocation(parent?.id ?? null, name, kind);
      const row: LocationRow = { id: lid, parentId: parent?.id ?? null, name, kind, path: parent ? `${parent.path} › ${name}` : name, depth: parent ? parent.depth + 1 : 0, forHunker: parent ? parent.forHunker : true, forBugout: parent ? parent.forBugout : false };
      added = [...added, row];
      const empty = lot.splits.find((x) => !x.locationId);
      if (empty) empty.locationId = lid;
      announce(`Location added: ${row.path}`);
      newPlace = { open: false, name: '', parentId: '', err: '' };
    } catch (e) {
      newPlace.err = errorText(e);
    }
  }

  function addSplit() {
    // Going from one location to two: start the parts fresh rather than
    // leaving the whole quantity in the first one.
    if (lot.splits.length === 1) lot.splits[0].quantity = '';
    lot.splits.push({ locationId: '', quantity: '' });
  }
  function removeSplit(i: number) {
    lot.splits.splice(i, 1);
  }
</script>

<fieldset class="lot">
  <legend>Quantity{showDates ? ' and dates' : ''}</legend>
  <div class="grid">
    <div class="field">
      <label for={id('qty')}>Quantity ({unit})</label>
      <input id={id('qty')} type="number" min="0" step="any" required bind:value={lot.quantity} />
    </div>
    {#if showDates}
      <div class="field">
        <label for={id('acq')}>Date acquired</label>
        <input id={id('acq')} type="date" bind:value={lot.acquiredOn} />
      </div>
      <div class="field">
        <label for={id('exp')}>Expiration date</label>
        <input id={id('exp')} type="date" bind:value={lot.expiresOn} />
      </div>
      <div class="field">
        <label for={id('dtype')}>Date type</label>
        <select id={id('dtype')} bind:value={lot.dateType}>
          <option value="best_by">Best by (quality)</option>
          <option value="use_by">Use by (safety)</option>
          <option value="none">No date</option>
        </select>
      </div>
    {/if}
  </div>
  {#if showDates}
    <CostBox id={id('cost')} label="Total cost" bind:amount={lot.cost} bind:currency={() => lot.currency ?? '', (v) => (lot.currency = v)} />
  {/if}
</fieldset>

<fieldset class="lot">
  <legend>Where it is stored</legend>
  {#each lot.splits as s, i (i)}
    <div class="row split">
      <div class="field">
        <label for={id(`loc-${i}`)}>Location {lot.splits.length > 1 ? i + 1 : ''}</label>
        <select id={id(`loc-${i}`)} bind:value={s.locationId}>
          <option value="">No location set</option>
          {#each places as l (l.id)}<option value={l.id}>{l.path}</option>{/each}
        </select>
      </div>
      {#if lot.splits.length > 1}
        <div class="field qty">
          <label for={id(`sq-${i}`)}>Quantity here</label>
          <input id={id(`sq-${i}`)} type="number" min="0" step="any" bind:value={s.quantity} />
        </div>
        <button type="button" onclick={() => removeSplit(i)} aria-label={`Remove location ${i + 1}`}>Remove</button>
      {/if}
    </div>
  {/each}
  <button type="button" onclick={addSplit}>Split across another location</button>
  {#if mismatch}
    <p class="error" role="alert">The locations add up to {splitSum}, not {total}.</p>
  {/if}
  {#if places.length === 0}<p class="hint">No locations yet: add one here (for example Home, then Basement inside it). The whole tree is on Locations, under Inventory.</p>{/if}
  {#if newPlace.open || places.length === 0}
    <div class="row split" role="group" aria-label="Add a place">
      <label class="field"><span>New place</span><input bind:value={newPlace.name} placeholder="Basement" /></label>
      {#if places.length}
        <label class="field"><span>Inside</span><select bind:value={newPlace.parentId}><option value="">Nothing (a top-level place)</option>{#each places as l (l.id)}<option value={l.id}>{l.path}</option>{/each}</select></label>
      {/if}
      <button type="button" onclick={addPlace}>Add this place</button>
    </div>
    {#if newPlace.err}<p class="error" role="alert">{newPlace.err}</p>{/if}
  {:else}
    <button type="button" class="linkish" onclick={() => (newPlace.open = true)}>The place is not listed? Add it here</button>
  {/if}
</fieldset>

<style>
  .lot {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin: 0 0 1rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(12rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .split {
    align-items: flex-end;
  }
  .split .field {
    margin-bottom: 0.5rem;
  }
  .qty {
    max-width: 10rem;
  }
</style>
