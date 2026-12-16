<!--
  Bug-out (docs/bugout-design.md). A section of its own, linked with
  Emergency Plans (user decision). Part A:
    1. Carry capacity first: each household member (body weight × ability) and
       each cooperating relation (their stated limit), what they carry, and the
       household total (user, round 4).
    2. Kits: each a storage location with a kind, purpose, days, owner and
       carrier; packing is a Move in Inventory; a weighed bag wins.
    3. Everything marked for bug-out, packed or grabbed, as a list to organize.
-->
<script lang="ts">
  import { api, errorText, today, type StartLine, type BugoutView, type Contact, type Kit, type KitInput, type LocationRow, type Person } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, openProduct } from '../stores/nav.svelte';
  import { G_PER_LB, WEIGHT_UNITS, toGrams, weightText, type WeightUnit } from '../units';
  import { fmt } from '../entry';
  import Cue from '../components/Cue.svelte';
  import PackChecklist from '../components/PackChecklist.svelte';
  import GrabList from '../components/GrabList.svelte';
  import { emergency, toggleEmergency } from '../stores/emergency.svelte';
  import Vehicles from '../components/Vehicles.svelte';
  import { openWhereAmI } from '../stores/where.svelte';
  import PapersCard from '../components/PapersCard.svelte';

  /** Kits (planning, under Inventory) or Bug out (the act of leaving, in the lower-left corner). */
  let { part }: { part: 'kits' | 'leave' } = $props();

  let v = $state<BugoutView | null>(null);
  let startLines = $state<StartLine[]>([]);
  let household = $state<Person[]>([]);
  let contacts = $state<Contact[]>([]);
  let locations = $state<LocationRow[]>([]);
  let loadError = $state('');
  let msg = $state('');
  let msgErr = $state(false);

  async function load() {
    try {
      [v, household, contacts, locations, startLines] = await Promise.all([api.bugoutView(), api.household(), api.contacts(), api.locations(), api.startOver()]);
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  function say(text: string, err = false) {
    msg = text;
    msgErr = err;
    announce(text);
  }
  async function act(fn: () => Promise<unknown>, done: string) {
    try {
      await fn();
      await load();
      say(done);
      return true;
    } catch (e) {
      say(errorText(e), true);
      return false;
    }
  }

  const kitLocations = $derived(new Set(v?.kits.map((k) => k.locationId) ?? []));
  const relations = $derived(contacts.filter((c) => !c.household && c.consent));
  const lb = (g: number | null | undefined) => (g == null ? '' : weightText(g));

  // ----- carry capacity
  async function setAbility(personId: string, name: string, value: string) {
    const custom = value === 'custom';
    await act(
      () => api.setCarry(personId, custom ? { ability: 'normal', pct: 15 } : { ability: value, pct: null }),
      custom ? `${name}: an exact percent; change it beside the level.` : `${name}: ${v?.abilities.find((a) => a[0] === value)?.[1] ?? value}.`,
    );
  }
  async function setPct(personId: string, name: string, ability: string, pct: number) {
    await act(() => api.setCarry(personId, { ability, pct }), `${name}: ${pct}% of body weight.`);
  }
  let relId = $state('');
  let relLb = $state<number | null>(null);
  async function addRelation(e: Event) {
    e.preventDefault();
    if (!relId || relLb == null) return;
    const name = relations.find((c) => c.id === relId)?.name ?? '';
    if (await act(() => api.setCarry(relId, { limitG: Number(relLb) * G_PER_LB }), `${name} can carry ${relLb} lb.`)) {
      relId = '';
      relLb = null;
    }
  }

  // ----- kits
  const blank = (): KitInput => ({ kind: 'go_bag', name: '', purpose: null, days: null, ownerId: null, carrierId: null, keptIn: null, tier: null, notes: null });
  let kf = $state<KitInput | null>(null);
  let editing = $state<string | null>(null);
  const kindInfo = (k: string) => v?.kinds.find((x) => x[0] === k);
  function newKit() {
    kf = blank();
    editing = null;
    queueMicrotask(() => document.getElementById('kf-kind')?.focus());
  }
  function editKit(k: Kit) {
    kf = { kind: k.kind, name: k.name, purpose: k.purpose, days: k.days, ownerId: k.ownerId, carrierId: k.carrierId, keptIn: k.keptIn, tier: k.tier, notes: k.notes };
    editing = k.id;
    queueMicrotask(() => document.getElementById('kf-kind')?.focus());
  }
  /** Go: declare an evacuation and open Emergency mode (bug-out part B). */
  async function goNow() {
    try {
      const s = await api.emergencyState();
      if (!s.active) await api.startEmergency('bug_out', '3');
      if (!emergency.open) toggleEmergency();
    } catch (e) {
      say(errorText(e), true);
    }
  }

  /** The scale weight, entered with the kit (user: weight before saving). */
  let kfW = $state<number | null>(null);
  let kfWU = $state<WeightUnit>('lb');
  /** The kit being packed from its checklist. */
  let packing = $state<string | null>(null);
  const limitOf = (k: Kit) => v?.capacity.carriers.find((c) => c.personId === k.carrierId)?.limitG ?? null;
  async function saveKit(e: Event) {
    e.preventDefault();
    if (!kf) return;
    const days = kf.days == null || (kf.days as unknown) === '' ? null : Number(kf.days);
    const grams = kfW == null || (kfW as unknown) === '' ? null : toGrams(Number(kfW), kfWU);
    const ok = await act(async () => {
      const id = await api.saveKit(editing, { ...$state.snapshot(kf!), days });
      if (grams != null) await api.weighKit(id, grams);
      if (!editing) packing = id;
    }, editing ? 'Kit saved.' : 'Kit made. Tick what goes in it below.');
    if (ok) {
      kf = null;
      kfW = null;
    }
  }

  let weighing = $state<string | null>(null);
  let wAmt = $state<number | null>(null);
  let wUnit = $state<WeightUnit>('lb');
  async function weigh(e: Event, k: Kit) {
    e.preventDefault();
    const g = wAmt == null || (wAmt as unknown) === '' ? null : toGrams(Number(wAmt), wUnit);
    if (await act(() => api.weighKit(k.id, g), g == null ? `${k.name}: back to the calculated weight.` : `${k.name} weighs ${weightText(g)}.`)) weighing = null;
  }
</script>

<h1 id="screen-title" tabindex="-1">{part === 'kits' ? 'Kits' : 'Bug out'}</h1>
{#if part === 'kits'}<p class="hint"><strong>Kits are for bugging out</strong>: each backpack and vehicle keeps its own stock, apart from what stays home. Staying put draws on <button type="button" class="linkish" onclick={() => go('inventory')}>Inventory (hunkering down) ›</button></p>{/if}
<p class="hint">{part === 'kits' ? 'Planning what goes: how much each person can safely carry, then each kit with what is in it and what it weighs.' : 'Leaving home: everything packed in a kit or marked to grab on the way out, and who carries it.'}</p>
<!-- Audit P3 (2026-12-11): the two entries point to each other. -->
<p class="cross">{#if part === 'kits'}Leaving now? <button type="button" class="linkish" onclick={() => go('bugout')}>Bug out ›</button>{:else}What goes? <button type="button" class="linkish" onclick={() => go('kits')}>Kits ›</button>{/if}</p>
<p><button type="button" onclick={openWhereAmI}>Where am I now</button> <span class="hint">On the move: set where you are, and see home, the meeting points and the towns in reach on foot.</span></p>
{#if msg}<p class={msgErr ? 'error' : 'ok'} role={msgErr ? 'alert' : 'status'}>{msg}</p>{/if}

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if v}
  {#if part === 'kits'}
  <!-- ---------------------------------------------------------- 1. capacity (Kits) -->
  <section class="card" aria-labelledby="cap-h">
    <h2 id="cap-h">1. How much can we carry?</h2>
    <p class="big">
      Safe to carry, all together: <strong>{lb(v.capacity.totalLimitG)}</strong>. Carrying now: <strong>{lb(v.capacity.totalLoadG)}</strong>.
    </p>
    <p class="hint">
      Each person’s limit is a share of their body weight: Can’t carry 0%, Light 7.5%, Normal 15%, Strong 30%, or an exact percent.
      Normal is the American Academy of Pediatrics’ limit for children [3], used for adults until a source is found; the levels are household judgments.
    </p>
    {#if v.capacity.missingWeight.length}<p><Cue status="unmeasured" label="NO WEIGHT" /> Add a body weight on Household for: {v.capacity.missingWeight.join(', ')}.</p>{/if}
    <div class="table-scroll">
    <table class="data">
      <caption class="sr-only">Carry capacity for each person</caption>
      <thead>
        <tr><th scope="col">Person</th><th scope="col" class="num">Age</th><th scope="col" class="num">Body weight</th><th scope="col">Ability</th><th scope="col" class="num">Safe limit</th><th scope="col">Carries</th><th scope="col" class="num">Load</th><th scope="col">Status</th></tr>
      </thead>
      <tbody>
        {#each v.capacity.carriers as c (c.personId)}
          <tr>
            <th scope="row">{c.name}{c.household ? '' : ' (cooperating)'}</th>
            <td class="num">{c.ageYears ?? ''}</td>
            <td class="num">{c.bodyWeightG != null ? `${fmt(c.bodyWeightG / G_PER_LB, 0)} lb` : ''}</td>
            <td>
              {#if c.household}
                <div class="row tight">
                  <select aria-label={`${c.name}: ability to carry`} value={c.customPct ? 'custom' : c.ability} onchange={(e) => setAbility(c.personId, c.name, (e.currentTarget as HTMLSelectElement).value)}>
                    {#each v.abilities as [k, l, p] (k)}<option value={k}>{l} ({p}%)</option>{/each}
                    <option value="custom">Exact percent</option>
                  </select>
                  {#if c.customPct}
                    <input type="number" min="0" max="100" step="any" aria-label={`${c.name}: percent of body weight`} value={c.pct} onchange={(e) => setPct(c.personId, c.name, c.ability, Number((e.currentTarget as HTMLInputElement).value))} />%
                  {/if}
                </div>
              {:else}
                Their stated limit
                <button type="button" onclick={() => act(() => api.setCarry(c.personId, { limitG: null }), `${c.name} is no longer counted.`)} aria-label={`Stop counting ${c.name}`}>Remove</button>
              {/if}
            </td>
            <td class="num">{lb(c.limitG)}</td>
            <td>{c.carries.join(', ')}</td>
            <td class="num">{c.loadG ? lb(c.loadG) : ''}</td>
            <td>{#if c.limitG == null}<Cue status="unmeasured" />{:else if c.over}<Cue status="out" label="OVER" />{:else}<Cue status="ok" />{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    </div>
    {#if v.capacity.uncarried.length}<p><Cue status="low" label="NO CARRIER" /> Nobody carries: {v.capacity.uncarried.join(', ')} ({lb(v.capacity.uncarriedG)}).</p>{/if}
    <form class="sub row tight" onsubmit={addRelation} aria-label="Add a cooperating relation">
      <div class="field">
        <label for="rel-p">Cooperating relation</label>
        <select id="rel-p" bind:value={relId}><option value="">Choose…</option>{#each relations as c (c.id)}<option value={c.id}>{c.name} ({c.circle})</option>{/each}</select>
      </div>
      <div class="field"><label for="rel-lb">Says they can carry (lb)</label><input id="rel-lb" type="number" min="0" step="any" bind:value={relLb} /></div>
      <button type="submit" disabled={!relId || relLb == null}>Count them</button>
      <p class="hint full">Only contacts who have agreed to cooperate (consent on their contact in Relationships) are listed. Only their stated limit is kept.</p>
    </form>
  </section>

  <Vehicles />

  <!-- ---------------------------------------------------------- 3. kits (2. vehicles, above) -->
  <section class="card" aria-labelledby="kits-h">
    <h2 id="kits-h">3. Kits</h2>
    <p class="hint">Each kit has a purpose; what goes in it follows from that. <strong>Pack</strong> opens a checklist of everything in inventory: tick what goes in, set how many, save once. A bag weighed on a scale counts over the calculated weight.</p>
    <PapersCard nested papers={v.papers} line={startLines.find((l) => l.n === 1)} onchecked={load} />
    {#if v.kits.length === 0}<p class="hint">No kits yet.</p>{/if}
    <ul class="kits">
      {#each v.kits as k (k.id)}
        <li>
          <h3>{k.name}</h3>
          <p class="hint">{k.kindLabel}{k.days ? ` · ${k.days} day${k.days === 1 ? '' : 's'}` : ''}{k.keptInPath ? ` · kept in ${k.keptInPath}` : ''}</p>
          {#if k.purpose}<p>{k.purpose}</p>{/if}
          {#if k.check?.length}
            {@const gaps = k.check.filter((f) => !f.ok)}
            <ul class="needs" aria-label={`What ${k.name} needs`}>
              {#each k.check as f (f.key)}<li title={f.have.join(", ")}><Cue status={f.ok ? "ok" : "out"} label={f.ok ? "HAS" : "MISSING"} /> {f.label}</li>{/each}
            </ul>
            {#if gaps.length}<p class="hint">{k.name}: no {gaps.map((f) => f.label.toLowerCase()).join(", no ")}.{gaps.some((f) => f.key === "documents") ? " Documents and cash count when an item is named for them (passport, ID, deed, cash); otherwise check them by hand." : ""}</p>{:else}<p class="hint">Everything this kind of kit needs is packed.</p>{/if}
          {/if}
          <p>
            Belongs to {k.owner ?? 'the household'}; carried by {k.carrier ?? 'nobody yet'}.
            Weight: <strong>{lb(k.weightG)}</strong>
            {#if k.weighedG != null}<span class="hint">(weighed {k.weighedOn}; the items add up to {lb(k.computedG)})</span>
            {:else}<span class="hint">(calculated{k.unweighedItems ? `; ${k.unweighedItems} item${k.unweighedItems === 1 ? ' has' : 's have'} no weight` : ''})</span>{/if}
          </p>
          {#if k.items.length}
            <table class="data">
              <caption class="sr-only">In {k.name}</caption>
              <thead><tr><th scope="col">Item</th><th scope="col" class="num">How many</th><th scope="col" class="num">Weight</th></tr></thead>
              <tbody>
                {#each k.items as i (i.productId)}
                  <tr><td><button type="button" class="linkish" onclick={() => openProduct(i.productId)}>{i.name}</button></td><td class="num">{fmt(i.quantity, 2)} {i.unit}</td><td class="num">{i.weightG == null ? 'no weight' : lb(i.weightG)}</td></tr>
                {/each}
              </tbody>
            </table>
          {:else}<p class="hint">Empty.</p>{/if}
          <div class="row">
            <button type="button" class="primary" onclick={() => (packing = packing === k.id ? null : k.id)} aria-expanded={packing === k.id} aria-label={`Pack ${k.name}`}>Pack</button>
            <button type="button" onclick={() => { weighing = k.id; wAmt = k.weighedG != null ? Number((k.weighedG / G_PER_LB).toFixed(2)) : null; wUnit = 'lb'; }} aria-label={`Weigh ${k.name}`}>Weigh</button>
            <button type="button" onclick={() => editKit(k)} aria-label={`Edit ${k.name}`}>Edit</button>
            <button type="button" onclick={() => act(() => api.deleteKit(k.id), `Removed ${k.name}.`)} aria-label={`Remove ${k.name}`}>Remove</button>
          </div>
          {#if weighing === k.id}
            <form class="sub row tight" onsubmit={(e) => weigh(e, k)} aria-label={`Weigh ${k.name}`}>
              <div class="field"><label for="w-amt">Weight on the scale</label><input id="w-amt" type="number" min="0" step="any" bind:value={wAmt} /></div>
              <div class="field"><label for="w-u">Unit</label><select id="w-u" bind:value={wUnit}>{#each WEIGHT_UNITS as [u, l] (u)}<option value={u}>{l}</option>{/each}</select></div>
              <button type="submit" class="primary">Save the weight</button>
              <button type="button" onclick={() => (weighing = null)}>Cancel</button>
            </form>
          {/if}
          {#if packing === k.id}
            <PackChecklist kit={k} limitG={limitOf(k)} onclose={async (changed, m) => { packing = null; if (changed) await load(); if (m) say(m); }} />
          {/if}
          {#if editing === k.id && kf}{@render kitForm()}{/if}
        </li>
      {/each}
    </ul>
    {#if kf && editing === null}{@render kitForm()}{:else if !kf}<button type="button" onclick={newKit}>Make a kit</button>{/if}
  </section>

  <!-- ---------------------------------------------------------- start over (a reset, not a step: last) -->
  <section class="card" aria-labelledby="so-h">
    <h2 id="so-h">Start over</h2>
    <p class="hint">What lets the family rebuild with nothing else. Each line shows what you already have toward it and whether any is packed in a kit. A start-over kit is checked against all of them.</p>
    <ol class="startover">
      {#each startLines as l (l.n)}
        <li>
          <div class="so-head"><strong>{l.title}</strong> {#if l.packed}<Cue status="ok" label="PACKED" />{:else if l.have.length}<Cue status="low" label="HAVE, NOT PACKED" />{:else}<Cue status="out" label="NONE" />{/if}</div>
          <p>{l.recommend} <span class="hint">({l.source})</span></p>
          {#if l.have.length}<p class="hint">You have: {l.have.map((h) => (h.kit ? `${h.name} (in ${h.kit})` : h.name)).join("; ")}.</p>{/if}
        </li>
      {/each}
    </ol>
  </section>

  {:else}
  <!-- ---------------------------------------------------------- the list to go (Bug out) -->
  <div class="go row">
    <button type="button" class="danger" onclick={goNow}>Go: declare an evacuation</button>
    <span class="hint">Opens Emergency mode with the grab list and the evacuation plan's steps.</span>
  </div>

  <GrabList people={[...household.map((p) => ({ id: p.id, name: p.name })), ...relations.map((c) => ({ id: c.id, name: `${c.name} (${c.circle})` }))]}>
    {#snippet afterFirst()}
      <PapersCard papers={v!.papers} line={startLines.find((l) => l.n === 1)} onchecked={load} />
    {/snippet}
  </GrabList>

  <p class="row"><button type="button" onclick={() => go('bugouttest')}>Test this bug-out</button> <span class="hint">On the Bug-Out Test, under Assessment: what runs out first at 1, 3, 7 and 30 days.</span></p>

  {/if}

  <section class="card" aria-labelledby="bo-src-h">
    <h2 id="bo-src-h">Sources</h2>
    <ol class="sources">{#each v.sources as s (s.n)}<li value={s.n}>{s.title}. {s.url}</li>{/each}</ol>
    <p class="hint">Liquids weigh as water unless the item names a fuel or gives its own weight. Food liquids (oils, honey, syrup) have no source read yet.</p>
  </section>
{/if}

{#snippet kitForm()}
  {#if kf && v}
    <form class="sub" onsubmit={saveKit} aria-label={editing ? 'Edit the kit' : 'New kit'}>
      <div class="grid">
        <div class="field">
          <label for="kf-kind">Kind of kit</label>
          <select id="kf-kind" bind:value={kf.kind}>{#each v.kinds as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
          <span class="hint">{kindInfo(kf.kind)?.[2]}</span>
        </div>
        <div class="field"><label for="kf-name">Name (optional)</label><input id="kf-name" type="text" bind:value={kf.name} placeholder="For example: Go-bag, Jacob" /></div>
        <div class="field">
          <label for="kf-owner">Whose kit</label>
          <select id="kf-owner" bind:value={kf.ownerId}><option value={null}>The household</option>{#each household as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
        </div>
        <div class="field">
          <label for="kf-carrier">Who carries it</label>
          <select id="kf-carrier" bind:value={kf.carrierId}>
            <option value={null}>Nobody yet</option>
            {#each household as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
            {#each relations as c (c.id)}<option value={c.id}>{c.name} ({c.circle})</option>{/each}
          </select>
          <span class="hint">A parent can carry a child’s bag.</span>
        </div>
        <div class="field"><label for="kf-w">Weight on the scale, if weighed</label><input id="kf-w" type="number" min="0" step="any" bind:value={kfW} /></div>
        <div class="field"><label for="kf-wu">Unit</label><select id="kf-wu" bind:value={kfWU}>{#each WEIGHT_UNITS as [u, l] (u)}<option value={u}>{l}</option>{/each}</select></div>
        <div class="field"><label for="kf-days">Days it covers</label><input id="kf-days" type="number" min="1" step="1" bind:value={kf.days} placeholder={String(kindInfo(kf.kind)?.[3] ?? '')} /></div>
        <div class="field">
          <label for="kf-kept">Kept in</label>
          <select id="kf-kept" bind:value={kf.keptIn}><option value={null}>Not chosen</option>{#each locations.filter((l) => !kitLocations.has(l.id)) as l (l.id)}<option value={l.id}>{l.path}</option>{/each}</select>
        </div>
      </div>
      <div class="field"><label for="kf-purpose">Purpose</label><input id="kf-purpose" type="text" bind:value={kf.purpose} placeholder={kindInfo(kf.kind)?.[2]} /></div>
      <div class="row"><button type="submit" class="primary">{editing ? 'Save the kit' : 'Make the kit'}</button><button type="button" onclick={() => (kf = null)}>Cancel</button></div>
    </form>
  {/if}
{/snippet}

<style>
  .big {
    font-size: 1.1rem;
  }
  .kits {
    list-style: none;
    padding: 0;
  }
  .kits > li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .needs {
    list-style: none;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem 1rem;
    margin: 0.3rem 0;
  }
  .startover li {
    margin: 0.5rem 0;
  }
  .startover p {
    margin: 0.15rem 0;
  }
  .so-head {
    display: flex;
    gap: 0.75rem;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .kits h3 {
    margin: 0 0 0.2rem;
  }
  .sub {
    margin: 0.75rem 0;
    padding: 0.5rem 1rem 1rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .tight {
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
  }
  .tight input[type='number'] {
    width: 5rem;
  }
  .full {
    flex-basis: 100%;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .ok {
    color: var(--ok);
  }
  .sources {
    font-size: 0.9rem;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    text-align: left;
  }
</style>
