<!--
  One row of the stove and fuel table, every figure with who said it. Shown in Inventory › Fuel & Heating
  and in the stove and fuel choice on Create new entry and Edit details.
-->
<script lang="ts">
  import type { StoveRow, StoveSaid, StoveSource } from '../api';

  let { r, sources }: { r: StoveRow; sources: Record<string, StoveSource> } = $props();
  const src = (s: StoveSaid) => sources[s.source]?.publisher ?? s.source;
</script>

<dl class="facts">
  <dt>Stoves</dt><dd>{r.stoves}</dd>
  {#if r.energy.length}<dt>Energy in the fuel</dt>{#each r.energy as s, i (i)}<dd>{s.text} <cite>{src(s)}</cite></dd>{/each}{/if}
  {#if r.efficiency.length}<dt>Efficiency (share of the fuel's heat that reaches the pot)</dt>{#each r.efficiency as s, i (i)}<dd>{s.text} <cite>{src(s)}</cite></dd>{/each}{/if}
  {#if r.burner}<dt>Burner output</dt><dd>{r.burner.text} <cite>{src(r.burner)}</cite></dd>{/if}
  {#if r.fill}<dt>Burn time on one fill</dt><dd>{r.fill.text} <cite>{src(r.fill)}</cite></dd>{/if}
  {#if r.boil.length}<dt>Boil time and fuel per liter</dt>{#each r.boil as s, i (i)}<dd>{s.text} <cite>{src(s)}</cite></dd>{/each}{/if}
  {#if r.bulk}<dt>Bulk and ash</dt><dd>{r.bulk.text} <cite>{src(r.bulk)}</cite></dd>{/if}
  {#if r.cold}<dt>Cold weather and altitude</dt><dd>{r.cold.text} <cite>{src(r.cold)}</cite></dd>{/if}
  <dt>Indoor use and ventilation</dt><dd>{r.indoor.text} <cite>{src(r.indoor)}</cite></dd>
  {#if r.storage}<dt>Storage life</dt><dd>{r.storage.text} <cite>{src(r.storage)}</cite></dd>{/if}
  {#if r.hazards.length}<dt>Hazards</dt>{#each r.hazards as s, i (i)}<dd>{s.text} <cite>{src(s)}</cite></dd>{/each}{/if}
</dl>

<style>
  .facts {
    margin: 0.5rem 0 0.75rem 1rem;
  }
  .facts dt {
    font-weight: bold;
    margin-top: 0.4rem;
  }
  .facts dd {
    margin-left: 1rem;
  }
  cite {
    font-style: normal;
    font-size: 0.85em;
    opacity: 0.85;
  }
  cite::before {
    content: '(';
  }
  cite::after {
    content: ')';
  }
</style>
