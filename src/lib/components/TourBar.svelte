<!--
  The Tutorial's tour bar (2026-12-04): shown at the top of the main area while the tour runs,
  above whichever screen the stop opened. It comes before the screen's heading, so after each
  step Shift+Tab from the heading reaches Next. Hidden in Emergency mode.
  Parts (author, 2026-12-07): after a stop's overview, Next points at each part of its screen in turn
  (outlined, scrolled to, with why it is there), then moves on to the next stop. It asks nothing.
-->
<script lang="ts">
  import { tour, stops, currentStop, isAction, nextStop, prevStop, endTour, stageOf } from '../stores/tour.svelte';
  import { LESSONS } from '../tutorial';
  import { openWhereAmI } from '../stores/where.svelte';
  import MenuIcon from './MenuIcon.svelte';
  import SectionWhy from './SectionWhy.svelte';
  import { announce } from '../stores/announce.svelte';
  import { partsOnScreen, pointAt } from '../tourParts';
  import type { SectionNote } from '../sectionNotes';
  import { onDestroy } from 'svelte';

  let { onsearch }: { onsearch?: () => void } = $props();

  const all = stops();
  const stop = $derived(currentStop());
  const lesson = $derived(LESSONS[stop.id as keyof typeof LESSONS]);
  const where = $derived(stageOf(tour.index));
  const last = $derived(tour.index === all.length - 1);
  const next = $derived(last ? null : all[tour.index + 1]);
  const icon = $derived(stop.id === 'declare' ? 'emergency' : stop.id);

  // The parts on screen: found once the screen has drawn, and again when it changes (a screen loads
  // its data after it opens). Watched only while the tour bar is showing.
  let parts = $state<SectionNote[]>([]);
  $effect(() => {
    const id = stop.id;
    const find = () => (parts = partsOnScreen(id));
    const t = setTimeout(find, 50);
    const main = document.querySelector('main');
    const watch = main ? new MutationObserver(() => { if (tour.part < 0) find(); }) : null;
    watch?.observe(main!, { childList: true, subtree: true });
    return () => { clearTimeout(t); watch?.disconnect(); };
  });
  const part = $derived(tour.part >= 0 ? (parts[tour.part] ?? null) : null);
  $effect(() => pointAt(part?.title ?? null));
  onDestroy(() => pointAt(null));

  function forward() {
    if (tour.part < parts.length - 1) {
      tour.part += 1;
      const p = parts[tour.part];
      announce(`Part ${tour.part + 1} of ${parts.length}: ${p.title}. ${p.why}`);
    } else nextStop();
  }
  function back() {
    if (tour.part >= 0) {
      tour.part -= 1;
      if (tour.part < 0) window.scrollTo?.({ top: 0 });
    } else prevStop();
  }
  const forwardLabel = $derived(
    tour.part < parts.length - 1 ? `Next part: ${parts[tour.part + 1].title}` : next ? `Next: ${next.title}` : 'Finish the tour',
  );
</script>

<div class="tour" class:pointing={part != null} role="region" aria-label="Tutorial">
  <div class="head">
    <span class="count">Tutorial · stop {tour.index + 1} of {all.length}</span>
    {#if where.stage}<span class="stage">{where.stage}{where.group ? ` › ${where.group}` : ''}</span>{/if}
    <progress max={all.length} value={tour.index + 1} aria-label="Tutorial progress"></progress>
  </div>
  <div aria-live="polite">
    {#if where.first && where.note}<p class="stage-note"><strong>{where.stage}:</strong> {where.note}</p>{/if}
    <p class="title"><MenuIcon name={icon} size={22} /> <strong>{stop.title}</strong>{#if isAction(stop)} <span class="kind">(in the sidebar)</span>{/if}</p>
    <p>{lesson.text}</p>
    {#if stop.places.length}<p class="places">Tabs here: {stop.places.join(' · ')}</p>{/if}
    {#if lesson.tryThis && !part}<p class="try"><strong>Try this:</strong> {lesson.tryThis}</p>{/if}
    {#if part}
      <p class="part"><strong>Part {tour.part + 1} of {parts.length}: {part.title}</strong> (outlined below)</p>
      <p>{part.why}</p>
    {:else if parts.length}
      <p class="hint">Next points at each of the {parts.length} parts of this screen in turn, then moves on.</p>
    {/if}
  </div>
  {#if !part}{#key stop.id}<SectionWhy stop={stop.id} />{/key}{/if}
  <div class="row">
    <button type="button" onclick={back} disabled={tour.index === 0 && tour.part < 0}>Back</button>
    <button type="button" class="primary" onclick={forward}>{forwardLabel}</button>
    {#if parts.length && tour.part < parts.length - 1 && next}<button type="button" onclick={nextStop}>Skip to {next.title}</button>{/if}
    {#if stop.id === 'where'}<button type="button" onclick={openWhereAmI}>Open Where am I now</button>{/if}
    {#if stop.id === 'search' && onsearch}<button type="button" onclick={onsearch}>Open Search</button>{/if}
    <button type="button" class="end" onclick={() => endTour()}>Close the tour</button>
  </div>
</div>

<style>
  .tour {
    margin: -1rem 0 1.25rem;
    padding: 0.75rem 1rem;
    border: 2px solid var(--accent);
    border-radius: 0.4rem;
    background: var(--surface);
    box-shadow: 0 2px 6px rgb(0 0 0 / 0.15);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 1rem;
    font-size: 0.9rem;
    color: var(--text-muted);
  }
  .head progress {
    flex: 1;
    min-width: 6rem;
  }
  .count {
    font-weight: 700;
  }
  .title {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 1.1rem;
    margin: 0.5rem 0 0.25rem;
  }
  .kind,
  .places {
    color: var(--text-muted);
    font-size: 0.95rem;
  }
  .stage-note {
    margin: 0.5rem 0 0;
  }
  p {
    margin: 0.25rem 0;
  }
  /* While pointing at a part, the bar stays at the top so Next is always in reach. */
  .tour.pointing {
    position: sticky;
    top: 0;
    z-index: 5;
  }
  .part {
    margin-top: 0.5rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }
  .end {
    margin-left: auto;
  }
  @media (forced-colors: active) {
    .tour {
      border-color: CanvasText;
    }
  }
</style>
