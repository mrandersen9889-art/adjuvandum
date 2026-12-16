<!--
  A ZIP code, or the town and state to find it from (user, 2026-11-24): someone
  in a town who doesn't know its ZIP can type the town. Offline, from the Census
  place and ZIP lists (src-tauri/src/location). A typed ZIP is shown back as
  "near Bennington, NE" so a slip of a digit is caught by eye.
-->
<script lang="ts">
  import { api, errorText, type PlaceHit, type ZipPlace } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { zip = $bindable(''), label = 'ZIP code', idPrefix = 'zip', hint = '' }: { zip?: string; label?: string; idPrefix?: string; hint?: string } = $props();

  const STATES = 'AL AK AZ AR CA CO CT DE DC FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY'.split(' ');
  let where = $state<ZipPlace | null>(null);
  let whereErr = $state('');
  let finding = $state(false);
  let town = $state('');
  let st = $state('');
  let hits = $state<PlaceHit[]>([]);
  let searched = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  // Say where the code is, once it is complete: a 5-digit ZIP (or Mexican or Central American
  // code), or a Canadian A1A 1A1 (batch W: all North America).
  $effect(() => {
    const z = zip.trim();
    where = null;
    whereErr = '';
    if (!/^\d{5}$/.test(z) && !/^[A-Za-z]\d[A-Za-z] ?\d[A-Za-z]\d$/.test(z)) return;
    api.zipPlace(z).then((p) => (where = p)).catch((e) => (whereErr = errorText(e)));
  });

  function onTown() {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      hits = town.trim().length >= 2 ? await api.findTown(town, st || null).catch(() => []) : [];
      searched = town.trim().length >= 2;
    }, 150);
  }
  async function pick(h: PlaceHit) {
    // Outside the U.S. the postal code is found when the town is picked.
    zip = h.zip || ((await api.postalNear(h.lat, h.lon).catch(() => null)) ?? '');
    finding = false;
    hits = [];
    town = '';
    announce(`Code ${zip}, nearest the center of ${h.town}, ${h.state}.`);
  }
</script>

<div class="field">
  <label for={`${idPrefix}-zip`}>{label}</label>
  <input id={`${idPrefix}-zip`} type="text" maxlength="8" autocomplete="postal-code" bind:value={zip} aria-describedby={`${idPrefix}-zip-h`} />
  <span class="hint" id={`${idPrefix}-zip-h`} aria-live="polite">
    {#if where}Near {where.town}, {where.state}.{:else if whereErr}<span class="error">{whereErr}</span>{:else}{hint}{/if}
  </span>
</div>
{#if !finding}
  <button type="button" class="linkish" onclick={() => (finding = true)}>Don't know the ZIP? Find it from the town and state</button>
{:else}
  <fieldset class="find">
    <legend>Find the ZIP from the town</legend>
    <div class="row">
      <div class="field">
        <label for={`${idPrefix}-town`}>Town</label>
        <input id={`${idPrefix}-town`} type="text" autocomplete="address-level2" bind:value={town} oninput={onTown} />
      </div>
      <div class="field">
        <label for={`${idPrefix}-state`}>State (optional)</label>
        <select id={`${idPrefix}-state`} bind:value={st} onchange={onTown} autocomplete="address-level1">
          <option value="">Any state</option>
          {#each STATES as s (s)}<option value={s}>{s}</option>{/each}
        </select>
      </div>
    </div>
    <p class="sr-only" role="status">{searched ? `${hits.length} towns` : ''}</p>
    {#if hits.length}
      <ul class="plain" aria-label="Towns found">
        {#each hits as h (h.town + h.state)}
          <li><button type="button" onclick={() => pick(h)}>{h.town}, {h.state}{h.zip ? `: ZIP ${h.zip}` : ''}</button></li>
        {/each}
      </ul>
      <p class="hint">The ZIP nearest each town's center. A town can have several ZIPs; use your own if you know it.</p>
    {:else if searched}
      <p class="hint">No town by that name{st ? ` in ${st}` : ''}. Try the first few letters, or another state.</p>
    {/if}
    <button type="button" onclick={() => (finding = false)}>Close</button>
  </fieldset>
{/if}

<style>
  .find {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 1rem;
    margin: 0.5rem 0 1rem;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 2rem;
  }
</style>
