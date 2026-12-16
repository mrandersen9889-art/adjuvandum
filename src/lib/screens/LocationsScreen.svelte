<!--
  Locations, its own screen under Inventory (author, 2026-12-14: "set up 'Locations' as a sub-menu item (with an icon
  of its own) under Inventory ... a location details its function (whether hunkering down or bugging out)").
  The tree and the ticks are the Locations component; this page says how stock moves between places.
-->
<script lang="ts">
  import { api, type LocationRow } from '../api';
  import { go } from '../stores/nav.svelte';
  import Locations from '../components/Locations.svelte';

  let locations = $state<LocationRow[]>([]);
  async function load() {
    try {
      locations = await api.locations();
    } catch {
      locations = [];
    }
  }
  load();
  const hunker = $derived(locations.filter((l) => l.forHunker).length);
  const bugout = $derived(locations.filter((l) => l.forBugout).length);
</script>

<h1 id="screen-title" tabindex="-1">Locations</h1>
<p class="hint">
  Every place things are kept, and what each one is for: <strong>hunkering down</strong> (the stock you stay home on, counted in
  <button type="button" class="linkish" onclick={() => go('inventory')}>Inventory ›</button>) or <strong>bugging out</strong> (packed to leave with, in
  <button type="button" class="linkish" onclick={() => go('kits')}>Kits ›</button>), or both.
</p>
{#if locations.length}
  <p class="hint">{locations.length} places: {hunker} for hunkering down, {bugout} for bugging out.</p>
{/if}

<Locations {locations} onchanged={load} />

<section class="card" aria-labelledby="loc-move-h">
  <h2 id="loc-move-h">Moving goods from one place to another</h2>
  <ul>
    <li><strong>Into a kit for leaving:</strong> Kits › a kit › <strong>Pack</strong>. Ticked items move from where they are kept into the kit; taking one out puts it back.</li>
    <li><strong>One lot to another place:</strong> Inventory › a product › its lot › <strong>Move</strong>, all of it or part.</li>
    <li><strong>Found it somewhere else:</strong> Inventory › <strong>Take</strong> › From which place › <strong>Moved?</strong> puts the record right first.</li>
  </ul>
  <div class="row">
    <button type="button" onclick={() => go('kits')}>Open Kits ›</button>
    <button type="button" onclick={() => go('inventory')}>Open Inventory ›</button>
  </div>
</section>
