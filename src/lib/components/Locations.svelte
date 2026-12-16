<!--
  Locations form a tree (spec: "Home › Basement › Shelf B; Vehicle › Trunk kit").
  Add a top-level place, or a place inside any existing one. A vehicle can take
  its mpg and tank here too; it is the same vehicle shown on Kits › Vehicles.
  Each place says what it is for (author, 2026-12-14): hunkering down, bugging out, or both ("the garage of a home
  could serve both"). Its own screen under Inventory since then.
-->
<script lang="ts">
  import { api, errorText, type LocationRow, type Vehicle } from '../api';
  import { go } from '../stores/nav.svelte';
  import { fmt } from '../entry';
  import { announce } from '../stores/announce.svelte';

  let { locations, onchanged }: { locations: LocationRow[]; onchanged: () => void } = $props();

  let name = $state('');
  let parentId = $state('');
  let kind = $state('room');
  let error = $state('');
  let mpg = $state<number | null>(null);
  let tankGal = $state<number | null>(null);
  let vehicles = $state<Vehicle[]>([]);
  async function loadVehicles() {
    try {
      vehicles = await api.vehicles();
    } catch {
      vehicles = [];
    }
  }
  $effect(() => {
    void locations.length;
    loadVehicles();
  });
  const num = (x: number | null) => (x == null || (x as unknown) === '' ? null : Number(x));
  const vehicleOf = (id: string) => vehicles.find((v) => v.locationId === id);

  let useErr = $state<{ id: string; text: string } | null>(null);
  async function setUse(l: LocationRow, hunker: boolean, bugout: boolean, box: HTMLInputElement) {
    useErr = null;
    try {
      await api.setLocationUse(l.id, hunker, bugout);
      announce(`${l.name} is for ${hunker && bugout ? 'hunkering down and bugging out' : hunker ? 'hunkering down' : 'bugging out'}.`);
      onchanged();
    } catch (err) {
      box.checked = !box.checked;
      useErr = { id: l.id, text: errorText(err) };
    }
  }

  /** Top-level groups (user, 2026-11-21: "clear bullet points for each major location type"). */
  const GROUPS = [
    { kind: 'place', label: 'Places (home, cabin, office)' },
    { kind: 'vehicle', label: 'Vehicles' },
    { kind: 'offsite', label: 'Off-site (caches, family, storage units)' },
    { kind: 'other', label: 'Other' },
  ];
  const groupOf = (k: string) => (k === 'place' || k === 'vehicle' || k === 'offsite' ? k : 'other');
  const KIND_WORD: Record<string, string> = { place: 'place', room: 'room or area', storage: 'shelf, bin or cabinet', vehicle: 'vehicle', offsite: 'off-site' };
  const childrenOf = (id: string) => locations.filter((l) => l.parentId === id);

  const KINDS: [string, string][] = [
    ['place', 'Place (home, cabin, office)'],
    ['room', 'Room or area'],
    ['storage', 'Shelf, bin or cabinet'],
    ['vehicle', 'Vehicle'],
    ['offsite', 'Off-site (cache, family, storage unit)'],
  ];

  async function add(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    if (!name.trim()) return void (error = 'Enter a name.');
    try {
      const k = parentId ? kind : kind === 'room' ? 'place' : kind;
      if (k === 'vehicle' && !parentId) {
        await api.addVehicle(name.trim(), { mpg: num(mpg), tankGal: num(tankGal), fuelType: 'Gasoline', fill: 0.5 });
      } else {
        const id = await api.createLocation(parentId || null, name.trim(), k);
        if (k === 'vehicle' && (num(mpg) != null || num(tankGal) != null)) await api.saveVehicle(id, { mpg: num(mpg), tankGal: num(tankGal), fuelType: 'Gasoline', fill: 0.5 });
      }
      mpg = null;
      tankGal = null;
      const where = parentId ? `${locations.find((l) => l.id === parentId)?.path} › ${name.trim()}` : name.trim();
      announce(`Location added: ${where}`);
      name = '';
      onchanged();
    } catch (err) {
      error = errorText(err);
    }
  }
</script>

{#snippet node(l: LocationRow)}
  {@const kids = childrenOf(l.id)}
  <li class:top={l.parentId == null}>
    {l.name}
    <span class="sr-only">, {l.path}</span>
    {#if l.parentId != null}<span class="hint">({KIND_WORD[l.kind] ?? l.kind})</span>{/if}
    <span class="use" role="group" aria-label={`What ${l.name} is for`}>
      <label class="check"><input type="checkbox" checked={l.forHunker} onchange={(e) => setUse(l, e.currentTarget.checked, l.forBugout, e.currentTarget)} /> Hunkering down</label>
      <label class="check"><input type="checkbox" checked={l.forBugout} onchange={(e) => setUse(l, l.forHunker, e.currentTarget.checked, e.currentTarget)} /> Bugging out</label>
    </span>
    {#if useErr?.id === l.id}<span class="error" role="alert">{useErr.text}</span>{/if}
    {#if l.kind === 'vehicle'}
      {@const v = vehicleOf(l.id)}
      <span class="hint">{v?.rangeMiles != null ? `${fmt(v.mpg)} mpg, range ${fmt(v.rangeMiles, 0)} miles` : 'mpg and tank not set'}</span>
      <button type="button" class="linkish" onclick={() => go('kits')} aria-label={`${l.name}: range and fuel on Kits`}>Range and fuel</button>
    {/if}
    {#if kids.length}
      <ul>
        {#each kids as k (k.id)}{@render node(k)}{/each}
      </ul>
    {/if}
  </li>
{/snippet}

<section class="card" aria-labelledby="loc-h">
  <h2 id="loc-h">Locations</h2>
  {#if locations.length === 0}
    <p class="hint">No locations yet. Start with a top-level place such as Home or Vehicle, then add rooms, shelves and bins inside it.</p>
  {:else}
    <p class="hint">Each kind of place is listed under its own heading; what is inside a place is bulleted beneath it. Tick what each place is for: <strong>Hunkering down</strong> (stock to stay home on), <strong>Bugging out</strong> (packed to leave with), or both, like a garage that holds the stockpile and the go-bags. A place added inside another starts as that one is.</p>
    {#each GROUPS as g (g.kind)}
      {@const tops = locations.filter((l) => l.parentId == null && groupOf(l.kind) === g.kind)}
      {#if tops.length}
        <h3 class="group">{g.label}</h3>
        <ul class="tree" aria-label={g.label}>
          {#each tops as l (l.id)}{@render node(l)}{/each}
        </ul>
      {/if}
    {/each}
  {/if}

  <form onsubmit={add} class="row add" aria-label="Add a location">
    <div class="field">
      <label for="loc-parent">Inside</label>
      <select id="loc-parent" bind:value={parentId}>
        <option value="">Nothing (a top-level place)</option>
        {#each locations as l (l.id)}<option value={l.id}>{l.path}</option>{/each}
      </select>
    </div>
    <div class="field">
      <label for="loc-name">Name</label>
      <input id="loc-name" type="text" bind:value={name} />
    </div>
    <div class="field">
      <label for="loc-kind">Kind</label>
      <select id="loc-kind" bind:value={kind}>
        {#each KINDS as [v, label] (v)}<option value={v}>{label}</option>{/each}
      </select>
    </div>
    {#if kind === 'vehicle'}
      <div class="field"><label for="loc-mpg">Miles per gallon (optional)</label><input id="loc-mpg" type="number" min="0" step="any" bind:value={mpg} /></div>
      <div class="field"><label for="loc-tank">Tank, gallons (optional)</label><input id="loc-tank" type="number" min="0" step="any" bind:value={tankGal} /></div>
    {/if}
    <button type="submit" class="primary">Add location</button>
  </form>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .group {
    margin: 0.75rem 0 0.25rem;
    font-size: 1.05rem;
  }
  .tree {
    list-style: disc;
    padding-left: 1.5rem;
    margin: 0 0 0.75rem;
  }
  .tree ul {
    list-style: circle;
    padding-left: 1.5rem;
  }
  .tree ul ul {
    list-style: square;
  }
  .tree li {
    padding-top: 0.15rem;
    padding-bottom: 0.15rem;
  }
  .tree li.top {
    font-weight: 700;
  }
  .tree li.top :global(li),
  .tree li.top .hint,
  .tree li.top button {
    font-weight: 400;
  }
  .add {
    align-items: flex-end;
  }
  .use {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-left: 0.75rem;
    font-weight: 400;
  }
  .add .field {
    margin-bottom: 0;
  }
</style>
