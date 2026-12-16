<!--
  The skills and hobbies library (data/reference/skills.json), for browsing
  and review. Each entry shows its ways of thinking (Gardner's eight, as a
  lens for strengths, not a test), the capacities it converts into, and what
  it can serve. The whole list is a draft until the household approves it.
-->
<script lang="ts">
  import { api, type SkillLibrary } from '../api';
  import SkillNote from './SkillNote.svelte';

  let lib = $state<SkillLibrary | null>(null);
  api.skillLibrary().then((l) => (lib = l)).catch(() => {});

  let q = $state('');
  let family = $state('');
  let kind = $state('');
  let thinking = $state('');
  let capacity = $state('');

  const families = $derived(lib ? [...new Set(lib.entries.map((e) => e.family))] : []);
  const shown = $derived(
    (lib?.entries ?? []).filter(
      (e) =>
        (!q.trim() || [e.name, e.about ?? ''].some((t) => t.toLowerCase().includes(q.trim().toLowerCase()))) &&
        (!family || e.family === family) &&
        (!kind || e.kind === kind || e.kind === 'both') &&
        (!thinking || e.thinking.includes(thinking)) &&
        (!capacity || e.capacities.includes(capacity)),
    ),
  );
  const KIND = { skill: 'Skill', hobby: 'Hobby', both: 'Skill or hobby' } as const;
</script>

<section class="card" data-start-folded aria-labelledby="lib-h">
  <h2 id="lib-h">Skills and hobbies library</h2>
  {#if !lib}
    <p role="status">Loading…</p>
  {:else}
    <p><span class="cue warn">Draft, needs review</span> {lib.entries.length} entries in {families.length} families. Please read through them; anything can be corrected in the data file.</p>
    <p class="hint">
      <strong>Ways of thinking</strong> follow Howard Gardner's eight "intelligences", used here as a lens for a person's strengths, not as a test or score.
      <strong>Capacities</strong> are what a skill or hobby converts into when times are hard. <strong>Serves</strong> names the needs it can help meet.
    </p>
    <div class="row filters">
      <div class="field"><label for="lib-q">Search</label><input id="lib-q" type="search" bind:value={q} /></div>
      <div class="field">
        <label for="lib-fam">Family</label>
        <select id="lib-fam" bind:value={family}><option value="">All</option>{#each families as f (f)}<option value={f}>{f}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="lib-kind">Kind</label>
        <select id="lib-kind" bind:value={kind}><option value="">All</option><option value="skill">Skills</option><option value="hobby">Hobbies</option></select>
      </div>
      <div class="field">
        <label for="lib-think">Way of thinking</label>
        <select id="lib-think" bind:value={thinking}><option value="">All</option>{#each Object.entries(lib.thinking) as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="lib-cap">Capacity</label>
        <select id="lib-cap" bind:value={capacity}><option value="">All</option>{#each Object.entries(lib.capacities) as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
      </div>
    </div>
    <p class="hint" role="status">{shown.length} shown.</p>
    <table class="data">
      <caption class="sr-only">Skills and hobbies with their ways of thinking, capacities and what they serve</caption>
      <thead><tr><th scope="col">Name</th><th scope="col">Kind</th><th scope="col">Family</th><th scope="col">Ways of thinking</th><th scope="col">Capacities</th><th scope="col">Serves</th></tr></thead>
      <tbody>
        {#each shown.slice(0, 150) as e (e.name)}
          <tr>
            <th scope="row">{e.name}<SkillNote name={e.name} below /></th>
            <td>{KIND[e.kind as keyof typeof KIND]}</td>
            <td>{e.family}</td>
            <td>{e.thinking.map((t) => lib!.thinking[t]).join(', ')}</td>
            <td>{e.capacities.map((c) => lib!.capacities[c]).join(', ')}</td>
            <td>{e.serves.map((s) => lib!.serves[s]).join(', ')}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if shown.length > 150}<p class="hint">Showing the first 150; narrow the search to see the rest.</p>{/if}
  {/if}
</section>

<style>
  .filters {
    align-items: flex-end;
    flex-wrap: wrap;
  }
</style>
