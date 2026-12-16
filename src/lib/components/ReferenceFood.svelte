<!--
  USDA reference food for a food product (spec: "Reference food link (Food and
  Water only)"). Chosen once per product; saved in its attributes as
  reference_fdc_id. With the label's serving size in grams, it fills any
  nutrition the label doesn't give. Label values always win.
-->
<script lang="ts">
  import { api, type UsdaFood, type UsdaHit } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { attrs = $bindable(), idPrefix = 'ref' }: { attrs: Record<string, unknown>; idPrefix?: string } = $props();

  let query = $state('');
  let hits = $state<UsdaHit[]>([]);
  let searching = $state(false);
  let chosen = $state<UsdaFood | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  // Load the reference already on the product.
  $effect(() => {
    const id = Number(attrs.reference_fdc_id);
    if (id && chosen?.fdcId !== id) api.usdaFood(id).then((f) => (chosen = f)).catch(() => (chosen = null));
    if (!id) chosen = null;
  });

  function onQuery() {
    clearTimeout(timer);
    if (query.trim().length < 3) return void (hits = []);
    timer = setTimeout(async () => {
      hits = await api.usdaSearch(query).catch(() => []);
      searching = true;
    }, 150);
  }

  function pick(h: UsdaHit) {
    attrs.reference_fdc_id = h.fdcId;
    attrs.reference_description = h.description;
    query = '';
    hits = [];
    searching = false;
    announce(`Reference food: ${h.description}`);
  }
  function clear() {
    delete attrs.reference_fdc_id;
    delete attrs.reference_description;
    chosen = null;
  }
  /**
   * The Library card on USDA scaling (author, 2026-12-05: for the curious; no arithmetic in the form itself).
   * Read here in a fold-out, because leaving Inventory would lose a form not yet saved.
   */
  let how = $state<string[] | null>(null);
  async function readHow(e: Event) {
    if (how || !(e.currentTarget as HTMLDetailsElement).open) return;
    const ref = await api.seedGuide('usda-scaling-card').catch(() => null);
    const g = ref ? await api.guide(ref[0]).catch(() => null) : null;
    how = (g?.body ?? 'The card is in the Library under Guides and cards.').split(/\n\n+/).filter((p) => p.trim());
  }
  function useServing(g: number, label: string) {
    attrs.serving_size_g = g;
    announce(`Serving size set to ${g} grams (${label}).`);
  }
</script>

<fieldset class="ref">
  <legend>USDA reference food (optional)</legend>
  {#if chosen}
    <p><strong>{chosen.description}</strong> <span class="hint">· {chosen.category} · USDA {chosen.source}</span></p>
    <p class="hint">
      Fills any nutrition the label doesn't give, scaled to the serving size. Values from the label always win. Estimates show
      in grey boxes marked "estimate" below.
    </p>
    <p class="note" id={`${idPrefix}-try`}>
      Now change the serving size below (household measure and grams): the figures follow at once, so you can find the right
      amounts before saving.
    </p>
    <details class="how" ontoggle={readHow}>
      <summary>How USDA figures are scaled to your serving (Library card)</summary>
      {#each how ?? [] as para, i (i)}<p class="how-p">{para}</p>{/each}
    </details>
    <!-- Every food gets a serving: some USDA foods (Foundation "Tomato, roma") list no portions,
         and without a serving size in grams nothing can be estimated. -->
    <p class="hint" id={`${idPrefix}-portions-h`}>
      {#if attrs.serving_size_g}Serving size: {attrs.serving_size_g} g.{:else}<strong>No serving size yet: estimates appear once it is set.</strong>{/if}
      {#if chosen.portions.length}
        If the label doesn't give grams, use one of USDA's portions, or 100 g:
      {:else}
        USDA lists no portion sizes for this food. Weigh one (a kitchen scale), type the grams in Serving size, grams below, or use 100 g:
      {/if}
    </p>
    <div class="row portions" role="group" aria-describedby={`${idPrefix}-portions-h`}>
      {#each chosen.portions.slice(0, 6) as p (p.label)}
        <button type="button" aria-pressed={Number(attrs.serving_size_g) === p.grams} onclick={() => useServing(p.grams, p.label)}>{p.label} = {p.grams} g</button>
      {/each}
      {#if !chosen.portions.some((p) => p.grams === 100)}
        <button type="button" aria-pressed={Number(attrs.serving_size_g) === 100} onclick={() => useServing(100, '100 grams')}>100 g</button>
      {/if}
    </div>
    <button type="button" onclick={clear}>Remove reference food</button>
  {:else}
    <div class="field">
      <label for={`${idPrefix}-q`}>Search USDA foods</label>
      <input id={`${idPrefix}-q`} type="search" autocomplete="off" bind:value={query} oninput={onQuery} aria-describedby={`${idPrefix}-q-h`} />
      <span class="hint" id={`${idPrefix}-q-h`}>For example "black beans canned". About 8,200 foods, all offline. Choose the food first, then set the serving size.</span>
    </div>
    <p class="sr-only" role="status">{searching ? `${hits.length} reference foods` : ''}</p>
    {#if hits.length}
      <ul class="hits" aria-label="USDA reference foods">
        {#each hits as h (h.fdcId)}
          <li><button type="button" onclick={() => pick(h)}>{h.description} <span class="hint">· {h.category}</span></button></li>
        {/each}
      </ul>
    {:else if searching}
      <p class="hint">No match. Try fewer or simpler words.</p>
    {/if}
  {/if}
</fieldset>

<style>
  .ref {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin: 0 0 1rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .hits {
    list-style: none;
    padding: 0;
    margin: 0;
    max-width: 48rem;
  }
  .hits button {
    width: 100%;
    text-align: left;
    margin-bottom: 0.2rem;
  }
  .portions {
    margin-bottom: 0.75rem;
  }
  .note {
    margin: 0.3rem 0;
  }
  .how {
    margin: 0 0 0.75rem;
    max-width: 48rem;
  }
  .how summary {
    cursor: pointer;
  }
  .how-p {
    white-space: pre-line;
  }
</style>
