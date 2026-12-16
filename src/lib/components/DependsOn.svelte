<!--
  What depends on what (batch H, P1; complexity/mod.rs). The household's systems
  (fridge, furnace, phone charging...) each list what they need to run: grid
  power, city water, fuel, internet, cell service, a person, or another system.
  Backups are inventory items (counted only while some are on hand) or a note.
  Below the list, "If this fails" follows each failure round by round:

      Grid power ──► round 1: Phone charging, Refrigerator...
                     round 2: Cell phones (it needs Phone charging)
-->
<script lang="ts">
  import {
    api, errorText, NEED_KINDS, type Cascade, type HouseholdSystem, type NeedKind, type Person, type ProductRow, type SystemBackup, type SystemInput,
  } from '../api';
  import { announce } from '../stores/announce.svelte';
  import Cue from './Cue.svelte';

  let systems = $state<HouseholdSystem[]>([]);
  let cascades = $state<Cascade[]>([]);
  let people = $state<Person[]>([]);
  let products = $state<ProductRow[]>([]);
  let loadErr = $state('');

  async function load() {
    try {
      [systems, cascades, people, products] = await Promise.all([api.householdSystems(), api.cascades(), api.household(), api.products(null, null)]);
    } catch (e) {
      loadErr = errorText(e);
    }
  }
  load();

  const BASIC = NEED_KINDS.filter(([k]) => k !== 'person' && k !== 'system');
  const kindLabel = (k: NeedKind) => NEED_KINDS.find(([x]) => x === k)?.[1] ?? k;

  // ----- the form: one system at a time
  let editing = $state<string | null>(null); // a system id, or 'new'
  let form = $state<SystemInput>({ name: '', needs: [], backups: [], vital: false, notes: null });
  let err = $state('');

  function open(s: HouseholdSystem | null) {
    err = '';
    editing = s ? s.id : 'new';
    form = s
      ? { name: s.name, needs: s.needs.map((n) => ({ ...n })), backups: s.backups.map((b) => ({ ...b })), vital: s.vital, notes: s.notes }
      : { name: '', needs: [], backups: [], vital: false, notes: null };
    queueMicrotask(() => document.getElementById('sys-name')?.focus());
  }

  const has = (kind: NeedKind, ref: string | null = null) => form.needs.some((n) => n.kind === kind && n.ref === ref);
  function toggle(kind: NeedKind, ref: string | null, on: boolean) {
    form.needs = on ? [...form.needs, { kind, ref }] : form.needs.filter((n) => !(n.kind === kind && n.ref === ref));
  }
  // The kinds a backup can cover: what the system needs.
  const coverable = $derived([...new Set(form.needs.map((n) => n.kind))]);
  const coverOptions = $derived<NeedKind[]>(coverable.length ? coverable : ['power']);
  function addBackup() {
    const covers = coverable[0] ?? 'power';
    form.backups = [...form.backups, { covers, productId: null, note: null } as SystemBackup];
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    try {
      await api.saveHouseholdSystem(editing === 'new' ? null : editing, $state.snapshot(form));
      announce(`${form.name.trim()} saved.`);
      editing = null;
      await load();
    } catch (x) {
      err = errorText(x);
    }
  }
  async function remove() {
    if (!editing || editing === 'new') return;
    const name = form.name;
    await api.deleteHouseholdSystem(editing);
    announce(`${name} removed.`);
    editing = null;
    await load();
  }
  const others = $derived(systems.filter((s) => s.id !== editing));
</script>

<section class="card" aria-labelledby="depends-h">
  <h2 id="depends-h">What depends on what</h2>
  <p class="hint">
    Each system at home and what it needs to run. When one thing fails, everything that needs it fails too, and then
    whatever needs <em>those</em>: a cascade. A backup on hand stops it. Edit or remove the starters to fit your home.
  </p>
  {#if loadErr}<p class="error" role="alert">{loadErr}</p>{/if}

  <table class="data">
    <caption class="sr-only">Household systems, what each needs, and its backups</caption>
    <thead><tr><th scope="col">System</th><th scope="col">Needs</th><th scope="col">Backups</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
    <tbody>
      {#each systems as s (s.id)}
        <tr>
          <th scope="row">{s.name}{#if s.vital} <Cue status="low" label="VITAL" />{/if}</th>
          <td>{s.needsText.join(', ') || '—'}</td>
          <td>
            {#each s.backupsText as b, i (i)}
              <div>{kindLabel(b.covers)}: {b.text}{#if !b.usable} <Cue status="out" label="NOT USABLE" />{/if}</div>
            {:else}—{/each}
          </td>
          <td><button type="button" aria-label={`Edit ${s.name}`} onclick={() => open(s)}>Edit</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if editing === null}
    <p><button type="button" onclick={() => open(null)}>Add a system</button></p>
  {/if}

  {#if editing !== null}
    <form class="sysform" onsubmit={save} aria-labelledby="sysform-h">
      <h3 id="sysform-h">{editing === 'new' ? 'A new system' : `Edit ${systems.find((s) => s.id === editing)?.name ?? ''}`}</h3>
      <div class="field"><label for="sys-name">Name</label><input id="sys-name" type="text" bind:value={form.name} placeholder="Furnace" /></div>
      <label class="check"><input type="checkbox" bind:checked={form.vital} /> Vital: life or health depends on it</label>

      <fieldset>
        <legend>What it needs to run</legend>
        {#each BASIC as [k, label] (k)}
          <label class="check"><input type="checkbox" checked={has(k)} onchange={(e) => toggle(k, null, e.currentTarget.checked)} /> {label}</label>
        {/each}
        {#if people.length}
          <p class="sub">A person (if they are away, ill or hurt)</p>
          {#each people as p (p.id)}
            <label class="check"><input type="checkbox" checked={has('person', p.id)} onchange={(e) => toggle('person', p.id, e.currentTarget.checked)} /> {p.name}</label>
          {/each}
        {/if}
        {#if others.length}
          <p class="sub">Another system</p>
          {#each others as o (o.id)}
            <label class="check"><input type="checkbox" checked={has('system', o.id)} onchange={(e) => toggle('system', o.id, e.currentTarget.checked)} /> {o.name}</label>
          {/each}
        {/if}
      </fieldset>

      <fieldset>
        <legend>Backups</legend>
        <p class="hint">An item from inventory (counted only while some are on hand), or a note such as "the neighbor's generator, by agreement".</p>
        {#each form.backups as b, i (i)}
          <div class="row backup">
            <div class="field">
              <label for={`bk-covers-${i}`}>Covers</label>
              <select id={`bk-covers-${i}`} bind:value={b.covers}>
                {#each coverOptions as k (k)}<option value={k}>{kindLabel(k)}</option>{/each}
              </select>
            </div>
            <div class="field">
              <label for={`bk-item-${i}`}>Item</label>
              <select id={`bk-item-${i}`} bind:value={b.productId}>
                <option value={null}>No item</option>
                {#each products as p (p.id)}<option value={p.id}>{p.brand ? `${p.brand} ` : ''}{p.name} ({p.onHand} on hand)</option>{/each}
              </select>
            </div>
            <div class="field"><label for={`bk-note-${i}`}>Note</label><input id={`bk-note-${i}`} type="text" bind:value={b.note} /></div>
            <button type="button" aria-label={`Remove backup ${i + 1}`} onclick={() => (form.backups = form.backups.filter((_, j) => j !== i))}>Remove</button>
          </div>
        {/each}
        <button type="button" onclick={addBackup} disabled={!form.needs.length}>Add a backup</button>
        {#if !form.needs.length}<span class="hint"> Choose what it needs first.</span>{/if}
      </fieldset>

      <div class="field"><label for="sys-notes">Notes</label><textarea id="sys-notes" rows="2" bind:value={form.notes}></textarea></div>
      {#if err}<p class="error" role="alert">{err}</p>{/if}
      <div class="row">
        <button type="submit">Save</button>
        <button type="button" onclick={() => (editing = null)}>Cancel</button>
        {#if editing !== 'new'}<button type="button" class="danger" onclick={remove}>Remove this system</button>{/if}
      </div>
    </form>
  {/if}
</section>

<section class="card" aria-labelledby="cascade-h">
  <h2 id="cascade-h">If this fails</h2>
  <p class="hint">Round 1 fails directly; round 2 fails because something in round 1 did. The widest failures come first.</p>
  {#each cascades as c (c.input)}
    <details>
      <summary>
        If <strong>{c.input}</strong> fails: {c.fails.length} system{c.fails.length === 1 ? '' : 's'} down{#if c.depth > 1}, in {c.depth} rounds{/if}{#if c.fails.some((f) => f.vital)}, <span class="vital">including vital ones</span>{/if}{#if c.covered.length}; {c.covered.length} kept running by a backup{/if}
      </summary>
      {#if c.fails.length}
        <ol class="rounds">
          {#each Array.from({ length: c.depth }, (_, i) => i + 1) as n (n)}
            <li>
              Round {n}:
              {c.fails.filter((f) => f.round === n).map((f) => `${f.system}${f.vital ? ' (vital)' : ''}${n > 1 ? ` (${f.because})` : ''}`).join('; ')}
            </li>
          {/each}
        </ol>
      {/if}
      {#each c.covered as k (k.system)}<p class="kept">{k.system} keeps running on {k.by}.</p>{/each}
    </details>
  {:else}
    <p>No system lists a need yet.</p>
  {/each}
</section>

<style>
  .sysform {
    border: 1px solid var(--border);
    padding: 0.6rem 0.9rem;
    margin-top: 0.75rem;
  }
  .check {
    display: block;
    margin: 0.2rem 0;
  }
  .sub {
    margin: 0.5rem 0 0.1rem;
    font-weight: 700;
  }
  .backup {
    align-items: flex-end;
    flex-wrap: wrap;
  }
  details {
    border-bottom: 1px solid var(--divider);
    padding: 0.35rem 0;
  }
  .rounds {
    list-style: none;
    padding-left: 1rem;
  }
  .vital {
    font-weight: 700;
  }
  .kept {
    margin: 0.2rem 0 0.2rem 1rem;
  }
</style>
