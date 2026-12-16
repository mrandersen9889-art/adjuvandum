<!--
  Fuel & Heating (author, 2026-12-10: "its own sub-menu option under Inventory like Shopping Trip and Kits are, and
  let everything be in there"). Three tabs, like Village and Barter, after the author's slide "Fuel and Burner
  Format" (2026-12-13): 1. Fuel → 2. Burners → 3. Stock and Use. The page itself is StovesPage.
-->
<script lang="ts">
  import { tick } from 'svelte';
  import StovesPage, { type FuelTab } from '../components/StovesPage.svelte';
  import { pending } from '../stores/nav.svelte';

  const TABS: [FuelTab, string][] = [
    ['fuel', '1. Fuel'],
    ['burners', '2. Burners'],
    ['use', '3. Stock and Use'],
  ];
  let tab = $state<FuelTab>('fuel');

  async function show(t: FuelTab, focusId?: string) {
    tab = t;
    await tick();
    setTimeout(() => {
      const el = document.getElementById(focusId ?? { fuel: 'st-fuel-h', burners: 'st-ours-h', use: 'st-use-h' }[t]);
      el?.scrollIntoView({ block: 'start' });
      (el as HTMLElement | null)?.focus?.();
    }, 0);
  }

  // Opened from elsewhere (openStoves): the burner form on 2. Burners, or what it adds up to on 3. Stock and Use.
  $effect(() => {
    const at = pending.stoves;
    if (!at) return;
    pending.stoves = null;
    if (at === 'add') show('burners', 'st-add-h');
    else show('use', 'st-answer-h');
  });
</script>

<h1 id="screen-title" tabindex="-1">Fuel & Heating</h1>
<p class="hint lead">
  Everything that burns fuel for heat: cooking, heating, light and engines. Gather your fuel (1) and what burns it (2), then combine them (3): the app checks each
  combination is safe and works out how long your fuel lasts.
</p>
<div class="tabs ftabs" role="group" aria-label="Fuel & Heating steps">
  {#each TABS as [t, label], i (t)}
    {#if i}<span class="arrow" aria-hidden="true">→</span>{/if}
    <button type="button" aria-pressed={tab === t} onclick={() => show(t)}>{label}</button>
  {/each}
</div>
<StovesPage onchanged={() => {}} {tab} ontab={(t, f) => show(t, f)} />

<style>
  .ftabs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem;
    margin: 0 0 1rem;
  }
  .ftabs button[aria-pressed='true'] {
    font-weight: 700;
    border-bottom: 3px solid currentColor;
  }
  .arrow {
    font-weight: 700;
  }
</style>
