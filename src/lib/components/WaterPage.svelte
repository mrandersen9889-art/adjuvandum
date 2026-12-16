<!--
  Inventory › Water (author, 2026-11-30: "a clear and concise process to ensure that this vital item
  is accurately recorded"). The same figures as Readiness and the reports (src-tauri/src/inventory/water.rs).

  How much, and how long ─► totals for the household at a gallon per person per day (Ready.gov)
  Where it is            ─► one row per group of containers: place, how many, gallons, filled, refresh by
  Add water              ─► container kind, how many, where, how full, home-filled or sealed, the date
  Sources                ─► rain barrels, a well, a spring, a creek: listed, never counted as stored
-->
<script lang="ts">
  import { api, errorText, today, type LocationRow, type WaterGroup, type WaterView } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { locations, onchanged }: { locations: LocationRow[]; onchanged: () => void } = $props();

  let v = $state<WaterView | null>(null);
  let err = $state('');
  async function load() {
    try {
      v = await api.waterView();
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const n1 = (x: number) => (Math.round(x * 10) / 10).toString();
  const places = $derived(locations.filter((l) => !l.path.startsWith('Just received')));

  async function run(f: () => Promise<unknown>, done: string) {
    err = '';
    try {
      await f();
      announce(done);
      await load();
      onchanged();
      return true;
    } catch (e) {
      err = errorText(e);
      return false;
    }
  }

  // ----- add water -----
  let add = $state({ container: '5-gallon jug', size: 0, count: 1, locationId: '', full: true, each: 0, sealed: false, on: today(), printed: '' });
  const other = $derived(add.container === 'Other');
  const sizeOf = $derived(other ? add.size : (v?.containers.find(([n]) => n === add.container)?.[1] ?? 0));
  async function addWater() {
    const ok = await run(
      () =>
        api.waterAdd({
          container: add.container, sizeGal: other ? add.size : null, count: add.count, locationId: add.locationId || null,
          filledEach: add.full ? null : add.each, sealed: add.sealed, on: add.on, printedDate: add.sealed && add.printed ? add.printed : null,
        }),
      `Added: ${add.count} × ${other ? `${add.size}-gallon container` : add.container}.`,
    );
    if (ok) add = { ...add, count: 1, full: true, each: 0, printed: '' };
  }

  // ----- some used -----
  let using = $state<{ lot: string; each: number } | null>(null);
  function startUse(g: WaterGroup) {
    using = { lot: g.lotId, each: g.gallonsEach ?? 0 };
  }

  // ----- sources -----
  let src = $state({ name: '', kind: 'rain', place: '', capacity: null as number | null, treat: true, notes: '' });
  async function addSource() {
    const ok = await run(
      () => api.waterSourceSave(null, { name: src.name, kind: src.kind, place: src.place || null, capacityGal: src.capacity, treat: src.treat, notes: src.notes || null }),
      `Source added: ${src.name}.`,
    );
    if (ok) src = { name: '', kind: 'rain', place: '', capacity: null, treat: true, notes: '' };
  }
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if v}
  <section class="card summary" aria-labelledby="wt-h">
    <h2 id="wt-h">Water</h2>
    <p class="big">
      <strong>{n1(v.storedGal)} gallons</strong> stored
      {#if v.days != null}= <strong>{n1(v.days)} days</strong> for {v.people === 1 ? '1 person' : `${v.people} people`}{/if}
    </p>
    <p class="hint">
      At {v.perPersonDayGal} gallon per person per day, for drinking and keeping clean (Ready.gov). The goal is {v.goalDays} days: {n1(v.goalGal)} gallons
      {#if v.goalGal > v.storedGal}({n1(v.goalGal - v.storedGal)} more to go){:else}(reached){/if}.
      {#if v.emptyGal > 0.05} Room for {n1(v.emptyGal)} more gallons in containers that are not full: fill them before a storm.{/if}
    </p>
    {#if v.due}<p class="warn" role="status">{v.due === 1 ? '1 group is' : `${v.due} groups are`} due to be refreshed: empty, clean, refill, then press Refilled today.</p>{/if}
    {#if v.unknown}<p class="warn" role="status">{v.unknown === 1 ? '1 group has' : `${v.unknown} groups have`} no container size recorded and count as no water until it is.</p>{/if}
  </section>

  <section class="card" aria-labelledby="wt-where">
    <h2 id="wt-where">Where it is</h2>
    {#if v.groups.length === 0}
      <p>No stored water yet. Add it below.</p>
    {:else}
      <table>
        <caption class="sr-only">Stored water by place</caption>
        <thead><tr><th scope="col">Where</th><th scope="col">Containers</th><th scope="col">Gallons</th><th scope="col">Filled or bought</th><th scope="col">Refresh by</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
        <tbody>
          {#each v.groups as g (g.lotId)}
            <tr class:due={g.due}>
              <td>{g.place ?? 'Place not recorded'}</td>
              <td>{g.containers} × {g.container}{g.sealed ? ' (sealed)' : ''}</td>
              <td>{g.gallonsEach != null ? n1(g.gallons) : 'Size not recorded'}{#if g.gallonsEach != null && g.capacityEach != null && g.gallonsEach < g.capacityEach} <span class="hint">({n1(g.gallonsEach)} of {n1(g.capacityEach)} each)</span>{/if}</td>
              <td>{g.filledOn}</td>
              <td>{g.refreshBy ?? (g.sealed ? 'No date on it' : '—')}{#if g.due} <strong>DUE</strong>{/if}</td>
              <td class="acts">
                {#if !g.sealed}<button type="button" onclick={() => run(() => api.waterRefilled(g.lotId), `${g.container}: refilled today.`)} aria-label={`Refilled today: ${g.container}${g.place ? `, ${g.place}` : ''}`}>Refilled today</button>{/if}
                <button type="button" onclick={() => startUse(g)} aria-label={`Some used: ${g.container}${g.place ? `, ${g.place}` : ''}`}>Some used</button>
              </td>
            </tr>
            {#if using?.lot === g.lotId}
              <tr>
                <td colspan="6">
                  <form class="row" onsubmit={(e) => { e.preventDefault(); run(() => api.waterSetFilled(g.lotId, using!.each), `${g.container}: ${using!.each} gallons in each now.`).then((ok) => ok && (using = null)); }}>
                    <label class="field"><span>Gallons left in each container</span><input type="number" min="0" step="any" bind:value={using.each} /></label>
                    <button type="submit" class="primary">Save</button>
                    <button type="button" onclick={() => (using = null)}>Never mind</button>
                  </form>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
      <p class="hint">To move containers to another place, or to remove them, open the item from Products. Water you filled yourself is refreshed every 6 months (Ready.gov); sealed store-bought water keeps to the date printed on it.</p>
    {/if}
  </section>

  <section class="card" aria-labelledby="wt-add">
    <h2 id="wt-add">Add water</h2>
    <form class="grid" onsubmit={(e) => { e.preventDefault(); addWater(); }}>
      <label class="field">
        <span>Container</span>
        <select bind:value={add.container}>
          {#each v.containers as [name, gal] (name)}<option value={name}>{name} ({n1(gal)} gal)</option>{/each}
          <option value="Other">Other size…</option>
        </select>
      </label>
      {#if other}<label class="field"><span>Gallons each container holds</span><input type="number" min="0" step="any" bind:value={add.size} required /></label>{/if}
      <label class="field"><span>How many</span><input type="number" min="1" step="1" bind:value={add.count} required /></label>
      <label class="field">
        <span>Where it is kept</span>
        <select bind:value={add.locationId}>
          <option value="">Not recorded yet</option>
          {#each places as l (l.id)}<option value={l.id}>{l.path}</option>{/each}
        </select>
      </label>
      <fieldset class="field">
        <legend>Where it came from</legend>
        <label class="check"><input type="radio" name="wt-src" checked={!add.sealed} onchange={() => (add.sealed = false)} /> Filled at home</label>
        <label class="check"><input type="radio" name="wt-src" checked={add.sealed} onchange={() => (add.sealed = true)} /> Bought, sealed</label>
      </fieldset>
      <label class="field"><span>{add.sealed ? 'Bought on' : 'Filled on'}</span><input type="date" bind:value={add.on} required /></label>
      {#if add.sealed}<label class="field"><span>Date printed on it (if any)</span><input type="date" bind:value={add.printed} /></label>{/if}
      <fieldset class="field">
        <legend>How full</legend>
        <label class="check"><input type="radio" name="wt-full" checked={add.full} onchange={() => (add.full = true)} /> Full</label>
        <label class="check"><input type="radio" name="wt-full" checked={!add.full} onchange={() => (add.full = false)} /> Partly, or empty</label>
      </fieldset>
      {#if !add.full}<label class="field"><span>Gallons in each now</span><input type="number" min="0" step="any" max={sizeOf || undefined} bind:value={add.each} /></label>{/if}
      <p class="hint total">That is {n1((add.full ? sizeOf : add.each) * (add.count || 0))} gallons.</p>
      <button type="submit" class="primary">Add water</button>
    </form>
  </section>

  <section class="card" aria-labelledby="wt-src-h">
    <h2 id="wt-src-h">Sources</h2>
    <p class="hint">Where more water can be had. Listed here, never counted as stored: water from these must be treated before drinking unless it has been tested.</p>
    {#if v.sources.length}
      <ul class="sources">
        {#each v.sources as s (s.id)}
          <li>
            <strong>{s.name}</strong> <span class="hint">{s.kindLabel}{s.place ? `, ${s.place}` : ''}{s.capacityGal ? `, holds ${n1(s.capacityGal)} gal` : ''}{s.treat ? ', treat before drinking' : ''}</span>
            {#if s.notes}<span class="hint"> · {s.notes}</span>{/if}
            <button type="button" class="linkish" onclick={() => run(() => api.waterSourceDelete(s.id), `Removed: ${s.name}.`)} aria-label={`Remove ${s.name}`}>Remove</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form class="grid" onsubmit={(e) => { e.preventDefault(); addSource(); }} aria-label="Add a source">
      <label class="field"><span>Name</span><input bind:value={src.name} placeholder="Rain barrel by the garage" required /></label>
      <label class="field">
        <span>Kind</span>
        <select bind:value={src.kind}>{#each v.sourceKinds as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
      </label>
      <label class="field"><span>Where (in words)</span><input bind:value={src.place} /></label>
      <label class="field"><span>Holds (gallons, if a barrel or cistern)</span><input type="number" min="0" step="any" bind:value={src.capacity} /></label>
      <label class="check"><input type="checkbox" bind:checked={src.treat} /> Treat before drinking</label>
      <button type="submit">Add the source</button>
    </form>
  </section>
{/if}

<style>
  .big {
    font-size: 1.3rem;
    margin: 0.2rem 0;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 0.3rem 0.4rem;
    border-bottom: 1px solid var(--divider);
    vertical-align: top;
  }
  tr.due td {
    font-weight: 600;
  }
  .acts {
    white-space: nowrap;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0.4rem 1rem;
    align-items: end;
  }
  .field {
    display: flex;
    flex-direction: column;
  }
  fieldset.field {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.2rem 0.6rem 0.4rem;
  }
  .sources {
    list-style: none;
    padding: 0;
  }
  .sources li {
    margin: 0.3rem 0;
  }
</style>
