<!--
  Log a plant or mushroom found in the wild (spec: Fungi; CLAUDE.md safety gates).

  A find is harvested or a sighting ("seen here, not taken"). A mushroom
  can't be saved until every step of the identification checklist is done,
  spore print color included; that rule is also enforced by the backend and
  by the database itself. Carrot-family plants, dangerous plants, deadly
  fungi and anything unidentified can only be sightings. The app never
  confirms a find as safe.
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { api, errorText, today, type Gates, type HerbRow, type Person } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { mushroomComplete, newAck, NEVER_SAFE } from '../safety';
  import SafetyGates from './SafetyGates.svelte';

  let { catalogItemId = null, herbs, onsaved, oncancel }: { catalogItemId?: string | null; herbs: HerbRow[]; onsaved: () => void; oncancel: () => void } = $props();

  let itemId = $state<string>(untrack(() => catalogItemId) ?? '');
  let kind = $state<'plant' | 'fungus'>('plant');
  let foundOn = $state(today());
  let place = $state('');
  let personId = $state('');
  let harvested = $state(false);
  let amount = $state('');
  let notes = $state('');
  let gates = $state<Gates | null>(null);
  let ack = $state(newAck());
  let errors = $state<string[]>([]);
  let busy = $state(false);
  let people = $state<Person[]>([]);
  api.household().then((p) => (people = p)).catch(() => {});

  $effect(() => {
    const id = itemId;
    ack = newAck();
    if (!id) return void (gates = null);
    api.safetyGates({ catalogItemId: id }).then((g) => {
      gates = g;
      if (g?.fungus) kind = 'fungus';
      if (g && (g.dangerous || g.carrotFamily)) harvested = false;
    }).catch(() => (gates = null));
  });

  const item = $derived(herbs.find((h) => h.id === itemId));
  const isFungus = $derived(kind === 'fungus' || !!gates?.fungus);
  /** For an unidentified mushroom, the checklist still applies. */
  const shown = $derived<Gates | null>(
    gates ?? (isFungus ? { name: 'Unidentified mushroom', lookAlike: null, fungus: true, carrotFamily: false, dangerous: false, sporePrint: null } : null),
  );
  const sightingOnly = $derived(!itemId || !!gates?.dangerous || (!!gates?.carrotFamily && !ack.notForaged));
  $effect(() => {
    if (sightingOnly) harvested = false;
  });

  const problems = $derived.by(() => {
    const out: string[] = [];
    if (isFungus && !mushroomComplete(ack)) out.push('Complete every step of the mushroom identification checklist, including the spore print color.');
    if (gates?.lookAlike && !ack.lookAlikeSeen) out.push('Read the look-alike warning and confirm you have seen it.');
    if (harvested && !itemId) out.push('An unidentified find can be recorded only as a sighting, never harvested.');
    if (harvested && gates?.carrotFamily && !ack.notForaged) out.push('Carrot-family plants are never foraged. Harvest only from your own garden, or record this as a sighting.');
    if (harvested && gates?.dangerous) out.push(`${gates.name} is dangerous. Record it as a sighting only.`);
    if (!foundOn) out.push('Enter the date it was found.');
    return out;
  });

  async function save() {
    errors = problems;
    if (errors.length) {
      announce(`Not saved. ${errors.join(' ')}`);
      return;
    }
    busy = true;
    try {
      await api.saveFind({
        catalogItemId: itemId || null, kind: isFungus ? 'fungus' : 'plant', foundOn, place: place || null, personId: personId || null,
        harvested, amount: amount || null, notes: notes || null, safety: $state.snapshot(ack),
      });
      announce('Find logged.');
      onsaved();
    } catch (e) {
      errors = [errorText(e)];
    } finally {
      busy = false;
    }
  }

  const groups = $derived([...new Set(herbs.map((h) => h.group))].sort());
</script>

<section aria-labelledby="ff-h">
  <h2 id="ff-h">Log a find</h2>
  <p class="hint">{NEVER_SAFE} Eat a wild plant or mushroom only after an experienced local expert has identified it in person.</p>

  <div class="grid">
    <div class="field">
      <label for="ff-item">What it was identified as</label>
      <select id="ff-item" bind:value={itemId}>
        <option value="">Not identified</option>
        {#each groups as grp (grp)}
          <optgroup label={grp}>
            {#each herbs.filter((h) => h.group === grp) as h (h.id)}<option value={h.id}>{h.name}</option>{/each}
          </optgroup>
        {/each}
      </select>
    </div>
    {#if !itemId}
      <fieldset class="field">
        <legend>Plant or mushroom?</legend>
        <label class="check"><input type="radio" name="ff-kind" value="plant" bind:group={kind} /> Plant</label>
        <label class="check"><input type="radio" name="ff-kind" value="fungus" bind:group={kind} /> Mushroom or other fungus</label>
      </fieldset>
    {/if}
    <div class="field"><label for="ff-on">Found on</label><input id="ff-on" type="date" bind:value={foundOn} /></div>
    <div class="field"><label for="ff-place">Where</label><input id="ff-place" type="text" bind:value={place} /></div>
    <div class="field">
      <label for="ff-who">Who found it</label>
      <select id="ff-who" bind:value={personId}>
        <option value="">Not recorded</option>
        {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </div>
  </div>

  {#if shown}<SafetyGates gates={shown} bind:ack idPrefix="ff-gate" mode="find" />{/if}

  <fieldset class="field">
    <legend>Harvested or seen?</legend>
    <label class="check"><input type="radio" name="ff-harv" value={false} bind:group={harvested} /> Sighting only: seen here, not taken</label>
    <label class="check"><input type="radio" name="ff-harv" value={true} bind:group={harvested} disabled={sightingOnly} aria-describedby="ff-harv-h" /> Harvested</label>
    {#if sightingOnly}
      <span class="hint" id="ff-harv-h">{!itemId ? 'An unidentified find is a sighting only.' : gates?.dangerous ? `${item?.name ?? 'This'} is dangerous: a sighting only.` : 'A wild carrot-family plant is a sighting only. Tick “from our own garden” above if you planted it.'}</span>
    {/if}
  </fieldset>
  {#if harvested}
    <div class="field"><label for="ff-amount">How much</label><input id="ff-amount" type="text" bind:value={amount} /></div>
  {/if}
  <div class="field"><label for="ff-notes">Notes</label><textarea id="ff-notes" rows="3" bind:value={notes}></textarea></div>

  {#if problems.length}
    <div class="still" aria-live="polite">
      <p><strong>Still needed before it can be saved:</strong></p>
      <ul>{#each problems as p (p)}<li>{p}</li>{/each}</ul>
    </div>
  {/if}
  {#if errors.length}<ul class="error-list" role="alert">{#each errors as e (e)}<li class="error">{e}</li>{/each}</ul>{/if}
  <div class="row">
    <button type="button" class="primary" disabled={busy} onclick={save}>Save find</button>
    <button type="button" onclick={oncancel}>Cancel</button>
  </div>
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  fieldset.field {
    border: none;
    padding: 0;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.25rem;
  }
  .still {
    border-left: 3px solid var(--accent);
    padding-left: 0.75rem;
  }
  .error-list {
    list-style: none;
    padding: 0;
  }
</style>
