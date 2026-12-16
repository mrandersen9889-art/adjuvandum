<!-- Stand-in for sections that later phases build. -->
<script lang="ts">
  import type { ScreenDef } from '../stores/nav.svelte';
  let { def }: { def: ScreenDef } = $props();
</script>

<h1 id="screen-title" tabindex="-1">{def.title}</h1>
<div class="card">
  <p>{def.blurb}</p>
  {#if def.phase !== undefined}
    <p class="hint">This section is built in Phase {def.phase} of the build plan.</p>
  {/if}
</div>
