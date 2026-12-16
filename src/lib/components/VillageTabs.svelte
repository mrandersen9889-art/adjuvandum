<!--
  The tabs of Village and Barter (audit P1, author 2026-12-11): the Village, the Fellowship and How the Village
  works, one sidebar entry. Buttons marked pressed, so Narrator reads which tab is open.
-->
<script lang="ts">
  import { VILLAGE_TABS, go, nav } from '../stores/nav.svelte';
</script>

<div class="tabs vtabs" role="group" aria-label="Village and Barter">
  {#each VILLAGE_TABS as t (t.id)}
    <button type="button" aria-pressed={nav.current === t.id} onclick={() => nav.current !== t.id && go(t.id)}>{t.label}</button>
  {/each}
</div>

<style>
  .vtabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin: 0 0 1rem;
  }
  .vtabs button[aria-pressed='true'] {
    font-weight: 700;
    border-bottom: 3px solid currentColor;
  }
</style>
