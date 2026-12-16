<!--
  Inventory › Radio (author, 2026-11-30): the frequencies around home and which our own radios can
  hear or talk on. The channel plans are built in; what is local comes from a download that happens
  only when the button is pressed (the one exception to "fully offline"). src-tauri/src/radio/mod.rs.
-->
<script lang="ts">
  import { api, errorText, type RadioView } from '../api';
  import { announce } from '../stores/announce.svelte';
  import RadioGuide from './RadioGuide.svelte';

  // How radio works (author, 2026-11-30): its own page within the tab.
  let guide = $state(false);

  let v = $state<RadioView | null>(null);
  let err = $state('');
  let busy = $state(false);
  async function load() {
    try {
      v = await api.radioView();
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  async function run(f: () => Promise<unknown>, done: string) {
    err = '';
    try {
      await f();
      announce(done);
      await load();
      return true;
    } catch (e) {
      err = errorText(e);
      return false;
    }
  }
  async function download() {
    busy = true;
    err = '';
    try {
      v = await api.radioDownload();
      announce(v.downloadNote ?? 'Downloaded.');
    } catch (e) {
      err = errorText(e);
    }
    busy = false;
  }

  // ----- radio files by stick (author, 2026-12-04): for a household with no internet -----
  let stickNote = $state('');
  async function saveToStick() {
    err = '';
    stickNote = '';
    const folder = await api.chooseFolder();
    if (!folder) return;
    busy = true;
    try {
      stickNote = await api.radioSaveToStick(folder);
      announce(stickNote);
    } catch (e) {
      err = errorText(e);
    }
    busy = false;
  }
  async function loadFromStick() {
    err = '';
    stickNote = '';
    const folder = await api.chooseFolder();
    if (!folder) return;
    busy = true;
    try {
      v = await api.radioLoadFromStick(folder);
      announce(v.downloadNote ?? 'Loaded.');
    } catch (e) {
      err = errorText(e);
    }
    busy = false;
  }

  // ----- what to show -----
  let show = $state<'all' | 'hear' | 'talk'>('all');
  let service = $state('');
  const shown = $derived(
    (v?.entries ?? []).filter((e) => (!service || e.service === service) && (show === 'all' || (show === 'hear' ? e.canHear : e.canTalk))),
  );
  const mhz = (f: number) => (f < 30 ? f.toFixed(3) : f.toFixed(4).replace(/0$/, ''));
  /** AM in kHz, as the dial reads; everything else in MHz. */
  const freq = (service: string, f: number) => (service === 'am' ? `${Math.round(f * 1000)} kHz` : service === 'fm' ? `${f.toFixed(1)} MHz` : `${mhz(f)} MHz`);
  // Broadcast stations named in the state's Emergency Alert System plan (author, 2026-11-30).
  const EAS: [string, string][] = [
    ['PEP', 'Primary Entry Point'],
    ['SP', 'State Primary'],
    ['LP-1', 'Local Primary 1'],
    ['LP-2', 'Local Primary 2'],
    ['OURS', 'We listen here first'],
  ];
  async function markEas(call: string, role: string) {
    err = '';
    try {
      v = await api.radioMarkEas(call, role || null);
      announce(role ? `${call} marked ${EAS.find((x) => x[0] === role)?.[1]}.` : `${call}: mark cleared.`);
    } catch (e) {
      err = errorText(e);
    }
  }

  // ----- our radios -----
  let gear = $state({ name: '', hears: [] as string[], talks: [] as string[], antenna: '' });
  function toggle(list: 'hears' | 'talks', k: string, on: boolean) {
    gear[list] = on ? [...new Set([...gear[list], k])] : gear[list].filter((x) => x !== k);
  }
  async function addGear() {
    if (await run(() => api.radioGearSave(null, { name: gear.name, hears: gear.hears, talks: gear.talks, antenna: gear.antenna || null }), `Added: ${gear.name}.`))
      gear = { name: '', hears: [], talks: [], antenna: '' };
  }

  // ----- our own frequencies -----
  let own = $state({ service: 'ham_vhf_uhf', freq: null as number | null, label: '', notes: '' });
  async function addOwn() {
    if (await run(() => api.radioCustomSave(own.service, own.freq ?? 0, own.label, own.notes || null), `Added: ${own.label}.`))
      own = { service: own.service, freq: null, label: '', notes: '' };
  }
  const label = (k: string) => v?.services.find((s) => s[0] === k)?.[1] ?? k;
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if guide}
  <RadioGuide onclose={() => (guide = false)} />
{:else if v}
  <section class="card" aria-labelledby="rd-h">
    <h2 id="rd-h">Radio</h2>
    <p><button type="button" onclick={() => (guide = true)}>How radio works: frequencies, antennas, repeaters, safety</button></p>
    <p class="hint">
      Frequencies around home, and which ones your own radios can hear or talk on. The channel plans are built in. What is local (the weather radio
      transmitters, AM and FM stations, and airports near {v.home ?? 'home'}) comes from a download you start here.
    </p>
    <div class="dl">
      <button type="button" class="primary" disabled={busy} onclick={download}>{busy ? 'Downloading…' : 'Download radio data for this address'}</button>
      <p class="hint">
        Uses the internet only when pressed: about 26 MB from weather.gov (NOAA Weather Radio), the FCC (AM and FM stations; both U.S. government) and OurAirports (public domain). Only
        what is near home is kept. {v.downloadedOn ? `Last downloaded ${v.downloadedOn}. ${v.downloadNote ?? ''}` : 'Not downloaded yet.'} Download again when you
        move.
      </p>
    </div>
    <details class="stick">
      <summary>No internet on this computer? Bring the radio files on a stick</summary>
      <ol>
        <li>
          On any computer <strong>with</strong> internet and Adjuvandum (a friend's will do), put in a USB stick, then
          <button type="button" disabled={busy} onclick={saveToStick}>Save radio files to a stick</button>
          and choose the stick. It saves the public lists for the whole country (about 26 MB); nothing about either household goes on it.
        </li>
        <li>
          Bring the stick here, then
          <button type="button" disabled={busy} onclick={loadFromStick}>Load radio files from a stick</button>
          and choose the stick. Only what is near this home is kept, just as with a download.
        </li>
      </ol>
      {#if stickNote}<p role="status">{stickNote}</p>{/if}
    </details>
    {#if v.counties.length}
      <label class="field county">
        <span>Your county (for your weather radio's SAME code)</span>
        <select value={v.county?.same ?? ''} onchange={(e) => run(() => api.radioSetCounty(e.currentTarget.value), 'County set.')}>
          <option value="">Choose…</option>
          {#each v.counties as c (c.same)}<option value={c.same}>{c.county}</option>{/each}
        </select>
      </label>
      {#if v.county}
        <p class="same">Set your weather radio to <strong>SAME {v.county.same}</strong> ({v.county.county}), so it sounds only for alerts here. Covered by: {v.county.transmitters}.</p>
      {/if}
    {/if}
  </section>

  <section class="card" aria-labelledby="rd-gear">
    <h2 id="rd-gear">Our radios</h2>
    {#if v.gear.length === 0}<p class="hint">Add your radios to see which frequencies you can hear and talk on.</p>{/if}
    <ul class="gear">
      {#each v.gear as g (g.id)}
        <li>
          <strong>{g.name}</strong>
          <span class="hint">{g.talks.length ? `talks on ${g.talks.map(label).join(', ')}` : ''}{g.talks.length && g.hears.length ? '; ' : ''}{g.hears.length ? `hears ${g.hears.map(label).join(', ')}` : ''}{g.antenna ? ` · ${g.antenna}` : ''}</span>
          <button type="button" class="linkish" onclick={() => run(() => api.radioGearDelete(g.id), `Removed: ${g.name}.`)} aria-label={`Remove ${g.name}`}>Remove</button>
        </li>
      {/each}
    </ul>
    <form onsubmit={(e) => { e.preventDefault(); addGear(); }} aria-label="Add a radio">
      <label class="field"><span>Radio</span><input bind:value={gear.name} placeholder="GMRS handhelds" required /></label>
      <fieldset>
        <legend>What it covers (talk includes hear)</legend>
        <table class="svc">
          <thead><tr><th scope="col">Service</th><th scope="col">Hears</th><th scope="col">Talks</th></tr></thead>
          <tbody>
            {#each v.services as [k, l] (k)}
              <tr>
                <th scope="row">{l}</th>
                <td><input type="checkbox" aria-label={`${l}: hears`} checked={gear.hears.includes(k)} onchange={(e) => toggle('hears', k, e.currentTarget.checked)} /></td>
                <td><input type="checkbox" aria-label={`${l}: talks`} checked={gear.talks.includes(k)} onchange={(e) => toggle('talks', k, e.currentTarget.checked)} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </fieldset>
      <label class="field"><span>Antenna (optional)</span><input bind:value={gear.antenna} placeholder="Stock whip; mag-mount on the truck" /></label>
      <button type="submit">Add the radio</button>
    </form>
  </section>

  <section class="card" aria-labelledby="rd-freq">
    <h2 id="rd-freq">Frequencies</h2>
    <div class="row filters">
      <label class="field">
        <span>Show</span>
        <select bind:value={show}>
          <option value="all">All</option>
          <option value="hear">Ones our radios can hear</option>
          <option value="talk">Ones our radios can talk on</option>
        </select>
      </label>
      <label class="field">
        <span>Service</span>
        <select bind:value={service}>
          <option value="">All services</option>
          {#each v.services as [k, l] (k)}<option value={k}>{l}</option>{/each}
        </select>
      </label>
    </div>
    {#if service}<p class="hint">{v.services.find((s) => s[0] === service)?.[2]}</p>{/if}
    {#if service === 'am' || service === 'fm' || !service}
      <details class="eas-help">
        <summary>The Emergency Alert System on AM and FM</summary>
        <p>
          Every licensed AM and FM station passes on Emergency Alert System alerts. Your state's EAS plan names a few stations the others listen to:
          the <strong>Local Primary</strong> stations (LP-1, and LP-2 as its backup) for your area, a <strong>State Primary</strong>, and the
          <strong>Primary Entry Point</strong> stations, which carry national alerts first and are built to stay on the air. Ask a local station or
          your county emergency manager which they are, then mark them in the list with <strong>EAS role</strong>. Marks are kept when you download again.
        </p>
        <p>
          At night, AM signals bounce off the sky: the strongest stations (<strong>class A</strong>, 50 kW) can be heard hundreds of miles away when
          local stations are off the air. They are in the list too, farther out.
        </p>
      </details>
    {/if}
    <table>
      <caption class="sr-only">Frequencies</caption>
      <thead><tr><th scope="col">Service</th><th scope="col">Channel or station</th><th scope="col">Frequency</th><th scope="col">What it is for</th><th scope="col">Miles</th><th scope="col">Us</th></tr></thead>
      <tbody>
        {#each shown as e, i (`${e.source}-${e.service}-${e.channel}-${e.freqMhz}-${i}`)}
          <tr class={e.source}>
            <td>{e.serviceLabel}</td>
            <td>{e.channel}{#if e.source === 'ours'}<span class="tag"> OURS</span>{/if}</td>
            <td class="num">{freq(e.service, e.freqMhz)}</td>
            <td>
              {e.purpose}{#if e.notes}<span class="hint"> · {e.notes}</span>{/if}
              {#if (e.service === 'am' || e.service === 'fm') && e.source === 'local'}
                {#if e.eas}<span class="tag"> EAS: {EAS.find((x) => x[0] === e.eas)?.[1] ?? e.eas}</span>{/if}
                <select class="eas" value={e.eas ?? ''} onchange={(ev) => markEas(e.channel, ev.currentTarget.value)} aria-label={`Emergency Alert System role of ${e.channel}`}>
                  <option value="">EAS role…</option>
                  {#each EAS as [k, l] (k)}<option value={k}>{l}</option>{/each}
                </select>
              {/if}
            </td>
            <td class="num">{e.distanceMi ?? ''}</td>
            <td>{e.canTalk ? 'Talk' : e.canHear ? 'Hear' : '—'}{#if e.customId}{' '}<button type="button" class="linkish" onclick={() => run(() => api.radioCustomDelete(e.customId!), 'Removed.')} aria-label={`Remove ${e.purpose}`}>Remove</button>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if shown.length === 0}<p>Nothing to show: add radios above, or choose All.</p>{/if}
    <form class="row" onsubmit={(e) => { e.preventDefault(); addOwn(); }} aria-label="Add a frequency we know">
      <label class="field">
        <span>Service</span>
        <select bind:value={own.service}>{#each v.services as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
      </label>
      <label class="field"><span>MHz</span><input type="number" step="any" min="0" bind:value={own.freq} required /></label>
      <label class="field"><span>What it is</span><input bind:value={own.label} placeholder="County ARES repeater" required /></label>
      <label class="field"><span>Offset, tone, net times (optional)</span><input bind:value={own.notes} /></label>
      <button type="submit">Add a frequency we know</button>
    </form>
    <p class="hint">Talking on ham bands needs an FCC amateur license; GMRS needs a GMRS license (no test). Listening needs none.</p>
  </section>
{/if}

<style>
  .stick {
    margin: 0.5rem 0 1rem;
  }
  .stick ol {
    margin: 0.5rem 0;
  }
  .stick li {
    margin-bottom: 0.5rem;
  }
  .dl {
    margin: 0.5rem 0;
  }
  .same {
    font-size: 1.1rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    max-width: 24rem;
    margin: 0.2rem 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: end;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    margin: 0.4rem 0;
  }
  th,
  td {
    text-align: left;
    padding: 0.25rem 0.4rem;
    border-bottom: 1px solid var(--divider);
    vertical-align: top;
  }
  .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  tr.local td:first-child,
  tr.ours td:first-child {
    font-weight: 600;
  }
  .svc {
    width: auto;
  }
  .gear {
    list-style: none;
    padding: 0;
  }
  .tag {
    font-size: 0.75rem;
    font-weight: 700;
    color: var(--accent);
  }
</style>
