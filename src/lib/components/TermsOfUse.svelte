<!--
  The Terms of Use (author, 2026-11-24), from the one list in
  src-tauri/src/welcome: the same statements ticked in Before you begin, shown
  here in full for later reference (About › Terms of Use).
-->
<script lang="ts">
  import { api, type AckState } from '../api';

  let { headingLevel = 2 }: { headingLevel?: 2 | 3 } = $props();
  let ack = $state<AckState | null>(null);
  api.acknowledgments().then((a) => (ack = a)).catch(() => {});
  const groups = $derived(ack ? [...new Set(ack.understandings.map((u) => u.group))] : []);
</script>

{#if ack}
  <p>{ack.termsIntro}</p>
  {#each groups as g (g)}
    <svelte:element this={`h${headingLevel + 1}`}>{g}</svelte:element>
    <ul>
      {#each ack.understandings.filter((u) => u.group === g) as u (u.key)}<li>{u.text}</li>{/each}
    </ul>
  {/each}
  <p>{ack.termsClosing}</p>
  {#if ack.acknowledgedOn}<p class="hint">Agreed on {ack.acknowledgedOn}, for version {ack.acknowledgedVersion}.</p>{/if}
{:else}
  <p role="status">Loading…</p>
{/if}
