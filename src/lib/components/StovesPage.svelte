<!--
  Inventory › Fuel & Heating (author, 2026-12-10: "a 'one stop shop' for this subject ... If it needs a fuel source
  to generate some matter of heating, it belongs here").

  Three tabs, as in the author's slide "Fuel and Burner Format" (2026-12-13), like Village and Barter:
  1. Fuel            ─► every fuel on hand, from Inventory or added here (it becomes an Inventory product too);
                        the sourced fuel table, add-on packs and sources folded away
  2. Burners         ─► every stove, heater, light and engine, from Inventory or added here (stored until step 3);
                        what the safety sources say, and altitude, folded away
  3. Stock and Use   ─► each burner combined with one fuel at a time, where it runs and its setting (Low, Medium
                        or High; Medium the middle of the maker's two), checked for safety and allowability (an
                        unsafe combination is refused, every time, and kept only after two acknowledgments);
                        In use or Stored and how long a day; days at each setting; a container used up; and what
                        it all adds up to, one line per fuel. Only this step flows into Readiness.
  Fuel kept for leaving is set on each vehicle in Kits (author, 2026-12-13: leaving fuel goes to Bug Out).
  The arithmetic lives in src-tauri/src/inventory/stoves.rs and fuel.rs.
-->
<script module lang="ts">
  export type FuelTab = 'fuel' | 'burners' | 'use';
</script>

<script lang="ts">
  import { api, errorText, today, UNSAFE_REFUSED, type BurnerPlace, type LocationRow, type PackPreview, type SafetyVerdict, type Stove, type StoveRow, type StovesView } from '../api';
  import { go, openProduct } from '../stores/nav.svelte';
  import SafetyLines from './SafetyLines.svelte';
  import { announce } from '../stores/announce.svelte';
  import StoveFacts from './StoveFacts.svelte';
  import FuelPlanner from './FuelPlanner.svelte';
  import { amountIn, fmt, perHour } from '../fuelMath';
  import type { BurnerPurpose, FuelDevice } from '../api';

  let { onchanged, tab, ontab }: { onchanged: () => void; tab: FuelTab; ontab: (t: FuelTab, focusId?: string) => void } = $props();

  let v = $state<StovesView | null>(null);
  let err = $state('');
  async function load() {
    try {
      v = await api.stovesView();
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const GROUPS = [
    ['standard', 'Standard stoves and fuels'],
    ['lesser', 'Lesser-known'],
    ['homestead', 'Survivalist and homestead fuels'],
  ] as const;
  let show = $state<'all' | StoveRow['group']>('all');
  const shown = $derived(v?.rows.filter((r) => show === 'all' || r.group === show) ?? []);

  // ----- adding a stove -----
  const EMPTY = () => ({
    purpose: 'cook' as BurnerPurpose, name: '', rowId: '', notes: '', deviceId: '', setting: '', btu: null as number | null,
  });
  let add = $state(EMPTY());
  const PURPOSES: [BurnerPurpose, string, string][] = [
    ['cook', 'Cooking', 'stove'],
    ['heat', 'Heating', 'heater'],
    ['light', 'Lighting', 'light'],
  ];
  const word = (p: BurnerPurpose) => PURPOSES.find((x) => x[0] === p)![2];
  const cooking = $derived(add.purpose === 'cook');
  const deviceChoices = $derived(v?.devices.filter((d) => d.use === add.purpose) ?? []);
  const device = $derived(v?.devices.find((d) => d.id === add.deviceId) ?? null);
  /** A burner from the list of common ones (author, 2026-12-08): fills the fuel and the name; the app works out its rate. */
  function pickDevice(id: string) {
    add.deviceId = id;
    const d = v?.devices.find((x) => x.id === id);
    if (!d) { add.setting = ''; return; }
    add.rowId = d.row;
    add.name = d.name.replace(/ \(.*\)$/, '');
    add.setting = [...d.settings].sort((a, b) => (b.btuPerHour ?? b.fuelPerHour?.amount ?? 0) - (a.btuPerHour ?? a.fuelPerHour?.amount ?? 0))[0]?.name ?? '';
    announce(`${d.name}. Its figures come from the list.`);
  }
  const pick = $derived(v?.rows.find((r) => r.id === add.rowId));
  /** "Make it one of our stoves" on a table row: fills the Add a stove form and moves there. */
  function useRow(r: StoveRow) {
    add.purpose = 'cook';
    add.deviceId = '';
    add.rowId = r.id;
    if (!add.name) add.name = r.name;
    ontab('burners', 'st-add-name');
    announce(`${r.name} chosen in Add a stove, heater or light, on 2. Burners. Press Add the stove.`);
  }
  /** The burner just added on 2. Burners, which waits for step 3. */
  let added = $state<string | null>(null);
  const input = () => ({
    name: add.name, rowId: add.rowId, purpose: add.purpose, fuelPerMeal: null, fuelPerHour: null, minutesPerDay: null,
    fuelUnit: null, btuPerHour: cooking || device ? null : add.btu || null, hoursPerDay: null,
    deviceId: add.deviceId || null, setting: add.setting || null, notes: add.notes || null, place: null, acceptRisk: false, startStored: true,
  });
  async function saveStove() {
    err = '';
    try {
      await api.burnerAdd(input(), today());
      added = add.name;
      announce(`Added: ${add.name}, ${word(add.purpose)}. It is an Inventory product too, stored until you combine it with its fuel in 3. Stock and Use.`);
      add = EMPTY();
      await load();
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }

  // ----- 3. Stock and Use: each burner with one fuel, where it runs and its setting (author, 2026-12-13) -----
  type Combo = { rowId: string; place: BurnerPlace | ''; setting: string };
  let combo = $state<Record<string, Combo>>({});
  const comboOf = (s: Stove): Combo => combo[s.id] ?? { rowId: s.rowId, place: (s.place ?? '') as BurnerPlace | '', setting: s.setting ?? '' };
  /** The safety verdict of the combination being changed, live, before it is saved. */
  let live = $state<Record<string, SafetyVerdict | null>>({});
  function editCombo(s: Stove, patch: Partial<Combo>) {
    const c = { ...comboOf(s), ...patch };
    combo[s.id] = c;
    const fuel = v?.fuelChoices.find(([id]) => id === c.rowId)?.[2] ?? null;
    api.burnerSafety({ purpose: s.purpose, fuel, row: c.rowId, device: s.deviceId, place: (c.place || null) as BurnerPlace | null })
      .then((x) => (live[s.id] = x))
      .catch(() => (live[s.id] = null));
  }
  const dirty = (s: Stove) => {
    const c = combo[s.id];
    return !!c && (c.rowId !== s.rowId || c.place !== (s.place ?? '') || c.setting !== (s.setting ?? ''));
  };
  /** A burner of the list burns only its maker's fuel; any other burner can be combined with any fuel of its use. */
  const choicesFor = (s: Stove) => (v?.fuelChoices ?? []).filter(([, , f]) => (s.deviceId ? f === s.fuelType : s.purpose === 'cook' || f != null));
  /**
   * Unsafe (author, 2026-12-10): refused with a warning every time; kept only when the household acknowledges the
   * risk in a second prompt. One burner's prompt at a time.
   */
  let prompt = $state<{ id: string; step: 1 | 2; verdict: SafetyVerdict } | null>(null);
  let acknowledged = $state(false);
  function openPrompt(id: string, step: 1 | 2, verdict: SafetyVerdict) {
    prompt = { id, step, verdict };
    acknowledged = false;
    setTimeout(() => document.getElementById(step === 1 ? `st-warn-${id}` : `st-ack-${id}`)?.focus(), 0);
  }
  function dontSave(s: Stove) {
    prompt = null;
    acknowledged = false;
    announce('Not saved. Change the fuel or where it runs.');
    document.getElementById(`st-place-${s.id}-0`)?.focus();
  }
  const lineDays = (fuel: string | null) => v?.lines.find((l) => l.fuelType === fuel)?.days;
  async function saveCombo(s: Stove, acceptRisk = false) {
    err = '';
    changed = null;
    const c = comboOf(s);
    if (!c.place) {
      changed = { id: s.id, text: 'Choose where it runs: its safe use depends on it.', bad: true };
      document.getElementById(`st-place-${s.id}-0`)?.focus();
      return;
    }
    const before = lineDays(s.fuelType);
    try {
      await api.burnerCombine(s.id, c.rowId, c.place, c.setting || null, acceptRisk);
      delete combo[s.id];
      prompt = null;
      await load();
      const now = v?.stoves.find((x) => x.id === s.id);
      const fuel = now?.fuelType ?? null;
      const after = lineDays(fuel);
      const effect = !now?.stored && fuel ? (before === after ? ` ${fuel} still lasts ${daysWord(after)}.` : ` ${fuel} now lasts ${daysWord(after)} (was ${daysWord(before)}).`) : ' It is stored: mark it In use to count it.';
      changed = { id: s.id, text: `Saved. ${s.name} with ${now?.rowName ?? 'its fuel'}${c.setting ? `, ${c.setting.toLowerCase()}` : ''}.${effect}${acceptRisk ? ' Marked unsafe in red wherever it is counted.' : ''}` };
      announce(changed.text);
      onchanged();
    } catch (e) {
      if (String(e).includes(UNSAFE_REFUSED)) openPrompt(s.id, 1, live[s.id] ?? s.safety);
      else err = errorText(e);
    }
  }
  // A container used up (author, 2026-12-13: "switch out or exhaust the fuel source at step 3").
  let usePick = $state<Record<string, string>>({});
  const containersFor = (s: Stove) => (v?.fuel ?? []).filter((c) => c.fuelType && c.fuelType === s.fuelType && c.containers >= 1);
  async function usedUp(s: Stove) {
    err = '';
    const pid = usePick[s.id] || containersFor(s)[0]?.productId;
    const c = v?.fuel.find((x) => x.productId === pid);
    if (!pid || !c) return;
    const before = lineDays(s.fuelType);
    try {
      await api.reduceStock(pid, 1, 'used', today(), null, `Used up on ${s.name}`);
      await load();
      const after = lineDays(s.fuelType);
      changed = { id: s.id, text: `One ${c.name} used up on ${s.name}: taken out of Inventory. ${s.fuelType} now lasts ${daysWord(after)} (was ${daysWord(before)}).` };
      announce(changed.text);
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }

  // ----- 1. Fuel: added here, it is an Inventory product too (author, 2026-12-13: "in either directions") -----
  const NEW_FUEL = () => ({ name: '', fuelType: '', amount: null as number | null, unit: '', containers: 1 as number | null, locationId: '' });
  let fuelNew = $state(NEW_FUEL());
  let fuelErr = $state('');
  let locations = $state<LocationRow[]>([]);
  api.locations().then((l) => (locations = l)).catch(() => {});
  const fuelTypes = $derived([...new Set((v?.fuelChoices ?? []).map(([, , f]) => f).filter((f): f is string => !!f))].sort());
  const fuelUnits = $derived.by(() => {
    const fam = v?.rows.find((r) => r.fuelType === fuelNew.fuelType)?.unitFamily;
    return fam === 'volume' ? (v?.volumeUnits ?? []) : fam === 'weight' ? (v?.weightUnits ?? []) : [];
  });
  async function addFuel(e: Event) {
    e.preventDefault();
    fuelErr = '';
    try {
      await api.fuelAdd({ name: fuelNew.name, fuelType: fuelNew.fuelType, amount: Number(fuelNew.amount), unit: fuelNew.unit, containers: Number(fuelNew.containers), locationId: fuelNew.locationId || null }, today());
      announce(`Added: ${fuelNew.containers} × ${fuelNew.name}. It is an Inventory product too.`);
      fuelNew = NEW_FUEL();
      await load();
      onchanged();
    } catch (e2) {
      fuelErr = errorText(e2);
    }
  }
  const PLACE_ORDER: BurnerPlace[] = ['indoors', 'vented', 'outdoors'];
  const ENGINE_KIND = { generator: 'Generator', engine: 'Small engine', vehicle: 'Vehicle' } as const;
  // ----- altitude (author, 2026-12-08: "use the Zip Code to figure for the relative altitude") -----
  let ownFeet = $state<number | null>(null);
  $effect(() => { if (v?.altitude?.own) ownFeet = v.altitude.feet; });
  async function saveFeet() {
    err = '';
    try {
      await api.stovesSetElevation(ownFeet == null || Number.isNaN(ownFeet) ? null : ownFeet);
      announce(ownFeet == null ? 'Using the elevation of your ZIP area.' : `Using your own elevation, ${ownFeet} feet.`);
      await load();
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }
  // ----- add-on packs (author, 2026-12-07) -----
  let packFile = $state<string | null>(null);
  let packPreview = $state<PackPreview | null>(null);
  let packErr = $state('');
  let confirmRemove = $state<string | null>(null);
  async function choosePack() {
    packErr = '';
    const path = await api.chooseAddonFile().catch(() => null);
    if (!path) return;
    try {
      packPreview = await api.addonPreview(path);
      packFile = path;
      announce(packPreview.problems.length ? `The pack has ${packPreview.problems.length} problem${packPreview.problems.length === 1 ? '' : 's'} and can't be added.` : `Pack checked: ${packPreview.pack?.name}. Add it or cancel.`);
    } catch (e) {
      packErr = errorText(e);
    }
  }
  async function addPack() {
    if (!packFile || !packPreview?.pack) return;
    try {
      const p = await api.addonAdd(packFile, packPreview.pack.sha256);
      announce(`Pack added: ${p.name}, ${p.rowNames.length} row${p.rowNames.length === 1 ? '' : 's'}.`);
      packFile = null;
      packPreview = null;
      await load();
      onchanged();
    } catch (e) {
      packErr = errorText(e);
    }
  }
  async function removePack(id: string, name: string) {
    try {
      await api.addonRemove(id);
      confirmRemove = null;
      announce(`Pack removed: ${name}.`);
      await load();
      onchanged();
    } catch (e) {
      packErr = errorText(e);
    }
  }

  // ----- In use or Stored, and how long a day (author, 2026-12-10) -----
  let use = $state<Record<string, { stored: boolean; amount: number | null }>>({});
  /** What the last change did, shown under that burner (author, 2026-12-11: "hard to tell if my adjustment made any difference"). */
  let changed = $state<{ id: string; text: string; bad?: boolean } | null>(null);
  const daysWord = (n: number | null | undefined) => (n == null ? 'not measured' : `${Math.floor(n)} day${Math.floor(n) === 1 ? '' : 's'}`);
  async function setUse(s: Stove, stored: boolean, amount: number | null) {
    err = '';
    changed = null;
    if (!stored && !s.place) {
      changed = { id: s.id, text: 'First choose where it runs and press Save the combination: its safe use depends on it.', bad: true };
      return;
    }
    use[s.id] = { stored, amount };
    const fuel = s.fuelType;
    const before = v?.lines.find((l) => l.fuelType === fuel)?.days;
    try {
      await api.burnerSetUse(s.id, stored, s.purpose === 'cook' ? amount : null, s.purpose === 'cook' ? null : amount);
      await load();
      delete use[s.id];
      const after = v?.lines.find((l) => l.fuelType === fuel)?.days;
      const what = stored ? `${s.name}: stored, not counted.` : `${s.name}: in use${amount != null ? `, ${amount} ${s.purpose === 'cook' ? 'minutes' : 'hours'} a day` : ''}.`;
      const effect = fuel
        ? before === after
          ? ` ${fuel} still lasts ${daysWord(after)}.`
          : ` ${fuel} now lasts ${daysWord(after)} (was ${daysWord(before)}).`
        : '';
      changed = { id: s.id, text: `Saved. ${what}${effect} Readiness counts the same figures.` };
      announce(changed.text);
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }

  async function removeStove(id: string, name: string) {
    try {
      await api.stoveDelete(id);
      announce(`Removed: ${name}.`);
      await load();
      onchanged();
    } catch (e) {
      err = errorText(e);
    }
  }
</script>

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if v}
  {#if tab === 'fuel'}
    <!-- 1. Fuel (author's slide, 2026-12-13): "All Fuel Sources and Related Information about Fuel Safety and Formulas". -->
    <section class="card" aria-labelledby="st-fuel-h">
      <h2 id="st-fuel-h" tabindex="-1">1. Fuel: what you have</h2>
      <p class="hint">Every fuel in Inventory shows here, and fuel added here goes into Inventory. How long it lasts is worked out in 3. Stock and Use.</p>
      {#if v.fuel.length}
        <ul class="plain burners">
          {#each v.fuel as c (c.productId)}
            <li>
              <strong>{c.name}</strong>
              <span class="hint">{c.fuelType ?? 'fuel type not chosen'} · {fmt(c.containers)} on hand{#if c.amount} · each {fmt(c.amount)} {c.unit}{/if}{#if c.btuEach} · about {fmt(c.btuEach)} Btu each{/if}</span>
              {#if !c.fuelType || !c.amount}<p class="hint">{c.how}</p>{/if}
              <button type="button" class="linkish" onclick={() => openProduct(c.productId)} aria-label={`Open ${c.name} in Inventory`}>Open the product</button>
            </li>
          {/each}
        </ul>
      {:else}
        <p>No fuel yet. Add the first one below.</p>
      {/if}
      <form class="grid add" aria-labelledby="st-fuel-add-h" onsubmit={addFuel}>
        <h3 id="st-fuel-add-h">Add fuel</h3>
        <label class="field"><span>Name, as on its label</span><input bind:value={fuelNew.name} placeholder="1-lb propane cylinder" /></label>
        <label class="field">
          <span>Fuel type</span>
          <select value={fuelNew.fuelType} onchange={(e) => { fuelNew.fuelType = e.currentTarget.value; fuelNew.unit = ''; }}>
            <option value="">Choose…</option>
            {#each fuelTypes as f (f)}<option value={f}>{f}</option>{/each}
          </select>
        </label>
        <label class="field"><span>Fuel in each container</span><input type="number" min="0" step="any" bind:value={fuelNew.amount} aria-describedby="st-fuel-amt-h" /></label>
        <label class="field">
          <span>Measured in</span>
          <select bind:value={fuelNew.unit} disabled={!fuelUnits.length}>
            <option value="">{fuelUnits.length ? 'Choose…' : 'Choose the fuel type first'}</option>
            {#each fuelUnits as u (u)}<option value={u}>{u}</option>{/each}
          </select>
        </label>
        <label class="field"><span>How many containers</span><input type="number" min="0" step="any" bind:value={fuelNew.containers} /></label>
        <label class="field">
          <span>Where it is kept</span>
          <select bind:value={fuelNew.locationId}>
            <option value="">No place set</option>
            {#each locations as l (l.id)}<option value={l.id}>{l.path}</option>{/each}
          </select>
        </label>
        <p class="hint" id="st-fuel-amt-h">As printed on it: 16.4 oz for a 1-lb propane cylinder, 5 gal for a 5-gallon can. Nobody measures a burn rate: the app knows it.</p>
        {#if fuelErr}<p class="error" role="alert">{fuelErr}</p>{/if}
        <button type="submit" class="primary">Add the fuel</button>
      </form>
      {#if v.trees.some((t) => t.reserve > 0)}
        <p class="hint">
          Fuel kept for leaving ({v.trees.filter((t) => t.reserve > 0).map((t) => `${fmt(t.reserve)} ${t.unit} of ${t.fuelType.toLowerCase()}`).join(', ')}) is set on each vehicle in Kits, and left out of what lasts here.
          <button type="button" class="linkish" onclick={() => go('kits')}>Open Kits ›</button>
        </p>
      {/if}
      <p><button type="button" onclick={() => ontab('burners')}>Next: 2. Burners ›</button></p>
    </section>

    <details class="card fold" aria-labelledby="st-ref-h">
      <summary><h2 id="st-ref-h">About fuels: the table, add-on packs and sources</h2></summary>
      <p class="hint">The sourced table of stoves and fuels behind every figure, add-on packs, and every source.</p>
      <div role="group" aria-labelledby="st-table-h">
        <h3 id="st-table-h">The table</h3>
        <p class="hint">Figures from named sources only, each marked with who said it; a missing line means no named source gave a figure. Open a row for the full details.</p>
        <div class="row" role="group" aria-label="Which fuels">
          <button type="button" aria-pressed={show === 'all'} onclick={() => (show = 'all')}>All</button>
          {#each GROUPS as [g, label] (g)}<button type="button" aria-pressed={show === g} onclick={() => (show = g)}>{label}</button>{/each}
        </div>
        {#each shown as r (r.id)}
          <details class="fuel">
            <summary><strong>{r.name}</strong> <span class="hint">{GROUPS.find(([g]) => g === r.group)?.[1]}{r.pack ? ` · from the pack “${r.pack}”` : ''}</span></summary>
            <StoveFacts {r} sources={v.sources} />
            <button type="button" onclick={() => useRow(r)}>Make it one of our stoves</button>
          </details>
        {/each}
      </div>

      <div role="group" aria-labelledby="st-packs-h">
        <h3 id="st-packs-h">Add-on packs</h3>
        <p class="hint">
          More stove and fuel rows, made by other people and shared as a file (on a stick, or from the project's GitHub page). A pack is data only, never a program. The app
          checks that every figure names its source, that every row says what its source says about indoor use, and that its fuel is one the product form knows; it cannot
          check that the figures are true, so read who made it and where its figures come from. A pack is kept inside your encrypted data and goes with your backups.
        </p>
        {#if v.packs.length}
          <ul class="plain">
            {#each v.packs as p (p.id)}
              <li>
                <strong>{p.name}</strong> <span class="hint">version {p.version} · by {p.author} · {p.rowNames.length} row{p.rowNames.length === 1 ? '' : 's'}</span>
                {#if p.about}<br /><span class="hint">{p.about}</span>{/if}
                <br /><span class="hint">Its rows are in The table above, marked “from the pack”: open one and press Make it one of our stoves.</span>
                <br /><span class="hint sha">SHA-256 {p.sha256}</span>
                {#if confirmRemove === p.id}
                  <p role="alert">
                    Remove {p.name}? Its rows leave the table.{#if p.usedBy.length} These stoves use one and will lose its figures: {p.usedBy.join(', ')}.{/if}
                  </p>
                  <button type="button" onclick={() => removePack(p.id, p.name)}>Yes, remove the pack</button>
                  <button type="button" onclick={() => (confirmRemove = null)}>Keep it</button>
                {:else}
                  <button type="button" class="linkish" onclick={() => (confirmRemove = p.id)} aria-label={`Remove the pack ${p.name}`}>Remove</button>
                {/if}
              </li>
            {/each}
          </ul>
        {:else}
          <p>No packs added.</p>
        {/if}
        {#if packPreview}
          <div class="preview" role="group" aria-label="The pack you chose">
            {#if packPreview.pack}
              <p>
                <strong>{packPreview.pack.name}</strong> <span class="hint">version {packPreview.pack.version} · by {packPreview.pack.author}</span>
                {#if packPreview.replaces}<br /><span>It replaces version {packPreview.replaces} of the same pack, already added.</span>{/if}
              </p>
              {#if packPreview.pack.about}<p class="hint">{packPreview.pack.about}</p>{/if}
              <p class="hint">Rows: {packPreview.pack.rowNames.join('; ')}</p>
              <p class="hint sha">SHA-256 {packPreview.pack.sha256}. If the pack's maker published this number, they should match.</p>
            {/if}
            {#if packPreview.problems.length}
              <p class="error">It can't be added:</p>
              <ul class="error-list">{#each packPreview.problems as pr, i (i)}<li class="error">{pr}</li>{/each}</ul>
              <button type="button" onclick={() => (packPreview = null)}>Close</button>
            {:else}
              <button type="button" class="primary" onclick={addPack}>Add this pack</button>
              <button type="button" onclick={() => (packPreview = null)}>Cancel</button>
            {/if}
          </div>
        {:else}
          <button type="button" onclick={choosePack}>Add a pack from a file…</button>
        {/if}
        {#if packErr}<p class="error" role="alert">{packErr}</p>{/if}
      </div>
      <h3 id="st-src-h">Sources</h3>
      <ul class="plain">
        {#each Object.entries(v.sources) as [k, s] (k)}
          <li><strong>{s.publisher}</strong>: {s.title}. <span class="hint">{s.url}, read {s.read}{k.includes('/') ? ` · from the pack “${v.packs.find((p) => k.startsWith(`${p.id}/`))?.name ?? k.split('/')[0]}”` : ''}</span></li>
        {/each}
      </ul>
    </details>
  {:else if tab === 'burners'}
    <!-- 2. Burners (author's slide): "All Burner Sources and Related Information about Burner Safety and Formulas". -->
    <section class="card" aria-labelledby="st-ours-h">
      <h2 id="st-ours-h" tabindex="-1">2. Burners: what burns it</h2>
      <p class="hint">Every stove, heater and light in Inventory shows here, and one added here goes into Inventory. Each is combined with its fuel, where it runs and how long a day in 3. Stock and Use.</p>
      {#if v.stoves.length}
        <ul class="plain burners">
          {#each v.stoves as s (s.id)}
            <li class:stored={s.stored}>
              <strong>{s.name}</strong>
              <span class="hint">{PURPOSES.find((p) => p[0] === s.purpose)?.[1]} · {s.fuelType ?? s.rowName}</span>
              {#if s.productId}
                <button type="button" class="linkish" onclick={() => openProduct(s.productId!)} aria-label={`Open ${s.name} in Inventory`}>Open the product</button>
              {:else}
                <button type="button" class="linkish" onclick={() => removeStove(s.id, s.name)} aria-label={`Remove ${s.name}`}>Remove</button>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p>None yet. Add the first one below.</p>
      {/if}
      <form class="grid add" aria-labelledby="st-add-h" onsubmit={(e) => { e.preventDefault(); saveStove(); }}>
        <h3 id="st-add-h" tabindex="-1">Add a stove, heater or light</h3>
        <fieldset class="step">
          <legend>1. What are you adding?</legend>
          <div class="row" role="radiogroup" aria-label="What are you adding?">
            {#each PURPOSES as [p, label, w] (p)}
              <label class="choice"><input type="radio" name="st-purpose" checked={add.purpose === p} onchange={() => { add.purpose = p; add.deviceId = ''; add.setting = ''; }} /> A {w} <span class="hint">({label.toLowerCase()})</span></label>
            {/each}
          </div>
        </fieldset>
        <fieldset class="step">
          <legend>2. Which one is it?</legend>
          <label class="field">
            <span>From the list of common {word(add.purpose)}s</span>
            <select value={add.deviceId} onchange={(e) => pickDevice(e.currentTarget.value)}>
              <option value="">Not on the list</option>
              {#each deviceChoices as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
            </select>
          </label>
          {#if device}
            <div class="table-est" role="group" aria-label={`${device.name}: what a named source says`}>
              <ul class="plain">
                {#each device.said as x, i (i)}<li>{x.text} <cite>({v.sources[x.source]?.publisher ?? x.source})</cite></li>{/each}
                {#if device.fill}<li>{device.fill.text} <cite>({v.sources[device.fill.source]?.publisher ?? device.fill.source})</cite></li>{/if}
                {#if device.indoor}<li>Indoors: {device.indoor.text} <cite>({v.sources[device.indoor.source]?.publisher ?? device.indoor.source})</cite></li>{/if}
                {#if device.altitude}<li>{device.altitude.text} <cite>({v.sources[device.altitude.source]?.publisher ?? device.altitude.source})</cite></li>{/if}
              </ul>
            </div>
          {:else}
            <label class="field">
              <span>{cooking ? 'Stove and fuel' : 'Fuel it burns'}</span>
              <select bind:value={add.rowId} required>
                <option value="">Choose…</option>
                {#each GROUPS as [g, label] (g)}
                  <optgroup {label}>{#each v.rows.filter((r) => r.group === g) as r (r.id)}<option value={r.id}>{r.name}{r.pack ? ` (pack: ${r.pack})` : ''}</option>{/each}</optgroup>
                {/each}
              </select>
            </label>
            {#if add.purpose === 'heat'}
              <label class="field"><span>Output on its label (Btu an hour, optional)</span><input type="number" min="0" step="any" bind:value={add.btu} /></label>
              <p class="hint">Printed on the label, for example "9,000 BTU". Left blank, it is counted as a typical heater of its fuel from the list.</p>
            {:else if add.purpose === 'light'}
              <p class="hint">Counted as a typical light of its fuel from the list.</p>
            {/if}
          {/if}
          <label class="field"><span>Name</span><input id="st-add-name" bind:value={add.name} placeholder={cooking ? 'Two-burner camp stove' : add.purpose === 'heat' ? 'Propane heater' : 'Kerosene lantern'} required /></label>
        </fieldset>
        <label class="field"><span>Notes</span><input bind:value={add.notes} /></label>
        <button type="submit" class="primary">Add the {word(add.purpose)}</button>
        {#if added}
          <p class="success" role="status">
            Added: {added}. It is stored until you combine it with its fuel, where it runs and how long a day.
            <button type="button" class="linkish" onclick={() => { added = null; ontab('use'); }}>Go to 3. Stock and Use ›</button>
          </p>
        {/if}
      </form>
      <h3>Generators, small engines and vehicles</h3>
      <p class="hint">
        Engines burn fuel too. A generator or small engine is an Inventory product (Utilities › Power, Tools › Power tools) with its Fuel type; a vehicle stays in
        Kits, with the kits it carries and the fuel it keeps for leaving.
      </p>
      {#if v.engines.length}
        <ul class="plain">
          {#each v.engines as e (e.kind + e.name)}
            <li>
              <strong>{e.name}</strong> <span class="hint">{ENGINE_KIND[e.kind]} · {e.fuelType ?? 'fuel type not chosen'}{e.perHourGal ? ` · ${fmt(e.perHourGal)} gal an hour` : ''}{e.kind === 'vehicle' ? (e.reserveGal > 0 ? ` · ${fmt(e.reserveGal)} gal kept for leaving` : ' · nothing kept for leaving yet') : ''}</span>
              {#if e.productId}
                <button type="button" class="linkish" onclick={() => openProduct(e.productId!)} aria-label={`Open ${e.name} in Inventory`}>Open the product</button>
              {:else}
                <button type="button" class="linkish" onclick={() => go('kits')} aria-label={`Open ${e.name} in Kits`}>Open Kits</button>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p>None yet. Add a generator under Create new entry (Utilities › Power) with its Fuel type, and a vehicle in Kits.</p>
      {/if}
      <p><button type="button" onclick={() => ontab('use')}>Next: 3. Stock and Use ›</button></p>
    </section>

    <details class="card fold" aria-labelledby="st-safe-h">
      <summary><h2 id="st-safe-h">About burners: safety, every household's rules, and altitude</h2></summary>
      <p class="hint">
        For each burner, its fuel and where it runs: what the sources say, word for word. <strong>Tier 1</strong> is {v.safety.tiers['1'].toLowerCase()}; <strong>Tier 2</strong> is
        {v.safety.tiers['2'].toLowerCase()}. A combination they call unsafe is refused in 3. Stock and Use. Where no source covers a combination, the app does not guess: it says no safe use is on file.
      </p>
      {#each v.stoves as s (s.id)}
        <div class={`combo ${s.safety.level}`} role="group" aria-labelledby={`st-c-${s.id}`}>
          <h3 id={`st-c-${s.id}`}>{s.name} <span class="hint">{s.fuelType ?? ''}{s.place ? ` · ${v.safety.places[s.place]}` : ''}</span></h3>
          <p class={`verdict ${s.safety.level}`}>{s.safety.level === 'unsafe' ? '⚠ ' : ''}{s.safety.headline}{#if s.riskAcceptedAt} <strong>Kept after two warnings on {s.riskAcceptedAt.slice(0, 10)}.</strong>{/if}</p>
          <SafetyLines lines={s.safety.lines} />
        </div>
      {/each}
      {#each v.engines as e (e.kind + e.name)}
        <div class={`combo ${e.safety.level}`} role="group" aria-label={e.name}>
          <h3>{e.name} <span class="hint">{ENGINE_KIND[e.kind]}{e.fuelType ? ` · ${e.fuelType}` : ''}</span></h3>
          <p class={`verdict ${e.safety.level}`}>{e.safety.headline}</p>
          <SafetyLines lines={e.safety.lines} />
        </div>
      {/each}
      <h3>For every household</h3>
      <ul class="plain">
        {#each v.safety.never as n (n.say)}
          <li><strong>{n.say}</strong><SafetyLines lines={[{ rule: n.say, verdict: 'caution', say: '', quotes: n.quotes }]} /></li>
        {/each}
      </ul>
      <h3>Safety sources</h3>
      <ul class="plain">
        {#each Object.entries(v.safety.sources).sort((a, b) => a[1].tier - b[1].tier) as [k, x] (k)}
          <li><span class="tier">Tier {x.tier}</span> <strong>{x.publisher}</strong>: {x.title}. <span class="hint">{x.url}, read {x.read}</span></li>
        {/each}
      </ul>
      {#if v.altitude}
        <div class="table-est" role="group" aria-labelledby="st-alt-h">
          <h3 id="st-alt-h">Altitude</h3>
          <p class="hint">
            Home elevation: about {fmt(v.altitude.feet)} ft {v.altitude.own ? '(your own figure)' : `(the center of ZIP ${v.altitude.zip}'s area)`}.
            Sources: {v.altitude.sources.map((x) => v!.sources[x]?.publisher ?? x).join('; ')}.
          </p>
          <ul class="plain">{#each v.altitude.notes as n, i (i)}<li>{n}</li>{/each}</ul>
          <div class="row">
            <label class="field"><span>Your own elevation, in feet (optional)</span><input type="number" step="1" bind:value={ownFeet} aria-describedby="st-alt-hint" /></label>
            <button type="button" onclick={saveFeet}>{ownFeet == null ? 'Use the ZIP figure' : 'Use my figure'}</button>
          </div>
          <p class="hint" id="st-alt-hint">A ZIP area in hills or mountains can span thousands of feet: if your home is higher or lower than its center, enter your own.</p>
        </div>
      {/if}
    </details>
  {:else}
    <!-- 3. Stock and Use (author's slide): "Combining and Combined Fuel with Burners ... allowability of combinations made
         here"; "where we declare things to be in storage or in use ... where implications flow into Readiness." -->
    <section class="card" aria-labelledby="st-use-h">
      <h2 id="st-use-h" tabindex="-1">3. Stock and Use: each burner with its fuel</h2>
      <p class="hint">
        Combine each burner with one fuel, say where it runs and at what setting, then mark it <strong>In use</strong> or <strong>Stored</strong>. Each combination is checked against the
        safety sources: an unsafe one is refused. Only burners in use count, here and in Readiness.
      </p>
      {#each v.stoves as s (s.id)}
        {@const c = comboOf(s)}
        {@const u = use[s.id] ?? { stored: s.stored, amount: s.purpose === 'cook' ? s.minutesPerDay : s.hoursPerDay }}
        {@const lv = v.levels[s.id] ?? []}
        {@const shownV = live[s.id] && dirty(s) ? live[s.id]! : s.safety}
        <div class={`combo ${shownV.level}`} role="group" aria-labelledby={`st-u-${s.id}`}>
          <h3 id={`st-u-${s.id}`}>{s.name} <span class="hint">{PURPOSES.find((p) => p[0] === s.purpose)?.[1]}{u.stored ? ' · stored, not counted' : ' · in use'}</span></h3>
          <div class="grid">
            <label class="field">
              <span>Fuel</span>
              <select value={c.rowId} onchange={(e) => editCombo(s, { rowId: e.currentTarget.value })} aria-label={`Fuel for ${s.name}`} aria-describedby={`st-fuel-${s.id}-h`}>
                {#each choicesFor(s) as [id, name] (id)}<option value={id}>{name}</option>{/each}
              </select>
              <span class="hint" id={`st-fuel-${s.id}-h`}>{s.deviceId ? 'Its maker lists this fuel only.' : 'One fuel at a time: choose another to switch.'}</span>
            </label>
            {#if lv.length}
              <div class="field" role="radiogroup" aria-label={`${s.name}: setting`}>
                <span>Setting</span>
                <div class="row">
                  {#each lv as x (x.name)}
                    <label class="choice"><input type="radio" name={`st-set-${s.id}`} checked={c.setting === x.name} onchange={() => editCombo(s, { setting: x.name })} /> {x.name}</label>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
          <div class="row" role="radiogroup" aria-label={`${s.name}: where it runs`}>
            {#each PLACE_ORDER as pl, i (pl)}
              <label class="choice"><input type="radio" id={`st-place-${s.id}-${i}`} name={`st-place-${s.id}`} checked={c.place === pl} onchange={() => editCombo(s, { place: pl })} /> {v.safety.places[pl]}</label>
            {/each}
          </div>
          <p class={`verdict ${shownV.level}`}>{shownV.level === 'unsafe' ? '⚠ ' : ''}{shownV.headline}{#if s.riskAcceptedAt && !dirty(s)} <strong>Kept after two warnings on {s.riskAcceptedAt.slice(0, 10)}.</strong>{/if}</p>
          {#if dirty(s) && live[s.id]}<SafetyLines lines={live[s.id]!.lines} />{/if}
          {#if dirty(s)}
            <p><button type="button" class="primary" onclick={() => saveCombo(s)}>Save the combination</button> <button type="button" onclick={() => { delete combo[s.id]; delete live[s.id]; }}>Cancel</button></p>
          {/if}
          {#if prompt?.id === s.id && prompt.step === 1}
            <div class="prompt unsafe" role="alertdialog" aria-labelledby={`st-warn-${s.id}`} aria-describedby={`st-warn-${s.id}-d`}>
              <h4 id={`st-warn-${s.id}`} tabindex="-1">⚠ Not saved: this combination is unsafe</h4>
              <p id={`st-warn-${s.id}-d`}><strong>{s.name}</strong>: {prompt.verdict.headline}</p>
              <SafetyLines lines={prompt.verdict.lines.filter((l) => l.verdict === 'unsafe')} />
              <p>This warning shows every time an unsafe combination is saved.</p>
              <div class="row">
                <button type="button" class="primary" onclick={() => dontSave(s)}>Don't save it</button>
                <button type="button" onclick={() => openPrompt(s.id, 2, prompt!.verdict)}>I want to take this risk…</button>
              </div>
            </div>
          {:else if prompt?.id === s.id && prompt.step === 2}
            <div class="prompt unsafe" role="alertdialog" aria-labelledby={`st-ack-${s.id}`}>
              <h4 id={`st-ack-${s.id}`} tabindex="-1">Acknowledge the risk</h4>
              <p>{prompt.verdict.headline} The sources above say people are hurt or killed this way.</p>
              <label class="choice"><input type="checkbox" bind:checked={acknowledged} /> I understand this combination can injure or kill people in my household, and I take this risk.</label>
              <p class="hint">Saved, it is marked in red here, in Safe combinations, and in the Hunker-Down Test, with today's date.</p>
              <div class="row">
                <button type="button" class="primary" onclick={() => dontSave(s)}>Don't save it</button>
                <button type="button" disabled={!acknowledged} onclick={() => saveCombo(s, true)}>Save it anyway</button>
              </div>
            </div>
          {/if}
          <div class="row" role="radiogroup" aria-label={`${s.name}: in use or stored`}>
            <label class="choice"><input type="radio" name={`st-use-${s.id}`} checked={!u.stored} onchange={(e) => {
              // Refused until it has a place: put the choice back on Stored, as it still is.
              if (!s.place) { const st = e.currentTarget.closest('[role=radiogroup]')?.querySelectorAll('input')[1]; if (st) st.checked = true; }
              setUse(s, false, u.amount);
            }} /> In use</label>
            <label class="choice"><input type="radio" name={`st-use-${s.id}`} checked={u.stored} onchange={() => setUse(s, true, u.amount)} /> Stored</label>
            {#if !u.stored}
              <label class="field inline">
                <span>{s.purpose === 'cook' ? 'Minutes a day' : 'Hours a day'}</span>
                <input type="number" min="0" max={s.purpose === 'cook' ? 1440 : 24} step="any" value={u.amount ?? ''}
                  aria-label={`${s.purpose === 'cook' ? 'Minutes a day' : 'Hours a day'} for ${s.name}`}
                  onchange={(e) => setUse(s, false, e.currentTarget.value === '' ? null : Number(e.currentTarget.value))} />
              </label>
            {/if}
          </div>
          {#if !u.stored && u.amount == null}
            <p class="hint">{s.purpose === 'cook' ? 'Enter the minutes a day you cook on it (counted as 2 cooked meals a day until you do).' : 'Enter the hours a day you would run it, or it is not counted.'}</p>
          {/if}
          {#if s.rateFrom}<p class="hint">Rate: {s.rateFrom}</p>{/if}
          {#if lv.length}
            <table class="levels">
              <caption>How long your {(s.fuelType ?? 'fuel').toLowerCase()} lasts at each setting{u.stored ? ', if it were in use' : ''}</caption>
              <thead><tr><th scope="col">Setting</th><th scope="col">Its rate</th><th scope="col">Lasts</th></tr></thead>
              <tbody>
                {#each lv as x (x.name)}
                  <tr class:current={(s.setting ?? '') === x.name}>
                    <th scope="row">{x.name}{(s.setting ?? '') === x.name ? ' (yours)' : ''}</th>
                    <td>{x.figure}{x.estimate ? ' (the middle of low and high, worked out)' : ''}</td>
                    <td>{x.days == null ? (s.purpose === 'cook' ? 'enter the minutes a day' : 'enter the hours a day') : daysWord(x.days)}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else if s.deviceId || s.rateFrom}
            <p class="hint">Its maker gives one setting, so it has no Low, Medium and High.</p>
          {/if}
          {#if containersFor(s).length}
            <div class="row used-up">
              <label class="field inline">
                <span>A container used up</span>
                <select value={usePick[s.id] ?? containersFor(s)[0].productId} onchange={(e) => (usePick[s.id] = e.currentTarget.value)} aria-label={`Which container ${s.name} used up`}>
                  {#each containersFor(s) as f (f.productId)}<option value={f.productId}>{f.name} ({fmt(f.containers)} on hand)</option>{/each}
                </select>
              </label>
              <button type="button" onclick={() => usedUp(s)}>Used one up</button>
            </div>
          {/if}
          {#if changed?.id === s.id}
            <p class={changed.bad ? 'error' : 'success'} role="status">{changed.text}{#if !changed.bad} <button type="button" class="linkish" onclick={() => go('readiness')}>Open Readiness ›</button>{/if}</p>
          {/if}
        </div>
      {:else}
        <p>No burners yet. <button type="button" class="linkish" onclick={() => ontab('burners')}>Add one in 2. Burners ›</button></p>
      {/each}
    </section>

    <!-- What it adds up to (author, 2026-12-10): one line per fuel naming its assumptions; the working folded away. -->
    <section class="card answer" aria-labelledby="st-answer-h">
      <h2 id="st-answer-h" tabindex="-1">What it adds up to: how long each fuel lasts</h2>
      <p class="hint">Against the {v.planDays} days you plan for (your goal in Readiness). Only burners in use are counted. Readiness counts the same figures.</p>
      {#each v.lines as l (l.fuelType)}
        {@const based = v.stoves.filter((s) => s.fuelType === l.fuelType && !s.stored && s.rateFrom).map((s) => s.rateFrom)}
        <div class="fuel-one" role="group" aria-label={`${l.fuelType}: how long it lasts`}>
          <h3 id={`st-line-${l.fuelType}`}>{l.fuelType}</h3>
          {#if l.answer}<p class={l.spareDays != null && l.spareDays < 0 ? 'short' : ''}>{l.answer}</p>{/if}
          {#if based.length || l.heat}
            <p class="hint">Based on: {[...based, l.heat ? `${l.heat.text} (${v.sources[l.heat.source]?.publisher ?? l.heat.source})` : ''].filter(Boolean).join(' ')}</p>
          {/if}
          <details>
            <summary>How this is worked out</summary>
            <ul class="plain">
              {#each v.fuel.filter((c) => c.fuelType === l.fuelType) as c (c.productId)}
                <li>
                  <strong>{c.name}</strong>: {fmt(c.containers)} on hand{#if c.amount}, each {fmt(c.amount)} {c.unit}{/if}{#if c.btuEach}, about {fmt(c.btuEach)} Btu{/if}.
                  {#if !c.amount}<span class="hint">Enter the fuel in each container on the product page, as printed on it.</span>{/if}
                </li>
              {/each}
            </ul>
            <FuelPlanner line={l} {v} summary={false} />
          </details>
        </div>
      {:else}
        <p>No fuel and nothing that burns it yet.</p>
      {/each}
    </section>
  {/if}
{/if}

<style>
  .fold > summary { cursor: pointer; }
  .fold > summary h2 { display: inline; }
  .fuel-one { border-top: 1px solid var(--divider); padding-top: 0.5rem; margin-top: 0.5rem; }
  .fuel-one h3 { margin: 0; }
  .short { font-weight: 700; }
  .burners > li { border-top: 1px solid var(--divider); padding: 0.5rem 0; }
  .burners > li.stored strong::after { content: " (stored, not counted)"; font-weight: 400; }
  .field.inline { display: inline-flex; gap: 0.4rem; align-items: center; }
  .field.inline input { width: 6rem; }
  .col {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    align-items: flex-start;
  }
  .verdict {
    margin: 0.25rem 0;
  }
  .verdict.unsafe,
  .verdict-box.unsafe,
  .prompt.unsafe {
    color: var(--danger, #b00020);
    font-weight: 700;
  }
  .verdict.check,
  .verdict-box.check {
    font-weight: 700;
  }
  .verdict-box,
  .prompt {
    border: 2px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 0.75rem;
    margin: 0.5rem 0;
  }
  .verdict-box.unsafe,
  .prompt.unsafe,
  .combo.unsafe {
    border-color: var(--danger, #b00020);
  }
  .combo {
    border-left: 4px solid var(--divider);
    padding-left: 0.75rem;
    margin: 0.75rem 0;
  }
  .combo.unsafe {
    border-left-width: 6px;
  }
  .tier {
    font-size: 0.8em;
    border: 1px solid var(--divider);
    border-radius: 0.2rem;
    padding: 0 0.3rem;
  }
  .add h3 {
    margin: 1rem 0 0;
  }
  .step {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 0.75rem;
    margin: 0;
  }
  .step legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.35rem 0.75rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .preview {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0.5rem 0;
  }
  .sha {
    overflow-wrap: anywhere;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain li {
    margin: 0.35rem 0;
  }
  .est {
    align-items: flex-end;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  .fuel {
    margin: 0.4rem 0;
  }
  .fuel-line {
    border-top: 1px solid var(--divider);
    margin-top: 0.75rem;
    padding-top: 0.25rem;
  }
  .table-est {
    background: var(--estimate-fill);
    --danger: var(--danger-on-estimate);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem;
    margin: 0.5rem 0;
  }
  .levels {
    border-collapse: collapse;
    margin: 0.5rem 0;
  }
  .levels caption {
    text-align: left;
    font-weight: 700;
  }
  .levels th,
  .levels td {
    border: 1px solid var(--divider);
    padding: 0.2rem 0.5rem;
    text-align: left;
  }
  .levels tr.current {
    font-weight: 700;
  }
  .used-up {
    align-items: flex-end;
    gap: 0.5rem;
  }
  cite {
    font-style: normal;
    font-size: 0.85em;
  }
</style>
