<!--
  Batch C: where a product is bought. The kind of vendor (with well-known
  chains for each kind, as examples), and any number of the household's own
  stores. A new store can be added here without leaving the product.

  Two uses: on a saved product (productId set: loads and saves itself), and
  inside Create New Entry (productId null: kind and chosen are bound, and the
  entry form saves them with the new product).
-->
<script lang="ts">
  import { api, errorText, type Store, type VendorKind } from '../api';
  import { announce } from '../stores/announce.svelte';

  let {
    productId = null,
    kind = $bindable(''),
    chosen = $bindable<string[]>([]),
    idPrefix = 'vendor',
  }: { productId?: string | null; kind?: string; chosen?: string[]; idPrefix?: string } = $props();

  let kinds = $state<VendorKind[]>([]);
  let stores = $state<Store[]>([]);
  let newStore = $state('');
  let err = $state('');
  let loaded = $state(false);

  async function load() {
    try {
      const [k, s, v] = await Promise.all([api.vendorKinds(), api.stores(), productId ? api.productVendor(productId) : Promise.resolve(null)]);
      kinds = k;
      stores = s;
      if (v) {
        kind = v.vendorKind ?? '';
        chosen = v.storeIds;
      }
      loaded = true;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const examples = $derived(kinds.find((k) => k.kind === kind));

  function toggle(id: string, on: boolean) {
    chosen = on ? [...chosen, id] : chosen.filter((x) => x !== id);
  }
  async function addStore() {
    err = '';
    try {
      const id = await api.saveStore(null, { name: newStore, vendorKind: kind || null, address: null, notes: null });
      stores = await api.stores();
      chosen = [...chosen, id];
      newStore = '';
      announce('Store added and ticked.');
    } catch (e) {
      err = errorText(e);
    }
  }
  async function save() {
    if (!productId) return;
    err = '';
    try {
      await api.setProductVendor(productId, kind || null, chosen);
      announce('Where to buy it is saved.');
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

{#snippet body()}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if loaded}
    <div class="field">
      <label for="{idPrefix}-kind">Kind of vendor</label>
      <select id="{idPrefix}-kind" bind:value={kind} aria-describedby="{idPrefix}-kind-h">
        <option value="">Not set</option>
        {#each kinds as k (k.kind)}<option value={k.kind}>{k.kind}</option>{/each}
      </select>
      <span class="hint" id="{idPrefix}-kind-h">
        {#if examples}{examples.carries}{#if examples.examples.length} For example: {examples.examples.join(', ')}.{/if}{:else}Groups the shopping trip by store.{/if}
      </span>
    </div>
    <fieldset class="plain">
      <legend>Your stores that carry it</legend>
      {#if stores.length === 0}<p class="hint">No stores yet: add one below.</p>{/if}
      {#each stores as s (s.id)}
        <label class="check"><input type="checkbox" checked={chosen.includes(s.id)} onchange={(e) => toggle(s.id, e.currentTarget.checked)} /> {s.name}{s.vendorKind ? ` (${s.vendorKind})` : ''}</label>
      {/each}
      <div class="row">
        <label for="{idPrefix}-new" class="sr-only">New store's name</label>
        <input id="{idPrefix}-new" type="text" bind:value={newStore} placeholder="A new store's name, e.g. Hy-Vee on 72nd" />
        <button type="button" onclick={addStore} disabled={!newStore.trim()}>Add store</button>
      </div>
    </fieldset>
    <p class="hint">Stores open and close: the app cannot know, offline. Keep this list current yourself.</p>
    {#if productId}<button type="button" class="primary" onclick={save}>Save where to buy it</button>{/if}
  {/if}
{/snippet}

{#if productId}
  <section class="card" aria-labelledby="{idPrefix}-h">
    <h2 id="{idPrefix}-h">Where to buy it</h2>
    {@render body()}
  </section>
{:else}
  <fieldset class="entry-vendor">
    <legend>Where to buy it (optional)</legend>
    {@render body()}
  </fieldset>
{/if}

<style>
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  fieldset.plain {
    border: none;
    padding: 0;
  }
  .entry-vendor {
    margin: 1rem 0;
  }
</style>
