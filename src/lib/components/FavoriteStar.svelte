<!--
  A favorite star (batch G): a toggle button, read by Narrator as
  "Favorite: <name>, pressed" or "not pressed". Filled when on.
-->
<script lang="ts">
  let { name, on, toggle }: { name: string; on: boolean; toggle: () => void } = $props();
</script>

<button type="button" class="star" class:on aria-pressed={on} aria-label={`Favorite: ${name}`} title={on ? 'Remove from favorites' : 'Add to favorites'} onclick={toggle}>
  <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" focusable="false">
    <path d="M12 2.6l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.5l-5.9 3.1 1.2-6.5-4.8-4.6 6.6-.9z" />
  </svg>
</button>

<style>
  .star {
    min-width: 2rem;
    min-height: 2rem;
    padding: 0.2rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
  }
  .star path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linejoin: round;
  }
  .star.on path {
    fill: var(--accent);
    stroke: var(--accent);
  }
  @media (forced-colors: active) {
    .star.on path {
      fill: Highlight;
      stroke: Highlight;
    }
  }
</style>
