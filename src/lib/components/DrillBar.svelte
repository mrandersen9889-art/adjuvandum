<!--
  The practice storm's bar (src/lib/practiceDrill.ts): above the screen each step opens, in normal and
  Emergency mode, only in the practice household. It stays at the top while the part it outlines is
  scrolled into view below it. A step's action runs only when its button is pressed.
-->
<script lang="ts">
  import { DRILL, ACT_NOTE } from '../practiceDrill';
  import { drill, nextDrill, prevDrill, endDrill, doStep } from '../stores/drill.svelte';
  import { pointAt } from '../tourParts';
  import { onDestroy } from 'svelte';

  const step = $derived(DRILL[drill.index]);
  const firstOfAct = $derived(drill.index === 0 || DRILL[drill.index - 1].act !== step.act);
  const done = $derived(drill.done.includes(drill.index));
  const last = $derived(drill.index === DRILL.length - 1);

  // Outline the step's part once its screen has drawn (and again after an action reloads it).
  $effect(() => {
    const title = step.point ?? null;
    void drill.n;
    const t = setTimeout(() => pointAt(title), 150);
    return () => clearTimeout(t);
  });
  onDestroy(() => pointAt(null));
</script>

<div class="tour pointing drill" role="region" aria-label="Practice storm">
  <div class="head">
    <span class="count">Practice storm · step {drill.index + 1} of {DRILL.length}</span>
    <span class="stage">{step.act}</span>
    <progress max={DRILL.length} value={drill.index + 1} aria-label="Practice storm progress"></progress>
  </div>
  <div aria-live="polite">
    {#if firstOfAct}<p><strong>{step.act}:</strong> {ACT_NOTE[step.act]}</p>{/if}
    <p class="title"><strong>{step.title}</strong></p>
    <p>{step.text}</p>
    {#if step.point}<p class="hint">Outlined below: {step.point}.</p>{/if}
    {#if done && step.action}<p class="okmsg" role="status">Done: {step.action.done}</p>{/if}
    {#if drill.err}<p class="error" role="alert">{drill.err}</p>{/if}
  </div>
  <div class="row">
    <button type="button" onclick={prevDrill} disabled={drill.index === 0}>Back</button>
    {#if step.action && !done}
      <button type="button" class="primary" onclick={doStep} disabled={drill.busy}>{step.action.label}</button>
      <button type="button" onclick={nextDrill}>Skip this step</button>
    {:else}
      <button type="button" class="primary" onclick={nextDrill}>{last ? 'Finish the storm' : `Next: ${DRILL[drill.index + 1].title}`}</button>
    {/if}
    <button type="button" class="end" onclick={endDrill}>Close the storm</button>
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
    position: sticky;
    top: 0;
    z-index: 5;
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
    font-size: 1.1rem;
    margin: 0.5rem 0 0.25rem;
  }
  p {
    margin: 0.25rem 0;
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
