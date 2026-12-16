<!--
  Batch B: the two "!" buttons with live counts, top right of the Dashboard
  and of Emergency home. Red with a white "!" for critical; yellow with a
  black "!" for caution. Either one opens the window with both lists.
  The counts come from the attention store (refreshed after saves and at
  midnight; no polling).
-->
<script lang="ts">
  import { attention } from '../stores/attention.svelte';

  const critical = $derived(attention.data?.critical.length ?? 0);
  const caution = $derived(attention.data?.caution.length ?? 0);
  const plural = (n: number) => (n === 1 ? 'item' : 'items');
</script>

<div class="alerts" role="group" aria-label="Needs attention">
  <button type="button" class="alert critical" onclick={() => (attention.open = true)} aria-label="{critical} critical {plural(critical)}: open the list">
    <span class="mark" aria-hidden="true">!</span><span class="n" aria-hidden="true">{critical}</span>
  </button>
  <button type="button" class="alert caution" onclick={() => (attention.open = true)} aria-label="{caution} caution {plural(caution)}: open the list">
    <span class="mark" aria-hidden="true">!</span><span class="n" aria-hidden="true">{caution}</span>
  </button>
</div>

<style>
  .alerts {
    display: flex;
    gap: 0.5rem;
    margin-left: auto;
  }
  .alert {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    min-height: 2.5rem;
    padding: 0.2rem 0.7rem 0.2rem 0.3rem;
    border-radius: 1.5rem;
    font-weight: 800;
    font-size: 1.05rem;
  }
  .mark {
    display: inline-grid;
    place-items: center;
    width: 1.8rem;
    height: 1.8rem;
    border-radius: 50%;
    font-weight: 900;
  }
  /* Fixed colors in every theme: red with white, yellow with black. */
  .critical {
    background: #b0241b;
    color: #ffffff;
    border: 2px solid #ffffff;
  }
  .critical .mark {
    background: #ffffff;
    color: #b0241b;
  }
  .caution {
    background: #ffd60a;
    color: #000000;
    border: 2px solid #000000;
  }
  .caution .mark {
    background: #000000;
    color: #ffd60a;
  }
  @media (forced-colors: active) {
    .alert {
      forced-color-adjust: none;
    }
  }
</style>
