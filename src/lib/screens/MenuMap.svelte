<!--
  Menu map (author, 2026-12-03): the whole app on one page, in the sidebar's order, with
  each screen's tabs and what it is for. Every name opens its screen. Built from the
  sidebar's own lists (src/lib/menuMap.ts), and the Tutorial's lesson plan follows it.
-->
<script lang="ts">
  import { go, type ScreenId } from '../stores/nav.svelte';
  import { menuMap, type MapStop } from '../menuMap';
  import { openWhereAmI } from '../stores/where.svelte';
  import { emergency, toggleEmergency } from '../stores/emergency.svelte';
  import MenuIcon from '../components/MenuIcon.svelte';

  let { onsearch, onlock }: { onsearch?: () => void; onlock?: () => void } = $props();

  const stages = menuMap();

  function open(s: MapStop) {
    if (s.id === 'where') openWhereAmI();
    else if (s.id === 'declare') emergency.open ? go('emergency') : toggleEmergency();
    else if (s.id === 'search') onsearch?.();
    else if (s.id === 'lock') onlock?.();
    else go(s.id as ScreenId);
  }
  const iconOf = (s: MapStop) => (s.id === 'declare' ? 'emergency' : s.id);
</script>

<h1 id="screen-title" tabindex="-1">Menu map</h1>
<p>
  The whole app on one page, in the order of the sidebar from top to bottom. The work flows the same way: the facts
  first, then what they mean, then what to do about them. Acting changes the facts, and the next assessment measures
  it. Choose any name to go there.
</p>

{#each stages as st, si (st.stage)}
  <section class="card" aria-labelledby={`mm-${si}`}>
    <h2 id={`mm-${si}`}>{st.stage}</h2>
    {#if st.note}<p class="hint">{st.note}</p>{/if}
    {#each st.groups as g, gi (gi)}
      {#if g.label}<h3>{g.label}</h3>{/if}
      <ul class="stops">
        {#each g.stops as s (s.id)}
          <li class:indent={s.indent}>
            <button type="button" class="stop" onclick={() => open(s)}><MenuIcon name={iconOf(s)} />{s.title}</button>
            <span class="blurb">{s.blurb}</span>
            {#if s.places.length}
              <span class="places">Tabs: {s.places.join(' · ')}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/each}
  </section>
{/each}

<style>
  .stops {
    list-style: none;
    padding: 0;
    margin: 0 0 0.5rem;
  }
  .stops li {
    padding: 0.4rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .stops li:last-child {
    border-bottom: none;
  }
  .indent {
    padding-left: 1.5rem !important;
  }
  .stop {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-weight: 700;
  }
  .blurb,
  .places {
    display: block;
    margin-top: 0.2rem;
  }
  .places {
    color: var(--text-muted);
    font-size: 0.9rem;
  }
  h3 {
    margin: 0.75rem 0 0.25rem;
  }
</style>
