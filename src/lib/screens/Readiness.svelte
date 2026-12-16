<!--
  Readiness in detail, opened from the dashboard. Four views:
    Days of supply   both headlines four ways, water, cooking fuel, limits, fat quality
    Lifelines        each lifeline's items and what sets its figure
    Pathways         every independent way each need is met; add produced, skill, community or grid ones
    Dependencies     the outside-dependencies map: risk, backup, and removal as progress
    Depends on       what each household system needs, and what fails next (batch H, DependsOn)
-->
<script lang="ts">
  import WhereThisSits from '../components/WhereThisSits.svelte';
  import { go, openStoves, pending } from '../stores/nav.svelte';
  import { api, errorText, today, type BugoutStatement, type DashboardData, type Dependency, type Errand, type NeedKey, type PathwayKind, type Headline } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { fmt } from '../entry';
  import Cue from '../components/Cue.svelte';
  import ReadinessNote from '../components/ReadinessNote.svelte';
  import DependsOn from '../components/DependsOn.svelte';

  type Tab = 'supply' | 'lifelines' | 'pathways' | 'dependencies' | 'whogoes' | 'depends';
  let tab = $state<Tab>('supply');
  // From the Dashboard's lifeline table (audit A2): Lifelines, at that lifeline.
  $effect(() => {
    const want = pending.lifeline;
    if (!want || !d) return;
    pending.lifeline = null;
    tab = 'lifelines';
    queueMicrotask(() => {
      const h = document.getElementById(`ll-${want}`);
      h?.scrollIntoView({ block: 'start' });
      h?.setAttribute('tabindex', '-1');
      h?.focus();
    });
  });
  // Audit A1 (author, 2026-12-11): a short line opens the second window to act on it, so this screen stays put.
  const short = (s: string) => s === 'low' || s === 'out';
  function goalFor(name: string, daysNow: number | null, lifeline: string | null, tier: number) {
    if (!d) return;
    const target = d.readiness.targetDays;
    const title = `${name}: reach ${target} days`;
    void api.asideOpen({
      kind: 'goal',
      title: `Make it a goal: ${name}`,
      goal: { title, lifeline, maslowTier: tier, notes: `From Readiness: ${name} lasts ${daysNow === null ? 'an unmeasured number of' : fmt(daysNow, 0)} days; the household's target is ${target}.` },
    }).catch((e) => (loadError = errorText(e)));
  }
  function shopFor(name: string, items: { productId: string; name: string }[], why: string) {
    void api.asideOpen({
      kind: 'shop',
      title: `Add to shopping trip: ${name}`,
      why,
      items: items.map((i) => ({ productId: i.productId, name: i.name, unit: '', amount: null })),
    }).catch((e) => (loadError = errorText(e)));
  }
  // If you leave (audit D1): what goes and what stays home, set out like a balance sheet.
  let leave = $state<BugoutStatement | null>(null);
  api.bugoutStatement().then((x) => (leave = x)).catch(() => {});
  const less = (n: number | null) => (n == null || n === 0 ? "—" : `(${fmt(n, 1)})`);
  let d = $state<DashboardData | null>(null);
  let deps = $state<Dependency[]>([]);
  let errands = $state<Errand[]>([]);
  // Names to suggest for who goes: the household, then the people in Relationships.
  let names = $state<string[]>([]);
  let loadError = $state('');
  async function load() {
    try {
      [d, deps, errands] = await Promise.all([api.dashboard(), api.dependencies(), api.errands()]);
      const [hh, cs] = await Promise.all([api.household().catch(() => []), api.contacts().catch(() => [])]);
      names = [...new Set([...hh.map((p) => p.name), ...cs.map((c) => c.name)])];
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  const days = (n: number | null | undefined) => (n === null || n === undefined ? '—' : `${fmt(n, n < 10 ? 1 : 0)}`);
  const KIND: Record<PathwayKind, string> = { stored: 'Stored', produced: 'Produced', skill: 'Skill', community: 'Community', grid: 'Grid' };
  const STATE_WORD: Record<string, string> = { none: 'NO PATHWAY', grid_only: 'GRID ONLY', single: 'SINGLE PATHWAY', two: 'TWO PATHWAYS', strong: 'STRONG' };
  const stateCue = (s: string) => (s === 'none' || s === 'grid_only' ? 'out' : s === 'single' ? 'low' : 'ok') as 'out' | 'low' | 'ok';

  // ----- pathways
  let pwNeed = $state<NeedKey>('water');
  let pwKind = $state<PathwayKind>('produced');
  let pwName = $state('');
  let pwErr = $state('');
  async function addPathway(e: SubmitEvent) {
    e.preventDefault();
    pwErr = '';
    try {
      await api.savePathway(null, { need: pwNeed, kind: pwKind, name: pwName });
      announce(`Pathway added: ${pwName}.`);
      pwName = '';
      await load();
    } catch (err) {
      pwErr = errorText(err);
    }
  }
  async function removePathway(id: string, name: string) {
    await api.deletePathway(id);
    announce(`Pathway removed: ${name}.`);
    await load();
  }

  // ----- dependencies
  let depErr = $state('');
  let newDep = $state('');
  async function saveDep(dep: Dependency, msg: string) {
    depErr = '';
    try {
      await api.saveDependency(dep.id, { name: dep.name, risk: dep.risk, backup: dep.backup, removedOn: dep.removedOn, notes: dep.notes });
      announce(msg);
      await load();
    } catch (err) {
      depErr = errorText(err);
    }
  }
  async function addDep(e: SubmitEvent) {
    e.preventDefault();
    depErr = '';
    try {
      await api.saveDependency(null, { name: newDep, risk: 'unknown', backup: null, removedOn: null, notes: null });
      announce(`Dependency added: ${newDep}.`);
      newDep = '';
      await load();
    } catch (err) {
      depErr = errorText(err);
    }
  }

  // ----- who goes? (author, 2026-12-01: the volunteer's dilemma)
  let goErr = $state('');
  let newErrand = $state('');
  async function saveErrand(e: Errand, msg: string) {
    goErr = '';
    try {
      await api.saveErrand(e.id, { name: e.name, goer: e.goer, backup: e.backup, notes: e.notes });
      announce(msg);
      errands = await api.errands();
    } catch (err) {
      goErr = errorText(err);
      errands = await api.errands();
    }
  }
  async function addErrand(e: SubmitEvent) {
    e.preventDefault();
    goErr = '';
    try {
      await api.saveErrand(null, { name: newErrand, goer: null, backup: null, notes: null });
      announce(`Errand added: ${newErrand}.`);
      newErrand = '';
      errands = await api.errands();
    } catch (err) {
      goErr = errorText(err);
    }
  }
  async function removeErrand(e: Errand) {
    await api.deleteErrand(e.id);
    announce(`Errand removed: ${e.name}.`);
    errands = await api.errands();
  }
  const unnamed = $derived(errands.filter((e) => !e.goer).length);
</script>

<!-- Both links, always (author, 2026-12-07: "I don't see two hyperlinks in Readiness"). -->
{#snippet stoveLinks()}
  <ul class="links">
    <li><button type="button" class="linkish" onclick={() => openStoves('top')}>Open Fuel & Heating</button> <span class="hint">to see how every figure is worked out</span></li>
    <li><button type="button" class="linkish" onclick={() => openStoves('add')}>Add a stove, heater or light</button> <span class="hint">that burns fuel</span></li>
  </ul>
{/snippet}

{#snippet headlineCells(h: Headline)}
  <td class="num">{days(h.days)}</td>
  <td class="num">{days(h.reducedDays)}</td>
{/snippet}

<h1 id="screen-title" tabindex="-1">Readiness</h1>
<WhereThisSits here="readiness" />

<div class="row tabs" role="group" aria-label="Readiness views">
  <button type="button" aria-pressed={tab === 'supply'} onclick={() => (tab = 'supply')}>Days of supply</button>
  <button type="button" aria-pressed={tab === 'lifelines'} onclick={() => (tab = 'lifelines')}>Lifelines</button>
  <button type="button" aria-pressed={tab === 'depends'} onclick={() => (tab = 'depends')}>What depends on what</button>
  <button type="button" aria-pressed={tab === 'dependencies'} onclick={() => (tab = 'dependencies')}>Outside dependencies</button>
  <button type="button" aria-pressed={tab === 'pathways'} onclick={() => (tab = 'pathways')}>Pathways</button>
  <button type="button" aria-pressed={tab === 'whogoes'} onclick={() => (tab = 'whogoes')}>Who goes?</button>
</div>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if !d}
  <p role="status">Loading…</p>
{:else if tab === 'supply'}
  {@const r = d.readiness}
  {#if r.incompleteProfiles.length}<p class="error" role="alert">Not counted until their profiles are finished: {r.incompleteProfiles.join(', ')}.</p>{/if}
  <section class="card" aria-labelledby="water-h">
    <h2 id="water-h">Water</h2>
    <dl class="facts">
      <dt>Stored water</dt><dd>{fmt(r.water.storedGal)} gal{r.water.capacityGal > r.water.storedGal ? ` (${fmt(r.water.storedGal)} of ${fmt(r.water.capacityGal)} gal filled)` : ''}</dd>
      <dt>Needed to prepare food</dt><dd>{fmt(r.water.prepGal, 1)} gal</dd>
      <dt>Days</dt><dd>{days(r.water.days)} <span class="hint">at {r.water.perPersonDayGal} gal per person per day (Ready.gov); never rationed</span></dd>
      <dt>Filter capacity left</dt><dd>{fmt(r.water.filterGal)} gal{r.water.filterDays !== null ? ` · ${days(r.water.filterDays)} days of purification` : ''}</dd>
    </dl>
    {#if r.water.days !== null && r.water.days < r.targetDays}
      {@const ll = r.lifelines.find((l) => l.id === 'food_water_shelter')}
      <p class="acts">Short of the {r.targetDays}-day target: <button type="button" onclick={() => goalFor('Water', r.water.days, 'food_water_shelter', 1)}>Make it a goal ›</button> <button type="button" onclick={() => shopFor('Water', (ll?.items ?? []).filter((i) => /water/i.test(i.name)), `Readiness: water lasts ${days(r.water.days)} days`)}>Add to shopping trip ›</button></p>
    {/if}
  </section>

  <section class="card" aria-labelledby="food-h">
    <h2 id="food-h">Food, in days</h2>
    <p class="hint">Set by whichever nutrient runs out first, for {r.members} household member{r.members === 1 ? '' : 's'}. Reduced rations: 2/3 of each person's daily energy need.</p>
    <div class="table-scroll"><table class="data">
      <caption class="sr-only">Food days: shelf-stable and with power, at normal intake and at reduced rations</caption>
      <thead>
        <tr><th scope="col">Headline</th><th scope="col" class="num">Shelf-stable</th><th scope="col" class="num">Reduced rations</th><th scope="col" class="num">If power holds</th><th scope="col" class="num">Reduced rations</th><th scope="col">Runs out first</th></tr>
      </thead>
      <tbody>
        <tr>
          <th scope="row">A: Calories and macros</th>
          {@render headlineCells(r.shelfStable.caloriesAndMacros)}
          {@render headlineCells(r.withPower.caloriesAndMacros)}
          <td>{r.shelfStable.caloriesAndMacros.limiting ?? '—'}</td>
        </tr>
        <tr>
          <th scope="row">B: Micronutrients</th>
          {@render headlineCells(r.shelfStable.micros)}
          {@render headlineCells(r.withPower.micros)}
          <td>
            {r.shelfStable.micros.limiting ?? '—'}
            {#if r.shelfStable.micros.limiting && r.shelfStable.micros.noData}<span class="hint"> ({r.shelfStable.micros.noData} of {r.shelfStable.micros.of} foods have no data for it)</span>{/if}
          </td>
        </tr>
      </tbody>
    </table></div>
    {#if r.shelfStable.tooLittleData.length}<p class="hint">Too little data to score (under half the food): {r.shelfStable.tooLittleData.join(', ')}.</p>{/if}
    {#if r.unknownServings.length}<p class="hint">Not counted until servings per container is entered: {r.unknownServings.join(', ')}.</p>{/if}
    {#if r.shelfStable.caloriesAndMacros.days !== null && r.shelfStable.caloriesAndMacros.days < r.targetDays}
      {@const ll = r.lifelines.find((l) => l.id === 'food_water_shelter')}
      <p class="acts">Short of the {r.targetDays}-day target: <button type="button" onclick={() => goalFor('Food', r.shelfStable.caloriesAndMacros.days, 'food_water_shelter', 1)}>Make it a goal ›</button> <button type="button" onclick={() => shopFor('Food', (ll?.items ?? []).filter((i) => !/water|filter/i.test(i.name)), `Readiness: food lasts ${days(r.shelfStable.caloriesAndMacros.days)} days`)}>Add to shopping trip ›</button></p>
    {/if}
    <details>
      <summary>Every nutrient, shelf-stable</summary>
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Days for each nutrient, shelf-stable food</caption>
        <thead><tr><th scope="col">Nutrient</th><th scope="col" class="num">Days</th><th scope="col" class="num">Reduced rations</th><th scope="col" class="num">Foods with no data</th></tr></thead>
        <tbody>
          {#each r.shelfStable.nutrients as n (n.key)}
            <tr><th scope="row">{n.name}</th><td class="num">{days(n.days)}</td><td class="num">{days(n.reducedDays)}</td><td class="num">{n.noData} of {n.of}{n.scored ? '' : ' (not scored)'}</td></tr>
          {/each}
        </tbody>
      </table></div>
    </details>
  </section>

  {#if leave && (leave.kits.length || leave.places.length)}
    <!-- Audit D1 (author, 2026-12-14: "the same flow as building an Income Statement or Balance Sheet"). Readiness
         keeps counting kit stock; this says what of it leaves with the household. -->
    <section class="card" aria-labelledby="leave-h">
      <h2 id="leave-h">If you leave</h2>
      <p class="hint">Every line is counted the same way, so they add up: water in gallons (1 a person a day), food in calories. If the household bugs out, the kits and the places ticked for bugging out go with it. The Water and Food cards above are stricter (they set aside water to cook with, and food counts protein and fat too), so their days can be lower.</p>
      <div class="table-scroll"><table class="data statement">
        <caption class="sr-only">Days on hand, less what leaves, equals what stays home</caption>
        <thead><tr><th scope="col">In days</th>{#each leave.rows as x (x.need)}<th scope="col" class="num">{x.need}</th>{/each}</tr></thead>
        <tbody>
          <tr><th scope="row">Total on hand</th>{#each leave.rows as x (x.need)}<td class="num">{days(x.total)}</td>{/each}</tr>
          <tr><th scope="row">Less: packed in kits</th>{#each leave.rows as x (x.need)}<td class="num">{less(x.kits)}</td>{/each}</tr>
          <tr><th scope="row">Less: in other bug-out places</th>{#each leave.rows as x (x.need)}<td class="num">{less(x.places)}</td>{/each}</tr>
          <tr class="sum"><th scope="row">Stays home if you leave</th>{#each leave.rows as x (x.need)}<td class="num">{days(x.stays)}</td>{/each}</tr>
        </tbody>
      </table></div>
      <p class="hint">
        Kits: {leave.kits.length ? leave.kits.join(', ') : 'none'}. Other bug-out places: {leave.places.length ? leave.places.join(', ') : 'none'}.
        <button type="button" class="linkish" onclick={() => go('bugouttest')}>Bug-Out Test ›</button>
        <button type="button" class="linkish" onclick={() => go('locations')}>Locations ›</button>
      </p>
    </section>
  {/if}

  <section class="card" aria-labelledby="cook-h">
    <h2 id="cook-h">Cooking, heating and lighting fuel</h2>
    {#if r.cooking.answers.length}
      <!-- Each fuel in one sentence (author, 2026-12-08), the same as Inventory › Fuel & Heating. -->
      <ul class="plain" aria-label="How long each fuel lasts">
        {#each r.cooking.answers as a, i (i)}<li>{a}</li>{/each}
      </ul>
    {/if}
    <p>
      Cooking fuel: {r.cooking.days !== null ? `${days(r.cooking.days)} days at the minutes a day entered for your stove.` : 'not measured.'}
      {r.cooking.foodsNeedingHeat} food{r.cooking.foodsNeedingHeat === 1 ? '' : 's'} need heat; they count only while the fuel lasts.
    </p>
    <p>Heating fuel: {#if r.cooking.heatingDays !== null}{days(r.cooking.heatingDays)} days at the hours a day entered for your heaters.{:else}not measured.{/if} {r.cooking.heatingNote ?? ''}</p>
    <p>Lighting fuel: {#if r.cooking.lightingDays !== null}{days(r.cooking.lightingDays)} days at the hours a day entered for your lights.{:else}not measured.{/if} {r.cooking.lightingNote ?? ''}</p>
    <p class="hint">Worked out on Fuel &amp; Heating, the same figures: a fuel that cooks, heats and lights counts everything that burns it.</p>
    {#if r.cooking.days !== null && r.cooking.days < r.targetDays}
      {@const ll = r.lifelines.find((l) => l.id === 'energy')}
      <p class="acts">Short of the {r.targetDays}-day target: <button type="button" onclick={() => goalFor('Cooking fuel', r.cooking.days, 'energy', 1)}>Make it a goal ›</button> <button type="button" onclick={() => shopFor('Cooking fuel', ll?.items ?? [], `Readiness: cooking fuel lasts ${days(r.cooking.days)} days`)}>Add to shopping trip ›</button></p>
    {/if}
    {@render stoveLinks()}
  </section>

  <section class="card" aria-labelledby="limits-h">
    <h2 id="limits-h">Limits (no days figure)</h2>
    {#if r.limits.length === 0}
      <p class="hint">Shown once there is food with calories and a household with energy needs.</p>
    {:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Daily intake from storage against limits</caption>
        <thead><tr><th scope="col">Nutrient</th><th scope="col" class="num">Per day from storage</th><th scope="col" class="num">Household limit</th><th scope="col">Status</th><th scope="col">Basis</th></tr></thead>
        <tbody>
          {#each r.limits as l (l.key)}
            <tr>
              <th scope="row">{l.name}</th>
              <td class="num">{fmt(l.perDay, 1)} {l.unit}</td>
              <td class="num">{l.limit === null ? '—' : `${fmt(l.limit, 1)} ${l.unit}`}</td>
              <td>{#if l.over}<Cue status="out" label="OVER" />{:else if l.limit !== null}<Cue status="ok" label="UNDER" />{:else}<span class="hint">—</span>{/if}</td>
              <td class="hint">{l.basis}</td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
    <h3>Fat quality</h3>
    <p>
      Saturated fat: {r.fatQuality.saturatedPct === null ? '—' : `${fmt(r.fatQuality.saturatedPct, 1)}% of calories`} <span class="hint">(Dietary Guidelines: under 10%)</span><br />
      Omega-6 to omega-3: {r.fatQuality.omega6To3 === null ? '—' : `${fmt(r.fatQuality.omega6To3, 1)} to 1`}
      <span class="hint">· fat data for {r.fatQuality.withData} of {r.fatQuality.of} foods</span>
    </p>
  </section>
{:else if tab === 'lifelines'}
  <ReadinessNote kind="lifelines" />
  {#each d.readiness.lifelines as l (l.id)}
    <section class="card" aria-labelledby={`ll-${l.id}`}>
      <h2 id={`ll-${l.id}`}>{l.name}</h2>
      <p>
        <Cue status={l.status} /> {days(l.days)} days{l.limiting ? `, limited by ${l.limiting}` : ''}{l.rung ? ` · reaches ${l.rung}` : ''}
        <span class="hint">· Maslow tier {l.maslowTier}</span>
      </p>
      {#if l.criticalUnrated.length}<p class="hint">Critical, but no use rate yet: {l.criticalUnrated.join(', ')}.</p>{/if}
      {#if short(l.status)}
        <p class="acts">
          <button type="button" onclick={() => goalFor(l.name, l.days, l.id, l.maslowTier)} aria-label={`Make ${l.name} a goal`}>Make it a goal ›</button>
          {#if l.items.length}<button type="button" onclick={() => shopFor(l.name, l.items.filter((i) => i.days === null || i.days < (d?.readiness.targetDays ?? 0)), `Readiness: ${l.name} lasts ${days(l.days)} days`)} aria-label={`Add ${l.name} items to the shopping trip`}>Add to shopping trip ›</button>{/if}
        </p>
      {/if}
      {#if l.figures?.length}
        <ul class="figures">
          {#each l.figures as f (f.name)}<li>{f.name}: {#if f.days !== null}{days(f.days)} days{:else}not measured.{/if} {#if f.note}<span class="hint">{f.note}</span>{/if}</li>{/each}
        </ul>
        {#if l.figures.some((f) => f.name.endsWith('fuel'))}{@render stoveLinks()}{/if}
      {/if}
      {#if l.items.length}
        <div class="table-scroll"><table class="data">
          <caption class="sr-only">Items serving {l.name}</caption>
          <thead><tr><th scope="col">Item</th><th scope="col">Critical</th><th scope="col" class="num">On hand</th><th scope="col" class="num">Days</th></tr></thead>
          <tbody>
            {#each l.items as i (i.productId)}
              <tr><th scope="row">{i.name}</th><td>{i.critical ? 'Yes' : 'No'}</td><td class="num">{fmt(i.onHand)}</td><td class="num">{days(i.days)}</td></tr>
            {/each}
          </tbody>
        </table></div>
      {:else}
        <p class="hint">No inventory serves this lifeline yet.</p>
      {/if}
    </section>
  {/each}
  <p class="hint">Only critical items with a use rate set a lifeline's days. Which inventory serves which lifeline is set in data/reference/lifelines.json.</p>
{:else if tab === 'pathways'}
  <ReadinessNote kind="pathways" />
  <form class="card" onsubmit={addPathway} aria-labelledby="addpw-h">
    <h2 id="addpw-h">Add a pathway</h2>
    <p class="hint">Stock on hand and skills held at Practiced or better are found automatically. Add the rest: a garden or well (produced), a neighbor or the parish (community), or the grid.</p>
    <div class="row">
      <div class="field">
        <label for="pw-need">Need</label>
        <select id="pw-need" bind:value={pwNeed}>{#each d.needs as n (n.need)}<option value={n.need}>{n.name}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="pw-kind">How it's met</label>
        <select id="pw-kind" bind:value={pwKind}>{#each Object.entries(KIND) as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
      </div>
      <div class="field grow"><label for="pw-name">Description</label><input id="pw-name" type="text" bind:value={pwName} /></div>
      <button type="submit" class="primary">Add pathway</button>
    </div>
    {#if pwErr}<p class="error" role="alert">{pwErr}</p>{/if}
  </form>
  {#each d.needs as n (n.need)}
    <section class="card" aria-labelledby={`need-${n.need}`}>
      <h2 id={`need-${n.need}`}>{n.name}</h2>
      <p><Cue status={stateCue(n.state)} label={STATE_WORD[n.state]} /> <span class="hint">Resilience {n.score} of 100 · {n.independent} independent pathway{n.independent === 1 ? '' : 's'}{n.grid ? ', plus the grid' : ''}</span></p>
      {#if n.pathways.length}
        <ul class="paths">
          {#each n.pathways as p, i (p.id ?? `${p.source}-${i}`)}
            <li>
              <span class="kind">{KIND[p.kind]}</span> {p.name}
              {#if p.id}<button type="button" onclick={() => removePathway(p.id!, p.name)} aria-label={`Remove pathway ${p.name}`}>Remove</button>{:else}<span class="hint">({p.source === 'skill' ? 'from Skills' : 'from inventory'})</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/each}
{:else if tab === 'depends'}
  <DependsOn />
{:else if tab === 'whogoes'}
  <section class="card" aria-labelledby="go-h">
    <h2 id="go-h">Who goes?</h2>
    <p class="hint">
      Some errands serve every household on the street. When the lights go out, someone must report it, and each
      household is tempted to wait for another to go; if all wait, no one goes. Name who goes, and a backup, before
      it happens. A neighbor's name is fine too, once they have agreed.
    </p>
    {#if errands.length}
      <p>
        {#if unnamed}<Cue status="low" label="NOT NAMED" /> No one is named for {unnamed} of {errands.length}.
        {:else}<Cue status="ok" label="NAMED" /> Someone is named for every errand.{/if}
      </p>
    {/if}
    <datalist id="go-names">{#each names as n (n)}<option value={n}></option>{/each}</datalist>
    <div class="table-scroll"><table class="data deps">
      <caption class="sr-only">Errands for the whole street, with who goes and a backup</caption>
      <thead><tr><th scope="col">Errand</th><th scope="col">Who goes</th><th scope="col">Backup</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
      <tbody>
        {#each errands as e (e.id)}
          <tr>
            <th scope="row">{e.name}</th>
            <td>
              <input type="text" list="go-names" aria-label={`Who goes: ${e.name}`} value={e.goer ?? ''} placeholder="No one yet"
                onchange={(ev) => saveErrand({ ...e, goer: ev.currentTarget.value.trim() || null }, `${e.name}: ${ev.currentTarget.value.trim() || 'no one'} goes.`)} />
            </td>
            <td>
              <input type="text" list="go-names" aria-label={`Backup: ${e.name}`} value={e.backup ?? ''}
                onchange={(ev) => saveErrand({ ...e, backup: ev.currentTarget.value.trim() || null }, `${e.name}: backup saved.`)} />
            </td>
            <td><button type="button" aria-label={`Remove ${e.name}`} onclick={() => removeErrand(e)}>Remove</button></td>
          </tr>
        {/each}
      </tbody>
    </table></div>
    {#if goErr}<p class="error" role="alert">{goErr}</p>{/if}
    <form class="row" onsubmit={addErrand}>
      <div class="field"><label for="go-new">Another errand</label><input id="go-new" type="text" bind:value={newErrand} /></div>
      <button type="submit">Add</button>
    </form>
    <p class="hint">Reports › Focal points lists these with the meeting points. From Nordstrom, <cite>Introduction to Game Theory</cite> (the volunteer's dilemma), in the Library.</p>
  </section>
{:else}
  <section class="card" aria-labelledby="deps-h">
    <h2 id="deps-h">Outside dependencies</h2>
    <p class="hint">What the household relies on from outside, how risky it is, and the backup. Removing a dependency counts as progress.</p>
    <div class="table-scroll"><table class="data deps">
      <caption class="sr-only">Outside dependencies with risk and backup</caption>
      <thead><tr><th scope="col">Dependency</th><th scope="col">Risk</th><th scope="col">Backup</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
      <tbody>
        {#each deps as dep (dep.id)}
          <tr class:removed={dep.removedOn}>
            <th scope="row">{dep.name}{#if dep.removedOn}<span class="hint"> · removed {dep.removedOn}</span>{/if}</th>
            <td>
              <select aria-label={`Risk: ${dep.name}`} value={dep.risk} disabled={!!dep.removedOn}
                onchange={(e) => saveDep({ ...dep, risk: e.currentTarget.value as Dependency['risk'] }, `${dep.name}: risk saved.`)}>
                <option value="unknown">Unknown</option><option value="low">Low</option><option value="medium">Medium</option><option value="high">High</option>
              </select>
            </td>
            <td>
              <input type="text" aria-label={`Backup: ${dep.name}`} value={dep.backup ?? ''} disabled={!!dep.removedOn}
                onchange={(e) => saveDep({ ...dep, backup: e.currentTarget.value || null }, `${dep.name}: backup saved.`)} />
            </td>
            <td>
              {#if dep.removedOn}
                <button type="button" aria-label={`Restore ${dep.name}`} onclick={() => saveDep({ ...dep, removedOn: null }, `${dep.name} restored.`)}>Restore</button>
              {:else}
                <button type="button" aria-label={`Mark ${dep.name} removed`} onclick={() => saveDep({ ...dep, removedOn: today() }, `${dep.name} removed. That's progress.`)}>Mark removed</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table></div>
    {#if depErr}<p class="error" role="alert">{depErr}</p>{/if}
    <form class="row" onsubmit={addDep}>
      <div class="field"><label for="dep-new">Another dependency</label><input id="dep-new" type="text" bind:value={newDep} /></div>
      <button type="submit">Add</button>
    </form>
  </section>
{/if}

<style>
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
  }
  .links {
    list-style: none;
    padding: 0;
    margin: 0.6rem 0 0;
  }
  .links li {
    padding: 0.15rem 0;
  }
  .tabs {
    margin-bottom: 1rem;
  }
  .facts {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.3rem 1.5rem;
    margin: 0;
  }
  .facts dt {
    font-weight: 700;
  }
  .facts dd {
    margin: 0;
  }
  .paths {
    list-style: none;
    padding: 0;
  }
  .paths li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.3rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .kind {
    font-weight: 700;
    min-width: 6rem;
  }
  .grow {
    flex: 1;
  }
  .deps input {
    width: 100%;
  }
  tr.removed th {
    text-decoration: line-through;
  }
  .statement tr.sum th,
  .statement tr.sum td {
    border-top: 2px solid var(--text);
    font-weight: 700;
  }
</style>
