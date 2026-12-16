<!--
  Vehicles, on the Kits screen (bug-out part B; user decisions 2026-11-20): each
  vehicle's miles per gallon, tank size, fuel and usual fill (half a tank by
  default, per Ready.gov). Range = mpg × (the tank's usual fill + gas cans of
  the same fuel kept with the vehicle or its kit; cans kept elsewhere show what
  they could add). The best mpg is the evacuation default. A vehicle added here
  is also a location on Locations (under Inventory), and the other way round.
-->
<script lang="ts">
  import ZipField from './ZipField.svelte';
  import { openWhereAmI, whereAmI } from '../stores/where.svelte';
  import { api, errorText, type Vehicle, type Whereabouts } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { fmt } from '../entry';
  import Cue from './Cue.svelte';
  import { go } from '../stores/nav.svelte';
  import TownsInReach from './TownsInReach.svelte';

  let list = $state<Vehicle[]>([]);
  let loaded = $state(false);
  let err = $state('');
  let editing = $state<string | null>(null);
  let f = $state({ mpg: null as number | null, tankGal: null as number | null, fuelType: 'Gasoline', fill: 0.5, reserve: 'none' as 'none' | 'fill' | 'miles', reserveMiles: null as number | null });

  async function load() {
    try {
      list = await api.vehicles();
      loaded = true;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();
  // Where from (user, 2026-11-24): the home ZIP (set in Setup or Settings), or a
  // temporary ZIP while on the move, which Towns in reach works from instead.
  let where = $state<Whereabouts | null>(null);
  let homeTyped = $state('');
  let tempZip = $state('');
  let zipErr = $state('');
  async function loadWhere() {
    where = await api.whereabouts().catch(() => null);
  }
  loadWhere();
  // Set in Where am I now: read it again when it changes.
  $effect(() => {
    if (whereAmI.changed) loadWhere();
  });
  const zip = $derived(where?.workingZip ?? homeTyped.trim());
  async function saveHome() {
    zipErr = '';
    try {
      await api.setHomeZip(homeTyped.trim());
      await loadWhere();
      announce(`Home ZIP set to ${homeTyped.trim()}.`);
    } catch (e) {
      zipErr = errorText(e);
    }
  }
  async function setTemp(z: string | null) {
    zipErr = '';
    try {
      await api.setCurrentZip(z);
      tempZip = '';
      await loadWhere();
      announce(z ? `Working from the temporary ZIP ${z}.` : 'Back home: working from the home ZIP.');
    } catch (e) {
      zipErr = errorText(e);
    }
  }

  const FILLS: [number, string][] = [[0.25, 'A quarter'], [0.5, 'Half (Ready.gov: keep at least half)'], [0.75, 'Three quarters'], [1, 'Full']];
  function edit(v: Vehicle) {
    editing = v.locationId;
    f = { mpg: v.mpg, tankGal: v.tankGal, fuelType: v.fuelType, fill: v.fill, reserve: v.reserve, reserveMiles: v.reserveMiles };
    err = '';
    queueMicrotask(() => document.getElementById('vh-mpg')?.focus());
  }
  let adding = $state(false);
  let newName = $state('');
  function startAdd() {
    adding = true;
    editing = null;
    newName = '';
    f = { mpg: null, tankGal: null, fuelType: 'Gasoline', fill: 0.5, reserve: 'none', reserveMiles: null };
    err = '';
    queueMicrotask(() => document.getElementById('vh-name')?.focus());
  }
  const num = (x: number | null) => (x == null || (x as unknown) === '' ? null : Number(x));
  async function add(e: Event) {
    e.preventDefault();
    if (!newName.trim()) return void (err = 'Give the vehicle a name.');
    try {
      await api.addVehicle(newName.trim(), { mpg: num(f.mpg), tankGal: num(f.tankGal), fuelType: f.fuelType, fill: Number(f.fill), reserve: f.reserve, reserveMiles: f.reserve === 'miles' ? num(f.reserveMiles) : null });
      adding = false;
      await load();
      announce(`${newName.trim()} added. It is also listed under Inventory, Locations.`);
    } catch (e2) {
      err = errorText(e2);
    }
  }
  async function save(e: Event, v: Vehicle) {
    e.preventDefault();
    const n = (x: number | null) => (x == null || (x as unknown) === '' ? null : Number(x));
    try {
      await api.saveVehicle(v.locationId, { mpg: n(f.mpg), tankGal: n(f.tankGal), fuelType: f.fuelType, fill: Number(f.fill), reserve: f.reserve, reserveMiles: f.reserve === 'miles' ? n(f.reserveMiles) : null });
      editing = null;
      await load();
      announce(`${v.name} saved.`);
    } catch (e2) {
      err = errorText(e2);
    }
  }
</script>

<!-- Fuel to keep for leaving (author, 2026-12-08): held back from the stored fuel of its kind, so stoves, heaters,
     lights and the generator draw only on the rest (Inventory › Fuel & Heating shows both). -->
{#snippet reserveField()}
  <div class="field">
    <label for="vh-reserve">Fuel to keep for leaving</label>
    <select id="vh-reserve" bind:value={f.reserve} aria-describedby="vh-reserve-hint">
      <option value="none">None set aside</option>
      <option value="fill">Enough to fill the tank</option>
      <option value="miles">Enough to drive some miles</option>
    </select>
    <span class="hint" id="vh-reserve-hint">Kept back from the stored fuel, so everyday uses don't burn it.</span>
  </div>
  {#if f.reserve === 'miles'}
    <div class="field"><label for="vh-reserve-miles">Miles to keep fuel for</label><input id="vh-reserve-miles" type="number" min="1" step="any" bind:value={f.reserveMiles} /></div>
  {/if}
{/snippet}

<section class="card" aria-labelledby="vh-h">
  <h2 id="vh-h">2. Vehicles</h2>
  <p class="hint">How far each vehicle can go on its usual fill plus the gas cans kept with it (in the vehicle or its kit). The one with the best miles per gallon is the default for evacuating. Each vehicle is also a location in Inventory, so cans and kits can be put in it.</p>
  <div class="where">
    {#if where?.home}
      <p>Home ZIP: <strong>{where.home.zip}</strong> (near {where.home.town}, {where.home.state}). <span class="hint">Change it in Settings.</span></p>
    {:else}
      <ZipField bind:zip={homeTyped} label="Home ZIP or postal code" idPrefix="vh-home" hint={'For "Towns in reach": the farthest sizable town each vehicle can reach in 8 directions, worked out offline.'} />
      <button type="button" onclick={saveHome} disabled={homeTyped.trim().length < 5}>Save as the home ZIP</button>
    {/if}
    {#if where?.current}
      <p>
        <Cue status="low" label="ON THE MOVE" /> Working from <strong>{where.working?.label ?? where.current.zip}</strong>{where.currentSince ? `, set ${where.currentSince}` : ''}.
        <button type="button" onclick={() => setTemp(null)}>Back home: clear it</button>
      </p>
    {:else}
      <p><button type="button" onclick={openWhereAmI}>On the move? Set where you are now</button> <span class="hint">A postal code, a town, coordinates, a grid reference or the map: Towns in reach works from there until you clear it.</span></p>
    {/if}
    {#if zipErr}<p class="error" role="alert">{zipErr}</p>{/if}
  </div>
  {#if loaded && list.length === 0}
    <p class="hint">No vehicles yet.</p>
  {/if}
  <ul class="vehicles">
    {#each list as v (v.locationId)}
      <li>
        <div class="head">
          <strong>{v.name}</strong>
          {#if v.best}<Cue status="ok" label="BEST MPG: EVACUATE IN THIS ONE" />{/if}
        </div>
        {#if v.mpg && v.tankGal}
          <p>
            {fmt(v.mpg)} mpg · {fmt(v.tankGal)} gal tank, usually {fmt(v.fill * 100, 0)}% full ({fmt(v.tankFuelGal, 1)} gal){v.cansGal ? ` + ${fmt(v.cansGal, 1)} gal in cans kept with it` : ''}.
            Range: <strong>{fmt(v.rangeMiles, 0)} miles</strong>.
          </p>
        {:else}
          <p><Cue status="unmeasured" label="NOT SET" /> Enter its miles per gallon and tank size.</p>
        {/if}
        {#if v.rangeMiles}<TownsInReach {zip} at={where?.working ?? null} rangeMiles={v.rangeMiles} vehicle={v.name} />{/if}
        {#if v.couldAddMiles}<p><Cue status="low" label="COULD ADD" /> {fmt(v.elsewhereGal, 1)} gal of {v.fuelType.toLowerCase()} stored elsewhere could add about <strong>{fmt(v.couldAddMiles, 0)} miles</strong>. Move the cans into the {v.name} or its kit (Inventory, Move) to count them.</p>{/if}
        {#if v.reserveGal > 0}<p>Keeps <strong>{fmt(v.reserveGal, 1)} gal</strong> of stored {v.fuelType.toLowerCase()} for leaving ({v.reserve === 'fill' ? 'enough to fill the tank' : `enough for ${fmt(v.reserveMiles, 0)} miles with what is in the tank`}): Fuel & Heating holds it back from everyday use.</p>
        {:else if v.reserve === 'none'}<p class="hint">No fuel kept for leaving: Edit to keep enough to fill the tank or to drive some miles.</p>{/if}
        {#if v.uncounted.length}<p class="hint">Not counted (size unknown): {v.uncounted.join(', ')}. Give each its volume per container in Inventory.</p>{/if}
        {#if editing === v.locationId}
          <form class="sub row line" onsubmit={(e) => save(e, v)} aria-label={`${v.name}: fuel`}>
            <div class="field"><label for="vh-mpg">Miles per gallon</label><input id="vh-mpg" type="number" min="0" step="any" bind:value={f.mpg} /></div>
            <div class="field"><label for="vh-tank">Tank (gallons)</label><input id="vh-tank" type="number" min="0" step="any" bind:value={f.tankGal} /></div>
            <div class="field">
              <label for="vh-fuel">Fuel</label>
              <select id="vh-fuel" bind:value={f.fuelType}><option>Gasoline</option><option>Diesel</option><option>Propane</option></select>
            </div>
            <div class="field">
              <label for="vh-fill">Usually kept</label>
              <select id="vh-fill" bind:value={f.fill}>{#each FILLS as [x, l] (x)}<option value={x}>{l}</option>{/each}</select>
            </div>
            {@render reserveField()}
            <button type="submit" class="primary">Save</button>
            <button type="button" onclick={() => (editing = null)}>Cancel</button>
          </form>
        {:else}
          <button type="button" onclick={() => edit(v)} aria-label={`Edit ${v.name}`}>Edit</button>
        {/if}
      </li>
    {/each}
  </ul>
  {#if adding}
    <form class="sub row line" onsubmit={add} aria-label="Add a vehicle">
      <div class="field"><label for="vh-name">Name</label><input id="vh-name" type="text" bind:value={newName} placeholder="Minivan" /></div>
      <div class="field"><label for="vh-mpg">Miles per gallon</label><input id="vh-mpg" type="number" min="0" step="any" bind:value={f.mpg} /></div>
      <div class="field"><label for="vh-tank">Tank (gallons)</label><input id="vh-tank" type="number" min="0" step="any" bind:value={f.tankGal} /></div>
      <div class="field">
        <label for="vh-fuel">Fuel</label>
        <select id="vh-fuel" bind:value={f.fuelType}><option>Gasoline</option><option>Diesel</option><option>Propane</option></select>
      </div>
      <div class="field">
        <label for="vh-fill">Usually kept</label>
        <select id="vh-fill" bind:value={f.fill}>{#each FILLS as [x, l] (x)}<option value={x}>{l}</option>{/each}</select>
      </div>
      {@render reserveField()}
      <button type="submit" class="primary">Add vehicle</button>
      <button type="button" onclick={() => (adding = false)}>Cancel</button>
    </form>
  {:else}
    <p class="row">
      <button type="button" onclick={startAdd}>Add a vehicle</button>
      <button type="button" onclick={() => go('inventory')}>Put cans or a kit in a vehicle (Inventory)</button>
    </p>
  {/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

<style>
  .vehicles {
    list-style: none;
    padding: 0;
  }
  .vehicles > li {
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .head {
    display: flex;
    gap: 0.75rem;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .sub {
    margin: 0.5rem 0;
    padding: 0.5rem 1rem 0.75rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .line {
    align-items: flex-end;
    flex-wrap: wrap;
  }
</style>
