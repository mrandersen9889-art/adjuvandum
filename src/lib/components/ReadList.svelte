<!--
  "Read": the Library's guides and manuals for a goal's or task's skill
  families, best first (see knowledge::reads). Shows the top 3; the rest
  are one click away. Each opens in the Library.
-->
<script lang="ts">
  import { api, type Read } from '../api';
  import { openGuide } from '../stores/nav.svelte';

  let { families, text, label, show = 3 }: { families: string[]; text: string; label: string; show?: number } = $props();

  let reads = $state<Read[]>([]);
  let all = $state(false);
  $effect(() => {
    const f = [...families];
    const t = text;
    if (!f.length) {
      reads = [];
      return;
    }
    const timer = setTimeout(() => api.reads(f, t).then((r) => (reads = r)).catch(() => {}), 150);
    return () => clearTimeout(timer);
  });
  const shown = $derived(all ? reads : reads.slice(0, show));
</script>

{#if reads.length}
  <div class="reads">
    <span class="h">Read</span>
    <ul aria-label={`Reading for ${label}`}>
      {#each shown as r (r.id)}
        <li>
          <button type="button" class="linkish" onclick={() => openGuide(r.id, r.title)} aria-label={`Open ${r.title} in the Library`}>{r.title}</button>
          <span class="hint">{r.kindLabel}{families.length > 1 ? ` · ${r.families.join(', ')}` : ''}</span>
        </li>
      {/each}
    </ul>
    {#if reads.length > show}
      <button type="button" class="linkish" aria-expanded={all} onclick={() => (all = !all)}>
        {all ? 'Show fewer' : `Show all ${reads.length}`}
      </button>
    {/if}
  </div>
{/if}

<style>
  .reads {
    margin: 0.35rem 0;
  }
  .h {
    font-weight: 700;
  }
  ul {
    margin: 0.15rem 0 0.2rem;
    padding-left: 1.2rem;
  }
  li {
    margin: 0.1rem 0;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 0;
    text-align: left;
  }
</style>
