<!--
  Where am I now (author, 2026-11-24): "if my vehicle breaks down and I have
  been walking, I should know where I am now." Anywhere in North America.

  Where we are: the place, the nearest town and which way it is, the nearest
  postal code, coordinates three ways (decimal, degrees-minutes-seconds and the
  U.S. National Grid), how far and which way home and each meeting point are,
  the household's walking pace (FM 21-18) and the towns in reach on foot.

  Set where we are: a postal code, a town, coordinates read from a phone or GPS
  (they work with no signal), a grid reference, or a click on the map. It stays
  until "Back home". A modal: focus moves in, Tab stays inside, Escape closes.
-->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, errorText, today, type NaMapData, type Reach, type Spot, type Vehicle, type WhereNow } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { whereAmI } from '../stores/where.svelte';
  import { go } from '../stores/nav.svelte';
  import { fmt } from '../entry';
  import NaMap from './NaMap.svelte';
  import TownsInReach from './TownsInReach.svelte';

  let box: HTMLDivElement | undefined = $state();
  const opener = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;
  let w = $state<WhereNow | null>(null);
  let map = $state<NaMapData | null>(null);
  let err = $state('');
  let query = $state('');
  let region = $state('');
  let found = $state<Spot[]>([]);
  let finding = $state(false);
  let point = $state<Spot | null>(null);

  // Towns in reach on the map (author, 2026-11-24): blue a day's walk, green three days' walk,
  // grey by the car the household would take (the best miles per gallon), linked to it.
  let walk1 = $state<Reach | null>(null);
  let walk3 = $state<Reach | null>(null);
  let drive = $state<Reach | null>(null);
  let car = $state<Vehicle | null>(null);
  async function load() {
    try {
      w = await api.whereNow(today());
    } catch (e) {
      err = errorText(e);
      return;
    }
    if (!w.here) return;
    const here = w.here;
    const vehicles = await api.vehicles().catch(() => [] as Vehicle[]);
    car = vehicles.find((v) => v.best && v.rangeMiles) ?? vehicles.find((v) => v.rangeMiles) ?? null;
    [walk1, walk3, drive] = await Promise.all([
      api.onFoot(today(), 1).catch(() => null),
      api.onFoot(today(), 3).catch(() => null),
      car?.rangeMiles ? api.townsInReachAt(here.lat, here.lon, here.label, car.rangeMiles).catch(() => null) : Promise.resolve(null),
    ]);
  }
  function openCar() {
    close();
    go('kits');
  }
  onMount(async () => {
    load();
    api.naMap().then((m) => (map = m)).catch(() => {});
    await tick();
    box?.querySelector<HTMLElement>('h2')?.focus();
  });

  function close() {
    whereAmI.open = false;
    queueMicrotask(() => opener?.focus());
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    } else if (e.key === 'Tab' && box) {
      const f = [...box.querySelectorAll<HTMLElement>('button, input, select, summary')].filter((x) => !(x as HTMLButtonElement).disabled);
      if (!f.length) return;
      const [first, last] = [f[0], f[f.length - 1]];
      if (e.shiftKey && (document.activeElement === first || !box.contains(document.activeElement))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  async function find(e?: SubmitEvent) {
    e?.preventDefault();
    err = '';
    found = [];
    finding = true;
    try {
      found = await api.locate(query, region || null);
      announce(`${found.length} ${found.length === 1 ? 'place' : 'places'} found.`);
    } catch (x) {
      err = errorText(x);
    } finally {
      finding = false;
    }
  }
  async function use(s: Spot) {
    err = '';
    try {
      await api.setLocation($state.snapshot(s));
      found = [];
      point = null;
      query = '';
      whereAmI.changed++;
      await load();
      announce(`Where you are now: ${s.label}.`);
      queueMicrotask(() => box?.querySelector<HTMLElement>('#wai-h3')?.focus());
    } catch (x) {
      err = errorText(x);
    }
  }
  async function backHome() {
    await api.setLocation(null);
    whereAmI.changed++;
    await load();
    announce('Back home: working from the home ZIP or postal code.');
  }
  async function onpoint(lat: number, lon: number) {
    point = await api.placeAt(lat, lon).catch(() => null);
  }

  const mi = (miles: number, km: number) => `${fmt(miles, 1)} miles${w?.metricToo ? ` (${fmt(km, 1)} km)` : ''}`;
  /** Each town once, in the nearest band it falls in: a day's walk, then three days, then by car. */
  const reachMarkers = $derived.by(() => {
    const seen = new Set<string>();
    const out: { lat: number; lon: number; label: string; kind: 'walk1' | 'walk3' | 'drive' }[] = [];
    for (const [r, kind, what] of [[walk1, 'walk1', "a day's walk"], [walk3, 'walk3', "three days' walk"], [drive, 'drive', car ? `by the ${car.name}` : 'by car']] as const) {
      for (const d of r?.directions ?? []) {
        const t = d.town;
        if (!t || seen.has(`${t.name}|${t.state}`)) continue;
        seen.add(`${t.name}|${t.state}`);
        out.push({ lat: t.lat, lon: t.lon, label: `${t.name}, ${t.state}: ${what}, about ${Math.round(t.roadMiles)} road miles`, kind });
      }
    }
    return out;
  });
  const markers = $derived([
    ...reachMarkers,
    ...(w?.home ? [{ lat: w.home.lat, lon: w.home.lon, label: `Home: ${w.home.label}`, kind: 'home' as const }] : []),
    ...(w?.away && w.here ? [{ lat: w.here.lat, lon: w.here.lon, label: `Here: ${w.here.label}`, kind: 'here' as const }] : []),
    ...(point ? [{ lat: point.lat, lon: point.lon, label: point.label, kind: 'here' as const }] : []),
  ]);
</script>

<svelte:window {onkeydown} />

<div class="scrim">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="wai-h" bind:this={box}>
    <h2 id="wai-h" tabindex="-1">Where am I now</h2>
    {#if err}<p class="error" role="alert">{err}</p>{/if}
    {#if !w}
      <p role="status">Loading…</p>
    {:else}
      <section aria-labelledby="wai-h3">
        <h3 id="wai-h3" tabindex="-1">{w.away ? 'Where we are' : 'At home'}</h3>
        {#if !w.here}
          <p>No place is set yet. Set where you are below, or the home ZIP or postal code in Settings.</p>
        {:else}
          <p class="here"><strong>{w.here.label}</strong>{#if w.away && w.since} <span class="hint">(set {w.since})</span>{/if}</p>
          <dl class="facts">
            {#if w.nearest}<dt>Nearest town</dt><dd>{w.nearest.direction} ({w.nearest.label})</dd>{/if}
            {#if w.postal}<dt>Nearest ZIP or postal code</dt><dd>{w.postal[0]}{w.postal[1] > 0.5 ? `, ${fmt(w.postal[1], 1)} miles away` : ''}</dd>{/if}
            {#if w.decimal}<dt>Coordinates</dt><dd>{w.decimal}</dd>{/if}
            {#if w.dms}<dt>Degrees, minutes, seconds</dt><dd>{w.dms}</dd>{/if}
            {#if w.usng}<dt>U.S. National Grid</dt><dd>{w.usng} <span class="hint">(as on USGS topo maps; see FM 21-26 in the Library)</span></dd>{/if}
            {#if w.toHome}<dt>Home</dt><dd>{mi(w.toHome.miles, w.toHome.km)} {w.toHome.direction} in a straight line; about {fmt(w.toHome.roadMiles, 0)} miles by road</dd>{/if}
          </dl>
          {#if w.meeting.length}
            <h4>Meeting points</h4>
            <ul class="plain">
              {#each w.meeting as m (m.which)}
                <li>
                  <strong>{m.which}:</strong> {m.text}.
                  {#if m.leg}{mi(m.leg.miles, m.leg.km)} {m.leg.direction}.{:else}<span class="hint">Add a town, postal code or coordinates to it on Emergency Plans to see the distance.</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
          <h4>On foot</h4>
          <p>
            About <strong>{fmt(w.pace.milesPerDay, 1)} miles ({fmt(w.pace.kmPerDay, 0)} km) a day</strong>. {w.pace.setBy}
            <span class="hint">Source: {w.pace.basis} Rest 15 minutes after the first 45, then 10 minutes each hour.</span>
          </p>
          <TownsInReach load={() => api.onFoot(today(), 1)} button="Towns within one day's walk" />
          <TownsInReach load={() => api.onFoot(today(), 3)} button="Towns within three days' walk" />
        {/if}
        {#if w.away}<button type="button" onclick={backHome}>Back home: clear where we are</button>{/if}
      </section>

      <section aria-labelledby="set-h">
        <h3 id="set-h">Set where you are</h3>
        <form onsubmit={find} class="row">
          <div class="field grow">
            <label for="where-q">Postal code, town, coordinates or grid reference</label>
            <input id="where-q" type="text" bind:value={query} autocomplete="off" aria-describedby="where-q-h" />
            <span class="hint" id="where-q-h">For example 68007, T0A 0A0, Abee, Abee, Alberta, 41.43, -96.50, or 18S UJ 2348 0648. A phone or GPS shows coordinates with no signal.</span>
          </div>
          <button type="submit" disabled={!query.trim() || finding}>{finding ? 'Looking…' : 'Find'}</button>
        </form>
        {#if found.length}
          <ul class="plain" aria-label="Places found">
            {#each found as s, i (i)}
              <li><button type="button" onclick={() => use(s)}>Use: {s.label}</button></li>
            {/each}
          </ul>
        {/if}
        {#if map}
          <NaMap {map} {markers} {region} onregion={(id) => (region = id)} {onpoint} drive={car ? `By the ${car.name}` : ''} />
          {#if car}
            <p class="hint">Grey towns are in reach by the {car.name} ({Math.round(car.rangeMiles ?? 0)} miles on its usual fill). <button type="button" class="linkish" onclick={openCar}>Open the {car.name} on Kits › Vehicles</button></p>
          {:else if w?.here}
            <p class="hint">Add a vehicle with its miles per gallon on Kits › Vehicles to see towns in reach by car. <button type="button" class="linkish" onclick={openCar}>Open Kits › Vehicles</button></p>
          {/if}
          {#if point}
            <p>Clicked: {point.label}. <button type="button" onclick={() => use(point!)}>Use this point</button></p>
          {/if}
        {/if}
      </section>
    {/if}
    <div class="row end">
      <button type="button" onclick={close}>Close</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 4vh 1rem 1rem;
    z-index: 30;
    overflow-y: auto;
  }
  .dialog {
    background: var(--surface);
    color: var(--text);
    border: 2px solid var(--border);
    border-radius: 0.4rem;
    padding: 1rem 1.25rem 1.25rem;
    width: min(52rem, 100%);
  }
  .dialog h2 {
    margin-top: 0;
  }
  h2:focus,
  h3:focus {
    outline: none;
  }
  .here {
    font-size: 1.1rem;
  }
  .facts {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.2rem 1rem;
  }
  .facts dt {
    font-weight: 700;
  }
  .facts dd {
    margin: 0;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain li {
    margin: 0.3rem 0;
  }
  .grow {
    flex: 1;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
  }
  .end {
    justify-content: flex-end;
    margin-top: 1rem;
  }
  section {
    margin-bottom: 1rem;
  }
</style>
