<!--
  Needs repair, on an item's page (user decision 2026-11-20): what is set
  aside and why. Mark fixed returns it to ready and can, optionally, log what
  the repair used (parts, glue, fuel), taken from stock in the same step.
-->
<script lang="ts">
  import { api, errorText, type ProductRow, type Repair } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { fmt } from '../entry';
  import CostBox from './CostBox.svelte';
  import { fmtMoney, otherCurrency, toCents } from '../stores/money.svelte';

  let { repairs, onchanged }: { repairs: Repair[]; onchanged: () => void } = $props();

  const open = $derived(repairs.filter((r) => !r.fixedOn));
  const done = $derived(repairs.filter((r) => r.fixedOn));
  let fixing = $state<string | null>(null);
  let notes = $state('');
  let cost = $state('');
  let costCurrency = $state('');
  let used = $state<{ productId: string; quantity: number | null }[]>([]);
  let products = $state<ProductRow[]>([]);
  let err = $state('');

  async function startFix(r: Repair) {
    fixing = r.id;
    notes = '';
    cost = '';
    costCurrency = '';
    used = [];
    err = '';
    products = await api.products(null, null).catch(() => []);
    queueMicrotask(() => document.getElementById('fx-notes')?.focus());
  }
  async function fix(e: Event) {
    e.preventDefault();
    if (!fixing) return;
    try {
      await api.fixRepair(fixing, notes || null, used.filter((u) => u.productId && Number(u.quantity) > 0).map((u) => ({ productId: u.productId, quantity: Number(u.quantity) })), toCents(cost), toCents(cost) === null ? null : otherCurrency(costCurrency));
      announce('Marked fixed. It counts as ready again.');
      fixing = null;
      onchanged();
    } catch (e2) {
      err = errorText(e2);
    }
  }
</script>

{#if repairs.length}
  <section class="card" aria-labelledby="rp-h">
    <h3 id="rp-h">Repairs</h3>
    {#if open.length}
      <ul class="plain">
        {#each open as r (r.id)}
          <li>
            <strong>{fmt(r.quantity)} set aside</strong> since {r.sinceOn}{r.whatWrong ? `: ${r.whatWrong}` : ''}
            <button type="button" onclick={() => startFix(r)} aria-expanded={fixing === r.id}>Mark fixed</button>
            {#if fixing === r.id}
              <form class="sub" onsubmit={fix} aria-label="Mark fixed">
                <div class="field"><label for="fx-notes">What was done (optional)</label><input id="fx-notes" type="text" bind:value={notes} /></div>
                <fieldset>
                  <legend>Used to fix it (optional): taken from stock</legend>
                  {#each used as u, i (i)}
                    <div class="row line">
                      <div class="field">
                        <label for={`fx-p-${i}`}>Item</label>
                        <select id={`fx-p-${i}`} bind:value={u.productId}><option value="">Choose…</option>{#each products as p (p.id)}<option value={p.id}>{p.brand ? `${p.brand} ` : ''}{p.name}</option>{/each}</select>
                      </div>
                      <div class="field"><label for={`fx-q-${i}`}>How many</label><input id={`fx-q-${i}`} type="number" min="0" step="any" bind:value={u.quantity} /></div>
                      <button type="button" onclick={() => used.splice(i, 1)} aria-label={`Remove item ${i + 1}`}>Remove</button>
                    </div>
                  {/each}
                  <button type="button" onclick={() => used.push({ productId: '', quantity: 1 })}>Add something it used</button>
                </fieldset>
                <CostBox id="fx-cost" label="What it cost" hint="Parts bought, or a repairman's bill." bind:amount={cost} bind:currency={costCurrency} />
                {#if err}<p class="error" role="alert">{err}</p>{/if}
                <div class="row"><button type="submit" class="primary">Mark fixed</button><button type="button" onclick={() => (fixing = null)}>Cancel</button></div>
              </form>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if done.length}
      <p class="hint">Fixed before: {done.map((r) => `${fmt(r.quantity)} on ${r.fixedOn}${r.fixNotes ? ` (${r.fixNotes})` : ''}${r.costCents != null ? `, ${fmtMoney(r.costCents, r.currency)}` : ''}`).join('; ')}.</p>
    {/if}
  </section>
{/if}

<style>
  .plain {
    list-style: none;
    padding: 0;
  }
  .sub {
    margin: 0.5rem 0;
    padding: 0.5rem 1rem 1rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 0.9rem 0.7rem;
    margin: 0.5rem 0;
  }
  .line {
    align-items: flex-end;
    flex-wrap: wrap;
  }
</style>
