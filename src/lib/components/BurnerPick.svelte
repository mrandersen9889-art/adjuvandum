<!--
  Which burner is it? (author, 2026-12-08: "Lets go with what you said, you would do": burners are picked from a
  built-in list of common ones with sourced figures; nobody types a burn rate.) Shown on a heater's or a light's
  product form (Utilities › Heating and cooling, › Lighting) and on a cooking product. Saved in the product's
  attributes:

    burner_device    a device of data/reference/stove-fuels.json
    burner_setting   the setting it runs at (Low, Medium, High); none: the highest, the safer figure
    fuel_type, burns_fuel        filled from the device's fuel
    cooking_kind, stove_row      for a stove: it is a stove, and the row of its fuel
    burner_where     where it runs: indoors, vented or outdoors (Fuel & Heating, author, 2026-12-10)
    risk_accepted_for            set only when the household acknowledged, in two prompts, the risk of the
                                 combination the sources call unsafe; cleared each time the form opens, so the
                                 warning is never one-time (author: "it is everytime there is an unsafe combination")

  The backend (inventory::stoves::sync_product, fill_rate) turns the pick into fuel an hour or a meal.
-->
<script lang="ts">
  import { api, type BurnerPlace, type FuelDevice, type SafetyVerdict, type StovesView, type BurnerPurpose } from '../api';
  import SafetyLines from './SafetyLines.svelte';
  import { announce } from '../stores/announce.svelte';

  let {
    attrs = $bindable(),
    purpose,
    name = '',
    idPrefix = 'burner',
  }: { attrs: Record<string, unknown>; purpose: BurnerPurpose; name?: string; idPrefix?: string } = $props();

  let v = $state<StovesView | null>(null);
  delete attrs.risk_accepted_for;
  let verdict = $state<SafetyVerdict | null>(null);
  let step = $state<0 | 1 | 2>(0);
  let acknowledged = $state(false);
  const place = $derived((attrs.burner_where as BurnerPlace | undefined) ?? null);
  const fuel = $derived((attrs.fuel_type as string | undefined) ?? null);
  /** As inventory::stoves::risk_key says it: a changed burner, fuel or place asks again. */
  const key = $derived(`${purpose}|${fuel ?? ''}|${String(attrs.burner_device ?? '')}|${place ?? ''}`);
  $effect(() => {
    const b = { purpose, fuel, row: (attrs.stove_row as string | undefined) ?? null, device: (attrs.burner_device as string | undefined) ?? null, place };
    if (!b.fuel && !b.row) { verdict = null; return; }
    api.burnerSafety(b).then((x) => (verdict = x)).catch(() => (verdict = null));
  });
  $effect(() => {
    // Any change to the combination takes back an acknowledgment given for another one.
    if (attrs.risk_accepted_for && attrs.risk_accepted_for !== key) delete attrs.risk_accepted_for;
  });
  const accepted = $derived(attrs.risk_accepted_for === key);
  function setPlace(p: BurnerPlace) {
    attrs.burner_where = p;
    step = 0;
    acknowledged = false;
  }
  function takeRisk() {
    attrs.risk_accepted_for = key;
    step = 0;
    announce('The risk is acknowledged for this combination. It will be marked unsafe in red wherever it is counted.');
  }
  api.stovesView().then((x) => { v = x; suggest(); }).catch(() => (v = null));

  const choices = $derived(v?.devices.filter((d) => d.use === purpose) ?? []);
  const device = $derived(choices.find((d) => d.id === attrs.burner_device) ?? null);
  const fuelOf = (d: FuelDevice) => v?.rows.find((r) => r.id === d.row)?.fuelType ?? null;
  const src = (id: string) => v?.sources[id]?.publisher ?? id;
  const draw = (s: FuelDevice['settings'][number]) => s.btuPerHour ?? s.fuelPerHour?.amount ?? 0;
  const hungriest = (d: FuelDevice) => [...d.settings].sort((a, b) => draw(b) - draw(a))[0]?.name ?? null;
  const noun = $derived(purpose === 'cook' ? 'stove' : purpose === 'heat' ? 'heater' : 'light');

  function choose(id: string, how = '') {
    const d = choices.find((x) => x.id === id);
    if (!d) {
      delete attrs.burner_device;
      delete attrs.burner_setting;
      announce(`Not on the list: choose its Fuel type below${purpose === 'heat' ? ' and enter the Btu an hour printed on its label' : ''}.`);
      return;
    }
    attrs.burner_device = d.id;
    // The list's figure replaces an Output typed earlier (a typed figure would win over the setting chosen).
    delete attrs.btu_per_hour;
    const f = fuelOf(d);
    if (f) attrs.fuel_type = f;
    attrs.burns_fuel = true;
    if (purpose === 'cook') {
      attrs.cooking_kind = 'stove';
      attrs.stove_row = d.row;
    }
    if (d.settings.length > 1) attrs.burner_setting = hungriest(d);
    else delete attrs.burner_setting;
    announce(`${how}${d.name}${f ? `, burns ${f.toLowerCase()}` : ''}. Its figures come from the list; change it if yours is different.`);
  }

  // A catalog item or a typed name that says what it is ("Propane camp stove", "Kerosene heater"): picked for
  // you, once, when nothing is chosen yet (walk-through F5, F6: the heater arrived with nothing filled in).
  let suggested = false;
  function suggest() {
    if (suggested || attrs.burner_device || attrs.fuel_type || !name) return;
    suggested = true;
    const n = name.toLowerCase();
    if (purpose === 'cook' && !/stove|burner|cooktop/.test(n)) return;
    const fuel = [['propane', 'Propane'], ['kerosene', 'Kerosene'], ['butane', 'Butane']].find(([w]) => n.includes(w))?.[1];
    if (!fuel) return;
    const d = choices.find((x) => fuelOf(x) === fuel);
    if (d) choose(d.id, 'Picked from its name: ');
  }
</script>

<fieldset class="pick">
  <legend>Which {noun} is it?</legend>
  {#if !v}
    <p class="hint">Loading the list…</p>
  {:else}
    <div class="field">
      <label for={`${idPrefix}-dev`}>From the list of common {noun}s</label>
      <select id={`${idPrefix}-dev`} value={String(attrs.burner_device ?? '')} onchange={(e) => choose(e.currentTarget.value)} aria-describedby={`${idPrefix}-dev-h`}>
        <option value="">Not on the list</option>
        {#each choices as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
      </select>
      <span class="hint" id={`${idPrefix}-dev-h`}>
        {#if device}
          The app works out its fuel from the figures below.{#if purpose !== 'cook'} Enter only the hours a day you would run it.{/if}
        {:else if purpose === 'heat'}
          Not on the list: choose its Fuel type below and enter the Btu an hour printed on its label.
        {:else if purpose === 'light'}
          Not on the list: choose its Fuel type below; the app counts it as a typical {noun} of that fuel.
        {:else}
          Not on the list: choose its fuel in the stove and fuel table below.
        {/if}
      </span>
    </div>
    {#if device}
      {#if device.settings.length > 1}
        <div class="row" role="radiogroup" aria-label="The setting you would run it at">
          {#each device.settings as s (s.name)}
            <label class="check">
              <input type="radio" name={`${idPrefix}-set`} checked={(attrs.burner_setting ?? hungriest(device)) === s.name}
                onchange={() => { attrs.burner_setting = s.name; announce(`${s.name}.`); }} />
              {s.name}{s.btuPerHour ? ` (${s.btuPerHour.toLocaleString()} Btu an hour)` : s.fuelPerHour ? ` (${s.fuelPerHour.amount} ${s.fuelPerHour.unit} an hour)` : ''}
            </label>
          {/each}
        </div>
      {/if}
      <div class="table-est" role="group" aria-label={`${device.name}: from named sources`}>
        <ul>
          {#each device.said as s, i (i)}<li>{s.text} ({src(s.source)})</li>{/each}
          {#if device.fill}<li>{device.fill.text} ({src(device.fill.source)})</li>{/if}
          {#if device.indoor}<li>{device.indoor.text} ({src(device.indoor.source)})</li>{/if}
          {#if device.altitude}<li>{device.altitude.text} ({src(device.altitude.source)})</li>{/if}
        </ul>
      </div>
    {/if}
    <div class="row" role="radiogroup" aria-label={`Where the ${noun} runs`}>
      <span class="label">Where it runs</span>
      {#each ['indoors', 'vented', 'outdoors'] as const as pl (pl)}
        <label class="check"><input type="radio" name={`${idPrefix}-where`} checked={place === pl} onchange={() => setPlace(pl)} /> {v.safety.places[pl]}</label>
      {/each}
    </div>
    {#if verdict && verdict.level !== 'unplaced'}
      <div class={`verdict ${verdict.level}`} aria-live="polite">
        <p><strong>{verdict.level === 'unsafe' ? '⚠ ' : ''}{verdict.headline}</strong>{#if verdict.level === 'unsafe' && accepted} The risk is acknowledged: it can be saved, marked in red.{/if}</p>
        <SafetyLines lines={verdict.lines} />
        {#if verdict.level === 'unsafe' && !accepted}
          {#if step === 0}
            <p>It can't be saved this way. Change the fuel, the {noun} or where it runs.</p>
            <button type="button" onclick={() => { step = 1; acknowledged = false; }}>I want to take this risk…</button>
          {:else}
            <div class="prompt" role="group" aria-label="Acknowledge the risk">
              <label class="check"><input type="checkbox" bind:checked={acknowledged} /> I understand this combination can injure or kill people in my household, and I take this risk.</label>
              <button type="button" disabled={!acknowledged} onclick={takeRisk}>Acknowledge the risk</button>
              <button type="button" onclick={() => (step = 0)}>Don't</button>
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  {/if}
</fieldset>

<style>
  .label {
    font-weight: 700;
  }
  .verdict {
    border: 2px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem;
    margin: 0.5rem 0;
    max-width: 52rem;
  }
  .verdict.unsafe {
    border-color: var(--danger);
  }
  .verdict.unsafe > p > strong {
    color: var(--danger);
  }
  .prompt {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .pick {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin: 0 0 1rem;
  }
  legend {
    font-weight: 700;
    padding: 0 0.3rem;
  }
  .table-est {
    background: var(--estimate-fill);
    --danger: var(--danger-on-estimate);
    border-radius: 0.3rem;
    padding: 0.4rem 0.75rem;
    margin: 0.5rem 0;
    max-width: 52rem;
  }
  ul {
    margin: 0.2rem 0;
    padding-left: 1.2rem;
  }
</style>
