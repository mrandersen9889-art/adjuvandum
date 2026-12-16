<!--
  Towns in reach (user, 2026-11-21): the farthest sizable town a vehicle can
  reach in each of 8 directions from the household's ZIP code, offline, from
  Census data (bugout/towns.rs). Each town opens its map coordinates and a link
  to the Library's map-reading manual (FM 21-26).
-->
<script lang="ts">
  import { api, errorText, type Reach, type Spot } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { openGuide } from '../stores/nav.svelte';
  import { fmt } from '../entry';

  let {
    zip = '',
    rangeMiles = 0,
    vehicle = '',
    at = null,
    load = null,
    button = '',
  }: { zip?: string; rangeMiles?: number; vehicle?: string; at?: Spot | null; load?: (() => Promise<Reach>) | null; button?: string } = $props();
  const ready = $derived(!!load || !!at || !!zip.trim());
  let r = $state<Reach | null>(null);
  let err = $state('');
  let openTown = $state<string | null>(null);

  const DIR_NAMES: Record<string, string> = { N: 'North', NE: 'Northeast', E: 'East', SE: 'Southeast', S: 'South', SW: 'Southwest', W: 'West', NW: 'Northwest' };

  async function find() {
    err = '';
    try {
      r = load ? await load() : at ? await api.townsInReachAt(at.lat, at.lon, at.label, rangeMiles) : await api.townsInReach(zip, rangeMiles);
      const n = r.directions.filter((d) => d.town).length;
      announce(`${button || vehicle}: towns in reach found in ${n} of 8 directions.`);
    } catch (e) {
      r = null;
      err = errorText(e);
    }
  }

  /** "ZIP 68102" for a ZIP; a place's own label otherwise. */
  const from = (z: string) => (/^\d{5}$/.test(z) ? `ZIP ${z}` : z);
  /** Kilometers in brackets, for places outside the U.S. (miles stay first). */
  const km = (mi: number) => ` (${fmt(mi * 1.609344, 0)} km)`;

  /** 41.26270 → 41° 15′ 46″ N */
  function dms(x: number, pos: string, neg: string): string {
    const a = Math.abs(x);
    const d = Math.floor(a);
    const m = Math.floor((a - d) * 60);
    const s = Math.round(((a - d) * 60 - m) * 60);
    return `${d}° ${m}′ ${s}″ ${x >= 0 ? pos : neg}`;
  }
</script>

<div class="reach">
  <button type="button" onclick={find} disabled={!ready}>{button || `Towns in reach of the ${vehicle}`}</button>
  {#if !ready}<span class="hint">Enter the home ZIP or postal code above first.</span>{/if}
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if r}
    {#if r.near}<p>Starting point: {r.near}{r.feet != null ? `, about ${fmt(r.feet, 0)} ft above sea level` : ''}.</p>{/if}
    {#if r.directions.every((d) => !d.town)}<p class="hint">No other town of 2,500 or more lies within this reach; you are where the Starting point line says.</p>{/if}
    <table class="data">
      <caption>From {from(r.zip)}, on {fmt(r.rangeMiles, 0)} miles of road{km(r.rangeMiles)}: the farthest town of 10,000 or more in each direction</caption>
      <thead><tr><th scope="col">Direction</th><th scope="col">Town</th><th scope="col">Size</th><th scope="col" class="num">Road miles (estimate)</th><th scope="col" class="num">Elevation (ft)</th><th scope="col" class="num">Climb from here (ft)</th><th scope="col" class="num">People</th></tr></thead>
      <tbody>
        {#each r.directions as d (d.dir)}
          {@const t = d.town}
          <tr>
            <th scope="row">{DIR_NAMES[d.dir]}</th>
            {#if t}
              {@const key = `${d.dir}:${t.name}`}
              <td>
                <button type="button" class="linkish" aria-expanded={openTown === key} onclick={() => (openTown = openTown === key ? null : key)}>{t.name}, {t.state}{t.country !== 'US' && t.country !== t.state ? `, ${t.country}` : ''}</button>{#if t.suburbOf}<span aria-hidden="true">*</span><span class="sr-only">, suburb of the {t.suburbOf} metro area</span>{/if}
                {#if t.small}<span class="hint">(under 10,000: the largest reach that way)</span>{/if}
                {#if openTown === key}
                  <div class="coords">
                    <p>
                      Map coordinates: <strong>{t.lat.toFixed(5)}, {t.lon.toFixed(5)}</strong>
                      <span class="hint">({dms(t.lat, 'N', 'S')}, {dms(t.lon, 'E', 'W')}); {fmt(t.straightMiles, 0)} miles in a straight line.</span>
                    </p>
                    <button type="button" onclick={() => openGuide(r!.mapGuideId, 'FM 21-26 Map Reading and Land Navigation')}>Read: FM 21-26 Map Reading and Land Navigation</button>
                  </div>
                {/if}
              </td>
              <td><span class="scale" aria-hidden="true">{'●'.repeat(t.size)}{'○'.repeat(4 - t.size)}</span> {t.sizeLabel}</td>
              <td class="num">{fmt(t.roadMiles, 0)}{t.country !== 'US' ? km(t.roadMiles) : ''}</td>
              <td class="num">{t.feet != null ? fmt(t.feet, 0) : '?'}</td>
              <td class="num">{t.climbFeet != null ? `${t.climbFeet > 0 ? '+' : ''}${fmt(t.climbFeet, 0)}` : '?'}<span class="sr-only">{t.climbFeet != null ? (t.climbFeet >= 0 ? ' feet up' : ' feet down') : ''}</span></td>
              <td class="num">{t.pop.toLocaleString('en-US')}</td>
            {:else}
              <td colspan="6" class="hint">No town of 2,500 or more within reach.</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if r.directions.some((d) => d.town?.suburbOf)}
      <p class="hint">* Suburb of a major metro area (500,000 people or more): {[...new Set(r.directions.map((d) => d.town?.suburbOf).filter(Boolean))].join('; ')}.</p>
    {/if}
    <p class="hint">Elevation: the center of the nearest ZIP area (Open Topo Data, SRTM); a "+" climb is uphill from the starting point, which takes more time and effort on foot. "?" outside the United States.</p>
    <p class="hint">
      Size: <span aria-hidden="true">●○○○</span> small town (2,500 to 9,999) · <span aria-hidden="true">●●○○</span> town (10,000 to 49,999) · <span aria-hidden="true">●●●○</span> city (50,000 to 249,999) · <span aria-hidden="true">●●●●</span> large city (250,000 or more).
      In a severe or long emergency, smaller towns are often close-knit and may not welcome outsiders; going where you know someone (Relationships) is safer than going where you know no one.
    </p>
    <p class="hint">
      Road miles are straight-line miles × {r.circuity} (Ballou, Rahardja and Sakai 2002, U.S. roads about 1.20 to 1.25; the higher is used so reach is not overstated). Rivers, closures and detours can add more:
      carry paper road maps. Towns and ZIP points: U.S. Census Bureau 2024 Gazetteer and Vintage 2024 population estimates; beyond the U.S., GeoNames (CC BY 4.0).
    </p>
  {/if}
</div>

<style>
  .reach {
    margin: 0.5rem 0;
  }
  .coords {
    margin: 0.35rem 0 0.5rem;
    padding: 0.4rem 0.7rem;
    border-left: 3px solid var(--border);
  }
  .scale {
    letter-spacing: 0.1em;
  }
  .coords p {
    margin: 0 0 0.35rem;
  }
</style>
