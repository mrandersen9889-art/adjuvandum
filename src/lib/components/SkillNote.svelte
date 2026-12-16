<!--
  A skill's name that opens to what it is, how to start, and where to read (author, 2026-12-01:
  "one line, plus how to start"). Used on the Skills screen, profiles and the role pages. A skill
  typed in by the household, with no note, shows as its plain name.
-->
<script lang="ts">
  import { loadSkillNotes, noteFor } from '../stores/skillNotes.svelte';
  import { openGuide } from '../stores/nav.svelte';

  // below: the name is already shown (a heading, a table cell): show only what it is and how to start.
  let { name, open: openRead, below = false }: { name: string; open?: (id: string, title: string) => void; below?: boolean } = $props();
  loadSkillNotes();
  const n = $derived(noteFor(name));
</script>

{#snippet read()}
  {#if n?.read}
    <strong>Read:</strong>
    <button type="button" class="linkish" onclick={() => (openRead ?? openGuide)(n.read!.id, n.read!.title)}>{n.read.title}</button>
  {/if}
{/snippet}

{#if below}
  {#if n?.about}
    <p class="about">{n.about}</p>
    <details class="start">
      <summary>How to start</summary>
      <p>{n.start} {@render read()}</p>
    </details>
  {/if}
{:else if n?.about}
  <details class="skill-note">
    <summary>{name}</summary>
    <div class="body">
      <p>{n.about}</p>
      <p><strong>How to start:</strong> {n.start}</p>
      {#if n.read}<p>{@render read()}</p>{/if}
    </div>
  </details>
{:else}
  <span>{name}</span>
{/if}

<style>
  .skill-note {
    display: inline-block;
    vertical-align: top;
  }
  .skill-note[open] {
    display: block;
    margin: 0.2rem 0 0.4rem;
  }
  .skill-note summary {
    cursor: pointer;
  }
  .body {
    border-left: 3px solid var(--divider);
    padding: 0.1rem 0 0.1rem 0.7rem;
    margin: 0.3rem 0 0 0.2rem;
    font-weight: normal;
  }
  .about {
    margin: 0.15rem 0;
    font-weight: normal;
  }
  .start {
    font-weight: normal;
    margin-bottom: 0.3rem;
  }
  .start p {
    margin: 0.2rem 0 0.2rem 1rem;
  }
  .body p {
    margin: 0.2rem 0;
  }
</style>
