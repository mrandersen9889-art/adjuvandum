<!--
  Longevity (spec: "Longevity scoring"; batch F, author 2026-11-24): a product's
  five ratings on the Adjuvandum Longevity Standard, the 0-100 score, where each
  rating came from (USDA FoodKeeper, its power source or storage, its material,
  or an estimate), and the household's own ratings, which always win. Beside a
  weak item, the same purpose from high tech to low (a ferro rod beside the
  lighter).
-->
<script lang="ts">
  import { api, errorText, type Longevity, type LongevityKey, type LongevityStandard } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { productId }: { productId: string } = $props();
  let l = $state<Longevity | null>(null);
  let std = $state<LongevityStandard | null>(null);
  let draft = $state<Partial<Record<LongevityKey, number>>>({});
  let err = $state('');

  const SOURCE: Record<string, string> = {
    yours: 'your rating',
    foodkeeper: 'USDA FoodKeeper',
    'power source': 'from its power source',
    storage: 'from how it is stored',
    material: 'from its material',
    estimate: 'estimate',
  };

  async function load() {
    try {
      [l, std] = await Promise.all([api.longevity(productId), std ? Promise.resolve(std) : api.longevityStandard()]);
      draft = Object.fromEntries(l.ratings.filter((r) => r.value !== null).map((r) => [r.key, r.value])) as Partial<Record<LongevityKey, number>>;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const changed = $derived(!!l && l.ratings.some((r) => r.value !== null && Number(draft[r.key]) !== r.value));
  async function save() {
    err = '';
    try {
      // Only what differs from what is shown is saved as the household's own; the rest stays as it came.
      const mine: Partial<Record<LongevityKey, number>> = {};
      for (const r of l!.ratings) {
        const v = Number(draft[r.key]);
        if (r.value !== null && (v !== r.value || r.source === 'yours')) mine[r.key] = v;
      }
      await api.saveLongevity(productId, mine);
      await load();
      announce(`Longevity saved: ${l?.score ?? '—'} of 100.`);
    } catch (e) {
      err = errorText(e);
    }
  }
  async function reset() {
    err = '';
    try {
      await api.saveLongevity(productId, null);
      await load();
      announce('Back to the defaults.');
    } catch (e) {
      err = errorText(e);
    }
  }
  const weight = (k: LongevityKey) => std?.weights[k] ?? 0;
</script>

<section class="card" aria-labelledby="lon-h">
  <h2 id="lon-h">Longevity</h2>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if l && std}
    <p class="score"><strong>{l.score ?? '—'}</strong> <span class="hint">of 100 on the Adjuvandum Longevity Standard{l.consumable ? ' (a consumable: shelf life and dependency only)' : ''}</span></p>
    <div class="rows">
      {#each l.ratings as r (r.key)}
        <div class="field">
          <label for={`lon-${r.key}`}>{r.name} <span class="hint">({weight(r.key)}%)</span></label>
          {#if r.value === null}
            <p class="hint" id={`lon-${r.key}`}>Does not apply.</p>
          {:else}
            {@const dim = std.dimensions.find((d) => d.key === r.key)}
            <select id={`lon-${r.key}`} bind:value={draft[r.key]} aria-describedby={`lon-${r.key}-h`}>
              {#each dim?.levels ?? [] as lv, i (i)}<option value={i + 1}>{i + 1}: {lv}</option>{/each}
            </select>
            <span class="hint" id={`lon-${r.key}-h`}><span class="tag">{SOURCE[r.source] ?? r.source}</span>{r.why ? ` ${r.why}` : ''}</span>
          {/if}
        </div>
      {/each}
    </div>
    {#each l.notes as n (n)}<p class="hint">{n}</p>{/each}
    <div class="row">
      <button type="button" class="primary" onclick={save} disabled={!changed}>Save my ratings</button>
      {#if l.edited}<button type="button" onclick={reset}>Go back to the defaults</button>{/if}
    </div>
    {#if l.swap}
      <h3>{l.swap.purpose}: from high tech to low</h3>
      <ol class="spectrum">
        {#each l.swap.spectrum as s (s)}<li>{s}</li>{/each}
      </ol>
      <p class="hint">Keep a lower-tech way beside a high-tech one: when the first fails, the second still works.</p>
    {/if}
    <details>
      <summary>The Adjuvandum Longevity Standard</summary>
      <p class="hint">{std.about}</p>
      <table class="data">
        <caption class="sr-only">What each rating means</caption>
        <thead><tr><th scope="col">Dimension (weight)</th>{#each [1, 2, 3, 4, 5] as n (n)}<th scope="col">{n}</th>{/each}</tr></thead>
        <tbody>
          {#each std.dimensions as d (d.key)}
            <tr><th scope="row">{d.name} ({std.weights[d.key]}%): <span class="hint">{d.what}</span></th>{#each d.levels as lv, i (i)}<td>{lv}</td>{/each}</tr>
          {/each}
        </tbody>
      </table>
      <p class="hint">{std.consumableNote}</p>
      <ul class="hint">{#each std.sources as s (s)}<li>{s}</li>{/each}</ul>
    </details>
  {:else if !err}
    <p role="status">Loading…</p>
  {/if}
</section>

<style>
  .score strong {
    font-size: 1.6rem;
  }
  .rows {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(17rem, 100%), 1fr));
    gap: 0.5rem 1rem;
  }
  .tag {
    font-weight: 700;
  }
  .spectrum li {
    margin: 0.2rem 0;
  }
  details summary {
    cursor: pointer;
    min-height: 2rem;
    margin-top: 0.5rem;
  }
</style>
