<!--
  Where this sits (audit A3, author 2026-12-11): one line at the top of the five assessment screens, so a new
  user knows which to open first. Hand-test (author, 2026-12-11): the other steps are links in yellow and bold,
  not boxes; the step you are on stands out on its own, inverted and marked "You are here" in words.
-->
<script lang="ts">
  import { go, type ScreenId } from '../stores/nav.svelte';
  let { here }: { here: 'readiness' | 'testrun' | 'bugouttest' | 'risk' | 'reports' } = $props();
  const on = (ids: string[]) => ids.includes(here);
</script>

{#snippet link(id: ScreenId, label: string)}
  {#if here === id}<span class="here-name" aria-current="page">{label}</span>{:else}<button type="button" class="yl" onclick={() => go(id)}>{label}</button>{/if}
{/snippet}

<nav class="where" aria-label="Where this sits">
  <span class="step" class:here={on(['readiness'])}>{#if on(['readiness'])}<span class="you">You are here:</span>{' '}{/if}1 {@render link('readiness', 'Readiness')}: what you have</span>
  <span class="arrow" aria-hidden="true">→</span>
  <span class="step" class:here={on(['testrun', 'bugouttest'])}>{#if on(['testrun', 'bugouttest'])}<span class="you">You are here:</span>{' '}{/if}2 Tests: what runs out first ({@render link('testrun', 'Hunker-Down')} · {@render link('bugouttest', 'Bug-Out')})</span>
  <span class="arrow" aria-hidden="true">→</span>
  <span class="step" class:here={on(['risk'])}>{#if on(['risk'])}<span class="you">You are here:</span>{' '}{/if}3 {@render link('risk', 'Risk')}: what matters most</span>
  <span class="arrow" aria-hidden="true">→</span>
  <span class="step">then {@render link('plans', 'Planning')}</span>
  {#if here === 'reports'}<span class="step here"><span class="you">You are here:</span> Reports, which gathers all of these to read or print</span>{/if}
</nav>

<style>
  .where {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem 0.5rem;
    align-items: center;
    margin: 0 0 0.9rem;
  }
  .step {
    padding: 0.15rem 0;
  }
  /* The step you are on: inverted, bold, and named in words. */
  .step.here {
    background: var(--text, #111);
    color: var(--bg, #fff);
    font-weight: 800;
    padding: 0.2rem 0.6rem;
    border-radius: 0.3rem;
  }
  .you {
    text-transform: uppercase;
    letter-spacing: 0.04em;
    font-size: 0.85em;
  }
  .here-name {
    text-decoration: underline;
    text-decoration-thickness: 2px;
  }
  /* The other steps: plain links, yellow and bold, as the profile's Skills link (author, 2026-12-11). */
  .yl {
    all: unset;
    cursor: pointer;
    background: #e6ff00;
    color: #000;
    font-weight: 800;
    text-decoration: underline;
    padding: 0 0.2rem;
    border-radius: 2px;
  }
  .yl:focus-visible {
    outline: 3px solid currentColor;
    outline-offset: 2px;
  }
  .arrow {
    font-weight: 700;
  }
  @media (forced-colors: active) {
    .yl {
      background: Mark;
      color: MarkText;
      forced-color-adjust: none;
    }
    .step.here {
      background: Highlight;
      color: HighlightText;
      forced-color-adjust: none;
    }
  }
</style>
