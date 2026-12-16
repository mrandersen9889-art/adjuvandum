<!--
  Simple drawn pictures for kids' mode (Phase 10). Drawn here, line by line, so no
  icon files or libraries are needed. Pictures are decoration: the words beside them
  carry the meaning, so they are hidden from screen readers.
-->
<script lang="ts">
  let { name, size = 56 }: { name: string; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 48 48" aria-hidden="true" focusable="false" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">
  {#if name === 'meal'}
    <!-- a pot with steam -->
    <path d="M8 22h32v6a12 12 0 0 1-12 12h-8A12 12 0 0 1 8 28z" />
    <path d="M4 22h40" />
    <path d="M18 8c-2 3 2 5 0 8M24 6c-2 3 2 5 0 8M30 8c-2 3 2 5 0 8" />
  {:else if name === 'maintenance'}
    <!-- a wrench -->
    <path d="M30 6a9 9 0 0 0-8 12L8 32a4 4 0 0 0 6 6l14-14a9 9 0 0 0 12-8l-6 2-4-4z" />
  {:else if name === 'project'}
    <!-- a hammer -->
    <path d="M22 18 8 38a3 3 0 0 0 4 3l16-18" />
    <path d="M18 10h14l8 6-4 6-10-4z" />
  {:else if name === 'drill'}
    <!-- a bell -->
    <path d="M12 34V22a12 12 0 0 1 24 0v12l4 4H8z" />
    <path d="M20 42a4 4 0 0 0 8 0" />
  {:else if name === 'routine'}
    <!-- a clock -->
    <circle cx="24" cy="24" r="17" />
    <path d="M24 13v11l7 5" />
  {:else if name === 'done'}
    <!-- a check in a circle -->
    <circle cx="24" cy="24" r="18" />
    <path d="m15 25 6 6 12-13" />
  {:else if name === 'star'}
    <path d="m24 6 5.6 11.4 12.4 1.8-9 8.8 2.1 12.4L24 34.6l-11.1 5.8L15 28l-9-8.8 12.4-1.8z" />
  {:else if name === 'lock'}
    <rect x="11" y="21" width="26" height="20" rx="3" />
    <path d="M17 21v-6a7 7 0 0 1 14 0v6" />
  {:else}
    <!-- a leaf: something to learn and grow -->
    <path d="M10 38C10 18 22 8 40 8c0 18-10 30-30 30z" />
    <path d="M10 38 28 20" />
  {/if}
</svg>
