<!--
  Batch C: medicines and supplements, for one person or shared (the household
  cabinet), with dose, times, purpose, prescriber, pharmacy, refills and
  notes. Days left share the stock among everyone on the same medicine.
  The household's rules: a prescription under 7 days is critical (refills
  take time); 7 to 30 days, or a refill due within a week, a caution;
  supplements are never more than a caution.

  Children's doses come only from published tables (AAP, WHO, FDA label),
  by weight first and then age. Where no source gives a dose for an age, the
  app says so and gives none: it never scales an adult dose down.
-->
<script lang="ts">
  import { api, errorText, DOSE_TIMES, type DoseGuide, type DosingReference, type MedInput, type MedPlan, type Person, type ProductRow } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, pending } from '../stores/nav.svelte';
  import { fmt } from '../entry';

  const MEDICINE = 'ca000000-0000-4000-8000-000000000002';
  const BABY = 'ca000000-0000-4000-8000-000000000007';
  const KIND: Record<MedPlan['kind'], string> = { prescription: 'Prescription', otc: 'Over the counter', supplement: 'Supplement', herb: 'Herb or tea', other: 'Medical supply' };

  let meds = $state<MedPlan[]>([]);
  let people = $state<Person[]>([]);
  let products = $state<ProductRow[]>([]);
  let ref = $state<DosingReference | null>(null);
  let loadError = $state('');
  let loaded = $state(false);

  async function load() {
    try {
      const [m, p, a, b] = await Promise.all([api.medicines(), api.household(), api.products(MEDICINE, null), api.products(BABY, null)]);
      const seen = new Set<string>();
      meds = m;
      people = p;
      products = [...a, ...b].filter((x) => !seen.has(x.id) && seen.add(x.id));
      loaded = true;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  /** People in household order, then the shared cabinet. */
  const groups = $derived.by(() => {
    const out: { id: string | null; name: string; meds: MedPlan[] }[] = people.map((p) => ({ id: p.id, name: p.name, meds: meds.filter((m) => m.personId === p.id) }));
    out.push({ id: null, name: 'Shared: the household cabinet', meds: meds.filter((m) => m.personId === null) });
    return out.filter((g) => g.meds.length > 0);
  });

  // ----- the form
  const blank = (): MedInput & { id: string | null } => ({
    id: null, productId: products[0]?.id ?? '', personId: null, dose: null, doseUnit: null, times: [], asNeeded: false, purpose: null, startOn: null,
    stopOn: null, prescriber: null, pharmacy: null, rxNumber: null, refillsLeft: null, nextRefill: null, notes: null,
  });
  let form = $state<(MedInput & { id: string | null }) | null>(null);
  let formErr = $state('');
  function start(m?: MedPlan, personId: string | null = null) {
    formErr = '';
    form = m
      ? { id: m.id, productId: m.productId, personId: m.personId, dose: m.dose, doseUnit: m.doseUnit, times: [...m.times], asNeeded: m.asNeeded, purpose: m.purpose,
          startOn: m.startOn, stopOn: m.stopOn, prescriber: m.prescriber, pharmacy: m.pharmacy, rxNumber: m.rxNumber, refillsLeft: m.refillsLeft, nextRefill: m.nextRefill, notes: m.notes }
      : { ...blank(), personId };
    queueMicrotask(() => document.getElementById('med-who')?.focus());
  }
  // Arriving from a profile's Medicines link (2026-12-15): that person's medicines, or adding their first.
  $effect(() => {
    const want = pending.medsPerson;
    if (want === null || !loaded) return;
    pending.medsPerson = null;
    if (want && groups.some((g) => g.id === want)) queueMicrotask(() => {
      const h = document.getElementById(`g-${want}`);
      h?.scrollIntoView({ block: 'start' });
      h?.focus();
    });
    else start(undefined, want || null);
  });
  const blankNull = (v: unknown) => (v === '' || v === undefined ? null : v);
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    formErr = '';
    const { id, ...f } = $state.snapshot(form);
    const input: MedInput = {
      ...f,
      dose: f.dose === null || (f.dose as unknown) === '' ? null : Number(f.dose),
      refillsLeft: f.refillsLeft === null || (f.refillsLeft as unknown) === '' ? null : Number(f.refillsLeft),
      doseUnit: blankNull(f.doseUnit) as string | null, purpose: blankNull(f.purpose) as string | null, startOn: blankNull(f.startOn) as string | null,
      stopOn: blankNull(f.stopOn) as string | null, prescriber: blankNull(f.prescriber) as string | null, pharmacy: blankNull(f.pharmacy) as string | null,
      rxNumber: blankNull(f.rxNumber) as string | null, nextRefill: blankNull(f.nextRefill) as string | null, notes: blankNull(f.notes) as string | null,
    };
    try {
      await api.saveMedicine(id, input);
      announce('Medicine saved.');
      form = null;
      await load();
    } catch (err) {
      formErr = errorText(err);
    }
  }
  async function remove(m: MedPlan) {
    try {
      await api.deleteMedicine(m.id);
      announce(`${m.product} for ${m.person} removed.`);
      await load();
    } catch (err) {
      loadError = errorText(err);
    }
  }
  function toggleTime(t: string, on: boolean) {
    if (!form) return;
    form.times = on ? [...form.times, t] : form.times.filter((x) => x !== t);
  }

  // ----- dosing
  let open = $state<Record<string, DoseGuide[] | 'loading'>>({});
  async function showDoses(m: MedPlan) {
    if (open[m.id]) {
      const { [m.id]: _, ...rest } = open;
      open = rest;
      return;
    }
    open = { ...open, [m.id]: 'loading' };
    try {
      open = { ...open, [m.id]: await api.dosingFor(m.id) };
    } catch (e) {
      loadError = errorText(e);
    }
  }
  let refOpen = $state(false);
  async function loadRef(e: Event) {
    refOpen = (e.currentTarget as HTMLDetailsElement).open;
    if (refOpen && !ref) ref = await api.dosingReference();
  }
  const statusClass = (s: MedPlan['status']) => (s === 'critical' ? 'out' : s === 'caution' ? 'low' : s === 'ok' ? 'ok' : 'unmeasured');
  const statusWord = (s: MedPlan['status']) => (s === 'critical' ? 'Critical' : s === 'caution' ? 'Caution' : s === 'ok' ? 'OK' : 'Not measured');
</script>

<h1 id="screen-title" tabindex="-1">Medicines</h1>
<p class="hint">Each person's medicines and supplements, and the shared cabinet. The Medicines and medical safety report prints them for the go-bag papers and the emergency room.</p>

{#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
{#if !loaded}
  {#if !loadError}<p role="status">Loading…</p>{/if}
{:else}
  <div class="row">
    <button type="button" class="primary" onclick={() => start()} disabled={products.length === 0}>Add a medicine or supplement</button>
    {#if products.length === 0}<span class="hint">First add the medicine to Inventory. <button type="button" class="link" onclick={() => go('inventory')}>Open Inventory</button></span>{/if}
  </div>

  {#if form}
    <form class="card" onsubmit={save} aria-labelledby="med-h">
      <h2 id="med-h">{form.id ? 'Edit' : 'Add'} a medicine or supplement</h2>
      <div class="grid">
        <div class="field">
          <label for="med-who">For</label>
          <select id="med-who" value={form.personId ?? ''} onchange={(e) => form && (form.personId = e.currentTarget.value || null)}>
            <option value="">Shared: the household cabinet</option>
            {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
          </select>
        </div>
        <div class="field">
          <label for="med-what">Medicine</label>
          <select id="med-what" bind:value={form.productId} aria-describedby="med-what-h">
            {#each products as p (p.id)}<option value={p.id}>{p.brand ? `${p.brand} ` : ''}{p.name}{p.subcategory ? ` (${p.subcategory})` : ''}</option>{/each}
          </select>
          <span class="hint" id="med-what-h">Only a product under Prescription medications turns red when under 7 days; others turn yellow.</span>
        </div>
        <div class="field"><label for="med-dose">Dose</label><input id="med-dose" type="number" min="0" step="any" bind:value={form.dose} /></div>
        <div class="field"><label for="med-unit">Dose unit</label><input id="med-unit" type="text" bind:value={form.doseUnit} placeholder="tablet, mg, mL, puff" aria-describedby="med-unit-h" /><span class="hint" id="med-unit-h">A dose in mg is counted against the product's strength: 100 mg of a 200 mg tablet is half a tablet.</span></div>
      </div>
      <fieldset>
        <legend>When</legend>
        <div class="row">
          {#each DOSE_TIMES as t (t)}
            <label class="check"><input type="checkbox" checked={form.times.includes(t)} disabled={form.asNeeded} onchange={(e) => toggleTime(t, e.currentTarget.checked)} /> {t[0].toUpperCase() + t.slice(1)}</label>
          {/each}
          <label class="check"><input type="checkbox" bind:checked={form.asNeeded} /> As needed</label>
        </div>
      </fieldset>
      <div class="grid">
        <div class="field"><label for="med-for">What it is for</label><input id="med-for" type="text" bind:value={form.purpose} /></div>
        <div class="field"><label for="med-start">Started</label><input id="med-start" type="date" bind:value={form.startOn} /></div>
        <div class="field"><label for="med-stop">Stops</label><input id="med-stop" type="date" bind:value={form.stopOn} /></div>
        <div class="field"><label for="med-doc">Prescriber</label><input id="med-doc" type="text" bind:value={form.prescriber} /></div>
        <div class="field"><label for="med-pharm">Pharmacy</label><input id="med-pharm" type="text" bind:value={form.pharmacy} /></div>
        <div class="field"><label for="med-rx">Prescription number</label><input id="med-rx" type="text" bind:value={form.rxNumber} /></div>
        <div class="field"><label for="med-refills">Refills left</label><input id="med-refills" type="number" min="0" step="1" bind:value={form.refillsLeft} /></div>
        <div class="field"><label for="med-next">Next refill</label><input id="med-next" type="date" bind:value={form.nextRefill} /></div>
      </div>
      <div class="field"><label for="med-notes">Notes</label><textarea id="med-notes" rows="3" bind:value={form.notes}></textarea></div>
      {#if formErr}<p class="error" role="alert">{formErr}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">Save</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {/if}

  {#if groups.length === 0}
    <p>No medicines or supplements recorded yet.</p>
  {/if}
  {#each groups as g (g.id ?? 'shared')}
    <section class="card" aria-labelledby={`g-${g.id ?? 'shared'}`}>
      <h2 id={`g-${g.id ?? 'shared'}`} tabindex="-1">{g.name}</h2>
      <ul class="plain">
        {#each g.meds as m (m.id)}
          {@const doses = open[m.id]}
          <li>
            <strong>{m.product}</strong>{m.strength ? `, ${m.strength}` : ''} <span class="hint">({KIND[m.kind]})</span>
            <div>
              {#if m.dose !== null}{fmt(m.dose, 2)} {m.doseUnit ?? ''}{#if m.unitsPerDose !== null && m.unitsPerDose !== m.dose} ({fmt(m.unitsPerDose, 2)} {m.strength && /ml/i.test(m.strength) ? 'mL' : 'tablet or unit'} each dose){/if}{/if}
              {m.asNeeded ? 'as needed' : m.times.join(', ')}{m.purpose ? `, for ${m.purpose}` : ''}
            </div>
            <div><span class={`status ${statusClass(m.status)}`}>{statusWord(m.status)}</span> {m.statusNote}{#if m.daysLeft === null && m.perDay !== null} ({fmt(m.onHand, 0)} on hand){/if}</div>
            {#if m.prescriber || m.pharmacy || m.rxNumber}
              <div class="hint">{[m.prescriber, m.pharmacy, m.rxNumber ? `Rx ${m.rxNumber}` : null, m.refillsLeft !== null ? `${m.refillsLeft} refills left` : null].filter(Boolean).join('; ')}</div>
            {/if}
            {#if m.notes}<div class="hint">Note: {m.notes}</div>{/if}
            <div class="row">
              <button type="button" onclick={() => start(m)} aria-label={`Edit ${m.product} for ${m.person}`}>Edit</button>
              <button type="button" onclick={() => remove(m)} aria-label={`Remove ${m.product} for ${m.person}`}>Remove</button>
              {#if m.personId}
                <button type="button" onclick={() => showDoses(m)} aria-expanded={!!doses} aria-label={`Dosing for ${m.person}: ${m.product}`}>Dosing for {m.person}</button>
              {/if}
            </div>
            {#if doses === 'loading'}
              <p role="status">Loading…</p>
            {:else if doses}
              <div class="dose" role="region" aria-label={`Dosing for ${m.person}: ${m.product}`}>
                {#if doses.length === 0}
                  <p>No published table in the app matches this medicine (it matches by active ingredient or name). Follow the label, and ask a doctor or pharmacist.</p>
                {/if}
                {#each doses as d (d.key)}
                  <h3>{d.name}</h3>
                  {#if d.forPerson}<p><strong>For {m.person}: {d.forPerson}</strong> <span class="hint">({d.chosenBy})</span></p>{/if}
                  {#if d.childStrength}<p class="hint">{d.childStrength}</p>{/if}
                  <p>Adults, for reference: {d.adult}</p>
                  {#each d.cautions as c (c)}<p class="hint">{c}</p>{/each}
                  <p class="hint">Sources: {d.sources.map((s) => `${s.org}, "${s.title}" (${s.country})`).join('; ')}.</p>
                {/each}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/each}

  <details class="card" ontoggle={loadRef}>
    <summary><h2 class="inline">Children's dosing reference</h2></summary>
    {#if !ref}
      {#if refOpen}<p role="status">Loading…</p>{/if}
    {:else}
      <p>{ref.about}</p>
      <h3>Never</h3>
      <ul>
        {#each ref.never as [text, src] (text)}<li>{text} <span class="hint">({src.org})</span></li>{/each}
      </ul>
      <h3>Under 2, when no doctor or pharmacist can be reached</h3>
      <p>
        In an emergency you may have to decide alone, at your own risk. These are the doses published sources still give for babies and toddlers.
        Where no source gives one, the app gives none: an adult dose scaled down is a guess, and for some medicines (cough and cold, antihistamines)
        no safe infant dose is known at all.
      </p>
      <ul>
        {#each ref.guides as g (g.key)}<li><strong>{g.name}:</strong> {g.under2}</li>{/each}
      </ul>
      {#each ref.guides as g (g.key)}
        <h3>{g.name}</h3>
        <p class="hint">{g.purpose}. Adults: {g.adult}</p>
        {#if g.childRule}<p class="hint">{g.childRule}</p>{/if}
        {#if g.childStrength}<p class="hint">{g.childStrength}</p>{/if}
        <table class="data">
          <caption class="sr-only">{g.name} by weight or age</caption>
          <thead><tr><th scope="col">Weight or age</th><th scope="col">Dose</th></tr></thead>
          <tbody>{#each g.table as [who, dose] (who)}<tr><th scope="row">{who}</th><td>{dose}</td></tr>{/each}</tbody>
        </table>
        <p class="hint">Sources: {g.sources.map((s) => `${s.org}, "${s.title}" (${s.country})`).join('; ')}.</p>
      {/each}
      <h3>The old rules</h3>
      <p class="hint">{ref.oldRules}</p>
    {/if}
  </details>
{/if}

<style>
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(15rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .plain {
    list-style: none;
    padding: 0;
  }
  .plain > li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  button.link {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--accent);
    text-decoration: underline;
  }
  fieldset {
    border: none;
    padding: 0;
  }
  .dose {
    border-left: 4px solid var(--border);
    padding-left: 1rem;
    margin-top: 0.5rem;
  }
  h2.inline {
    display: inline;
  }
</style>
