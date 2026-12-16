<!--
  Why each fold-up section on a screen is there (author, 2026-12-05), from src/lib/sectionNotes.ts.
  Shown under each lesson on the Tutorial page and in the tour bar, folded until opened.
-->
<script lang="ts">
  import { SECTION_NOTES, type StopId } from '../sectionNotes';

  let { stop }: { stop: string } = $props();
  const notes = $derived(SECTION_NOTES[stop as StopId] ?? []);
</script>

{#if notes.length}
  <details class="why">
    <summary>Why each section here is there ({notes.length})</summary>
    <dl>
      {#each notes as n (n.title)}
        <dt>{n.title}{#if n.onlyWhen}{' '}<span class="only">(not always shown)</span>{/if}</dt>
        <dd>{n.why}{#if n.onlyWhen}{' '}<span class="only-when">Shows only when {n.onlyWhen}</span>{/if}</dd>
      {/each}
    </dl>
  </details>
{/if}

<style>
  .why {
    margin: 0.25rem 0 0.5rem;
  }
  .why dl {
    margin: 0.4rem 0 0 0.5rem;
  }
  .why dt {
    font-weight: 700;
    margin-top: 0.35rem;
  }
  .why dd {
    margin: 0 0 0 1rem;
  }
  .only {
    font-weight: 400;
    font-style: italic;
    color: var(--text-muted);
  }
  .only-when {
    display: block;
    font-style: italic;
  }
</style>
