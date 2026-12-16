<!--
  Pack a kit from a checklist (process map, flow E; user decisions 2026-11-20):
  every item in inventory with a box and how many; the running weight against
  the carrier's limit; one Save. The freshest stock is packed first; anything
  taken out goes back to where most of that item is kept.
-->
<script lang="ts">
  import { api, errorText, type Kit, type PackOption } from '../api';
  import { fmt } from '../entry';
  import { weightText } from '../units';
  import Cue from './Cue.svelte';

  let { kit, limitG, onclose }: { kit: Kit; limitG: number | null; onclose: (changed: boolean, message?: string) => void } = $props();

  let rows = $state<(PackOption & { checked: boolean; qty: number | null })[]>([]);
  let loaded = $state(false);
  let filter = $state('');
  let onlyKit = $state(false);
  let err = $state('');
  let busy = $state(false);

  // Loaded once when the checklist opens (the kit is re-created for each opening).
  // svelte-ignore state_referenced_locally
  api.packOptions(kit.id)
    .then((o) => {
      rows = o.map((x) => ({ ...x, checked: x.inKit > 0, qty: x.inKit > 0 ? x.inKit : null }));
      loaded = true;
      queueMicrotask(() => document.getElementById('pk-filter')?.focus());
    })
    .catch((e) => (err = errorText(e)));

  const shown = $derived(
    rows.filter((r) => (!onlyKit || r.checked) && (!filter.trim() || `${r.name} ${r.category}`.toLowerCase().includes(filter.trim().toLowerCase()))),
  );
  const qtyOf = (r: { checked: boolean; qty: number | null }) => (r.checked ? Number(r.qty ?? 0) : 0);
  /** The packed weight as ticked, before saving; items with no weight are counted separately. */
  const totalG = $derived(rows.reduce((s, r) => s + (r.unitWeightG ?? 0) * qtyOf(r), 0));
  const noWeight = $derived(rows.filter((r) => qtyOf(r) > 0 && r.unitWeightG == null).length);
  const over = $derived(limitG != null && totalG > limitG + 1e-6);

  function tick(r: (typeof rows)[number], on: boolean) {
    r.checked = on;
    if (on && (r.qty == null || r.qty === 0)) r.qty = 1;
  }

  async function save(e: Event) {
    e.preventDefault();
    err = '';
    for (const r of rows) {
      const q = qtyOf(r);
      if (!(q >= 0)) {
        err = `${r.name}: how many must be a number.`;
        return;
      }
      if (q > r.inKit + r.available + 1e-9) {
        err = `${r.name}: only ${fmt(r.inKit + r.available)} on hand outside other kits.`;
        return;
      }
    }
    const lines = rows.filter((r) => Math.abs(qtyOf(r) - r.inKit) > 1e-9).map((r) => ({ productId: r.productId, quantity: qtyOf(r) }));
    if (!lines.length) {
      onclose(false, 'No changes.');
      return;
    }
    busy = true;
    try {
      onclose(true, await api.packKit(kit.id, lines));
    } catch (e2) {
      err = errorText(e2);
    } finally {
      busy = false;
    }
  }
</script>

<form class="pack" onsubmit={save} aria-label={`Pack ${kit.name}`}>
  <h4>Pack {kit.name}</h4>
  <p class="hint">Tick what goes in and how many, then save once. The freshest stock is packed first; anything you take out goes back where most of it is kept.</p>
  <p class="total" role="status">
    Ticked: <strong>{weightText(totalG)}</strong>{noWeight ? ` (plus ${noWeight} item${noWeight === 1 ? '' : 's'} with no weight)` : ''}.
    {#if limitG != null}{kit.carrier}’s limit: {weightText(limitG)}. {#if over}<Cue status="out" label="OVER" />{:else}<Cue status="ok" />{/if}{:else}No carrier chosen.{/if}
  </p>
  <div class="row tight">
    <div class="field"><label for="pk-filter">Find an item</label><input id="pk-filter" type="search" bind:value={filter} /></div>
    <label class="check"><input type="checkbox" bind:checked={onlyKit} /> Show only what’s ticked</label>
  </div>
  {#if !loaded && !err}<p role="status">Loading…</p>{/if}
  {#if loaded}
    <div class="scroll">
      <table class="data">
        <caption class="sr-only">Items to pack in {kit.name}</caption>
        <thead><tr><th scope="col">Pack</th><th scope="col" class="num">How many</th><th scope="col" class="num">Available</th><th scope="col" class="num">Weight each</th></tr></thead>
        <tbody>
          {#each shown as r (r.productId)}
            <tr class:on={r.checked}>
              <td><label class="check"><input type="checkbox" checked={r.checked} onchange={(e) => tick(r, (e.currentTarget as HTMLInputElement).checked)} /> {r.name} <span class="hint">{r.category}</span></label></td>
              <td class="num"><input type="number" min="0" step="any" aria-label={`How many ${r.name}`} bind:value={r.qty} disabled={!r.checked} /> {r.unit}</td>
              <td class="num">{fmt(r.available + r.inKit)}</td>
              <td class="num">{r.unitWeightG == null ? 'no weight' : weightText(r.unitWeightG)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if shown.length === 0}<p class="hint">Nothing matches.</p>{/if}
    </div>
  {/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  <div class="row"><button type="submit" class="primary" disabled={busy || !loaded}>Save the kit</button><button type="button" onclick={() => onclose(false)}>Cancel</button></div>
</form>

<style>
  .pack {
    margin: 0.75rem 0;
    padding: 0.5rem 1rem 1rem;
    border: 2px solid var(--border);
    border-radius: 0.3rem;
  }
  .pack h4 {
    margin: 0.2rem 0;
  }
  .total {
    font-size: 1.05rem;
  }
  .tight {
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 0.5rem 1.25rem;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.25rem;
  }
  .scroll {
    max-height: 26rem;
    overflow-y: auto;
  }
  td input[type='number'] {
    width: 5rem;
  }
  tr.on td {
    background: var(--surface-2);
  }
</style>
