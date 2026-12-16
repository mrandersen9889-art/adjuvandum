<!--
  Inventory › Just received (author, 2026-11-30): goods that came from another household at the
  Table wait here until someone checks each one and puts it in its place.

  Seal and part ─► they go into the inventory at "Just received (to put away)" ─► here, one card
  each: what the giver said of it, then name, category, amount, dates and where it is kept ─►
  Put away: the item is finished (no longer a quick save) and moved to its place. The "!" window
  reminds until the list is empty.
-->
<script lang="ts">
  import { api, errorText, today, type Category, type LocationRow, type ReceivedGood } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let { categories, locations, onchanged }: { categories: Category[]; locations: LocationRow[]; onchanged: () => void } = $props();

  type Form = { name: string; categoryId: string; subcategoryId: string; quantity: number; unit: string; expiresOn: string; locationId: string };
  let list = $state<ReceivedGood[]>([]);
  let forms = $state<Record<string, Form>>({});
  let loaded = $state(false);
  let err = $state<Record<string, string>>({});

  // "Just received" itself is not a place to choose: things are put away from it.
  const places = $derived(locations.filter((l) => !l.path.startsWith('Just received')));

  async function load() {
    try {
      list = await api.exchangeReceived();
      for (const r of list) {
        forms[r.lineId] ??= {
          name: r.name,
          categoryId: r.categoryId ?? '',
          subcategoryId: r.subcategoryId ?? '',
          quantity: r.quantity,
          unit: r.unit ?? '',
          expiresOn: r.expiresOn ?? '',
          locationId: '',
        };
      }
    } catch (e) {
      err = { all: errorText(e) };
    }
    loaded = true;
  }
  load();

  const subs = (catId: string) => categories.find((c) => c.id === catId)?.subcategories ?? [];

  async function setAside(r: ReceivedGood) {
    err = { ...err, [r.lineId]: '' };
    try {
      await api.exchangeDismissReceived(r.lineId);
      announce(`${r.what} set aside: it is not kept in the inventory. The exchange record keeps it.`);
      await load();
      onchanged();
    } catch (e) {
      err = { ...err, [r.lineId]: errorText(e) };
    }
  }
  async function putAway(r: ReceivedGood) {
    const f = forms[r.lineId];
    err = { ...err, [r.lineId]: '' };
    try {
      await api.exchangePutAway({
        lineId: r.lineId,
        name: f.name,
        categoryId: f.categoryId,
        subcategoryId: f.subcategoryId || null,
        quantity: f.quantity,
        unit: f.unit || null,
        expiresOn: f.expiresOn || null,
        locationId: f.locationId || null,
        on: today(),
      });
      const where = places.find((l) => l.id === f.locationId)?.path ?? '';
      announce(`${f.name} put away${where ? ` in ${where}` : ''}.`);
      await load();
      onchanged();
    } catch (e) {
      err = { ...err, [r.lineId]: errorText(e) };
    }
  }
</script>

<section class="card" aria-labelledby="jr-h">
  <h2 id="jr-h">Just received</h2>
  <p>
    These came from another household at the Table. They are already counted in your inventory, waiting at <strong>Just received (to put away)</strong>.
    Check each one: its name, category, how many, any date on it, and where you will keep it. Then press <strong>Put away</strong>.
  </p>
  {#if err.all}<p class="error" role="alert">{err.all}</p>{/if}
  {#if loaded && list.length === 0}
    <p role="status">Everything is put away.</p>
  {/if}
  {#each list as r (r.lineId)}
    {@const f = forms[r.lineId]}
    <article class="jr" aria-labelledby={`jr-${r.lineId}`}>
      <h3 id={`jr-${r.lineId}`}>{r.what} <span class="hint">from {r.peer}, {r.onDate}{r.kind === 'loan' ? ', on loan to us' : ''}</span></h3>
      {#if r.details}<p class="said"><strong>They said:</strong> {r.details}</p>{/if}
      <form onsubmit={(e) => { e.preventDefault(); putAway(r); }}>
        <div class="grid">
          <label class="field"><span>Name</span><input bind:value={f.name} required /></label>
          <label class="field">
            <span>Category</span>
            <select bind:value={f.categoryId} onchange={() => (f.subcategoryId = '')} required>
              <option value="">Choose…</option>
              {#each categories as c (c.id)}<option value={c.id}>{c.code}. {c.name}</option>{/each}
            </select>
          </label>
          {#if subs(f.categoryId).length}
            <label class="field">
              <span>Kind (optional)</span>
              <select bind:value={f.subcategoryId}>
                <option value="">—</option>
                {#each subs(f.categoryId) as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
              </select>
            </label>
          {/if}
          <label class="field"><span>How many</span><input type="number" min="0" step="any" bind:value={f.quantity} /></label>
          <label class="field"><span>Unit</span><input bind:value={f.unit} placeholder="each" /></label>
          <label class="field"><span>Good through (if dated)</span><input type="date" bind:value={f.expiresOn} /></label>
          <label class="field">
            <span>Where we keep it</span>
            <select bind:value={f.locationId} required>
              <option value="">Choose…</option>
              {#each places as loc (loc.id)}<option value={loc.id}>{loc.path}</option>{/each}
            </select>
          </label>
        </div>
        {#if places.length === 0}<p class="hint">No storage places yet: <button type="button" class="linkish" onclick={() => go('locations')}>add one on Locations ›</button></p>{/if}
        {#if err[r.lineId]}<p class="error" role="alert">{err[r.lineId]}</p>{/if}
        <button type="submit" class="primary">Put away</button>
        <button type="button" onclick={() => setAside(r)}>Not something to keep</button>
        <span class="hint">(a lesson or work that came as goods by mistake, or anything you will not keep)</span>
      </form>
    </article>
  {/each}
</section>

<style>
  .jr {
    border-top: 1px solid var(--divider);
    padding-top: 0.6rem;
    margin-top: 0.8rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(13rem, 100%), 1fr));
    gap: 0.4rem 1rem;
  }
  .said {
    margin: 0.2rem 0 0.5rem;
  }
</style>
