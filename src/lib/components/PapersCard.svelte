<!--
  Documents and cash (user, 2026-11-21): the app can't see inside the document
  pouch, so it asks the household to check it by hand, keeps the date, and
  asks again in half a year (bugout/papers.rs). Shown on Kits and Bug out.
-->
<script lang="ts">
  import { api, errorText, type Papers, type StartLine } from '../api';
  import { announce } from '../stores/announce.svelte';
  import Cue from './Cue.svelte';

  let { papers, line, onchecked, nested = false }: { papers: Papers; line: StartLine | undefined; onchecked: () => void; nested?: boolean } = $props();
  let err = $state('');

  async function checked() {
    err = '';
    try {
      await api.markPapersChecked();
      announce('Documents and cash checked today. The next check is in half a year.');
      onchecked();
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

<section class="papers" class:card={!nested} class:nested aria-labelledby="papers-h">
  <svelte:element this={nested ? 'h3' : 'h2'} id="papers-h">Documents and cash: check these by hand</svelte:element>
  <p>
    {#if papers.checkedOn}
      {#if papers.due}<Cue status="low" label="CHECK DUE" />{:else}<Cue status="ok" label="CHECKED" />{/if}
      Last checked <strong>{papers.checkedOn}</strong>; next check {papers.dueOn}.
    {:else}
      <Cue status="out" label="NEVER CHECKED" /> The app counts papers only when an item is named for them (passport, ID, deed, cash), so the pouch itself must be checked by you.
    {/if}
  </p>
  <ul>
    {#each papers.checklist as c (c)}<li>{c}</li>{/each}
  </ul>
  {#if line?.have.length}<p class="hint">In inventory: {line.have.map((h) => (h.kit ? `${h.name} (in ${h.kit})` : `${h.name} (not packed)`)).join('; ')}.</p>{/if}
  <p class="row">
    <button type="button" onclick={checked}>I checked them today</button>
    <span class="hint">Twice a year, with the clock-change reviews (source: Ready.gov Build A Kit).</span>
  </p>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

<style>
  .nested {
    border: 1px solid var(--border);
    padding: 0.5rem 0.9rem;
    margin: 0.5rem 0 1rem;
  }
  .papers ul {
    margin: 0.25rem 0 0.5rem;
  }
</style>
