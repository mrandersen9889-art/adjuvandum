<!--
  "Cost (optional)", folded away until wanted (author, 2026-11-30: money everywhere a cost arises,
  not cumbersome, nothing required). The amount is in the household's currency; "Paid in another
  currency?" lets one entry be in another (a purchase across a border).
-->
<script lang="ts">
  import { money, loadMoney, currencyWords } from '../stores/money.svelte';

  let {
    amount = $bindable(''),
    currency = $bindable(''),
    id,
    label = 'Cost',
    hint = '',
    open = false,
  }: { amount: string; currency: string; id: string; label?: string; hint?: string; open?: boolean } = $props();
  loadMoney();
  const code = $derived(currency || money.household);
</script>

<details class="cost" open={open || !!amount}>
  <summary>{label} (optional)</summary>
  <div class="row">
    <div class="field">
      <label for={`${id}-amt`}>{label} ({currencyWords(code)})</label>
      <input id={`${id}-amt`} type="number" min="0" step="0.01" bind:value={amount} />
    </div>
    <div class="field">
      <label for={`${id}-cur`}>Paid in</label>
      <select id={`${id}-cur`} bind:value={currency}>
        <option value="">{currencyWords(money.household)} (this household's)</option>
        {#each money.list.filter((c) => c.code !== money.household) as c (c.code)}<option value={c.code}>{c.name} ({c.code})</option>{/each}
      </select>
    </div>
  </div>
  {#if hint}<p class="hint">{hint}</p>{/if}
</details>

<style>
  .cost {
    margin: 0.4rem 0 0.8rem;
  }
  .cost summary {
    cursor: pointer;
  }
  .row {
    flex-wrap: wrap;
    align-items: flex-end;
  }
</style>
