<!--
  Home screen (spec: "Home screen: readiness at a glance"). Top to bottom:
  the household purpose statement; days covered for each of FEMA's seven
  lifelines, each beside the ways its needs can be met (audit A2); and this week's top 7 actions, high leverage first. The
  pathways in full are on Readiness. Everything is computed by the backend
  (planning::dashboard); this screen only lays it out.
-->
<script lang="ts">
  import { api, errorText, today, type DashboardData, type MealStretch, type SavedEvac } from '../api';
  import { go, openLifeline, openMeals, openProduct, openReport, type ScreenId } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';
  import { fmt } from '../entry';
  import Cue from '../components/Cue.svelte';
  import ReadinessNote from '../components/ReadinessNote.svelte';
  import DigestCard from '../components/DigestCard.svelte';
  import MattersCard from '../components/MattersCard.svelte';
  import AlertButtons from '../components/AlertButtons.svelte';

  let d = $state<DashboardData | null>(null);
  let loadError = $state('');
  async function load() {
    try {
      d = await api.dashboard();
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  // ----- meals, day over day (audit D3, 2026-12-14): shown once a meal is logged in the last 7 days
  let week = $state<MealStretch | null>(null);
  api.mealsWeek().then((w) => (week = w)).catch(() => {});
  const dayHead = (d: string) => (d === today() ? 'Today' : new Date(`${d}T12:00:00`).toLocaleDateString('en-US', { weekday: 'short' }));
  /** Anyone under 2/3 on a finished day of the week (today is not over). */
  const underNames = $derived(week?.people.filter((p) => p.days.some((c, i) => c?.underFloor && week!.dates[i] !== today())).map((p) => p.name) ?? []);

  // ----- the last Bug-Out Test run (audit D2): one line under the lifelines
  let lastEvac = $state<SavedEvac | null | undefined>(undefined);
  api.bugoutRuns().then((r) => (lastEvac = r[0] ?? null)).catch(() => {});
  const evacDays = (n: number | null) => (n == null ? "not measured" : n >= 30 ? "30+ days" : `${fmt(n, 1)} days`);

  // ----- purpose statement
  let editing = $state(false);
  let draft = $state('');
  let purposeErr = $state('');
  function startPurpose() {
    draft = d?.purpose ?? '';
    editing = true;
    queueMicrotask(() => document.getElementById('purpose-text')?.focus());
  }
  async function savePurpose(e: SubmitEvent) {
    e.preventDefault();
    purposeErr = '';
    try {
      const s = await api.settings();
      await api.saveSettings({ ...s, purpose: draft.trim() || null });
      editing = false;
      announce('Purpose statement saved.');
      await load();
      queueMicrotask(() => document.getElementById('purpose-edit')?.focus());
    } catch (err) {
      purposeErr = errorText(err);
    }
  }

  /** How many named products an action lists before pointing to Inventory. */
  const SHOW_PRODUCTS = 8;
  /** The dashboard shows the top 7; the rest are one click away. */
  let showAll = $state(false);
  const VERB: Record<string, string> = { use_rate: 'Set use for', critical: 'Review' };
  const days = (n: number | null) => (n === null ? '—' : `${fmt(n, n < 10 ? 1 : 0)} days`);
  const STATE_WORD: Record<string, string> = { none: 'NO PATHWAY', grid_only: 'GRID ONLY', single: 'SINGLE', two: 'TWO', strong: 'STRONG' };
  /** Which lifeline each need sits under (FEMA community lifelines): heat is shelter. */
  const NEED_LIFELINE: Record<string, string> = { water: 'food_water_shelter', food: 'food_water_shelter', heat: 'food_water_shelter', light: 'energy', medicine: 'health', communication: 'communications' };
</script>

<div class="title-row">
  <h1 id="screen-title" tabindex="-1">Dashboard</h1>
  <AlertButtons />
</div>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if !d}
  <p role="status">Loading…</p>
{:else}
  {@const r = d.readiness}
  <section class="card purpose" aria-labelledby="purpose-h">
    <h2 id="purpose-h">Household purpose</h2>
    {#if editing}
      <form onsubmit={savePurpose}>
        <label for="purpose-text">Purpose statement</label>
        <textarea id="purpose-text" rows="3" bind:value={draft} aria-describedby="purpose-hint"></textarea>
        <p class="hint" id="purpose-hint">Why the household prepares, in a sentence or two. Results are measured against it, not effort.</p>
        {#if purposeErr}<p class="error" role="alert">{purposeErr}</p>{/if}
        <div class="row">
          <button type="submit" class="primary">Save</button>
          <button type="button" onclick={() => (editing = false)}>Cancel</button>
        </div>
      </form>
    {:else}
      {#if d.purpose}<p class="statement">{d.purpose}</p>{:else}<p class="hint">No purpose statement yet.</p>{/if}
      <button type="button" id="purpose-edit" onclick={startPurpose}>{d.purpose ? 'Edit purpose' : 'Write a purpose statement'}</button>
    {/if}
  </section>

  <DigestCard />

  <!-- Audit A2 (author, 2026-12-11): days and ways in one table, a row per lifeline; each opens Readiness there.
       Pathways in full stay on Readiness. Words, never colour alone. -->
  <section class="card" aria-labelledby="lifelines-h">
    <h2 id="lifelines-h">How long, and how many ways</h2>
    <ReadinessNote kind="lifelines" short />
    <p class="hint">
      Target: {r.targetDays === 3 ? '72 hours' : `${r.targetDays} days`} ·
      {#if r.householdRung}Household milestone: <strong>{r.householdRung}</strong>{:else}No milestone reached yet{/if}
      · Food shelf-stable, at normal intake
    </p>
    <div class="table-scroll"><table class="data ll-table">
      <caption class="sr-only">Each lifeline: days covered, and the ways its needs can be met</caption>
      <thead><tr><th scope="col">Lifeline</th><th scope="col" class="num">Days</th><th scope="col">Status</th><th scope="col">Ways to meet its needs</th></tr></thead>
      <tbody>
        {#each r.lifelines as l (l.id)}
          {@const ways = d.needs.filter((n) => (NEED_LIFELINE[n.need] ?? '') === l.id)}
          <tr>
            <th scope="row"><button type="button" class="linkish" onclick={() => openLifeline(l.id)} aria-label={`${l.name}: open it on Readiness`}>{l.name}</button></th>
            <td class="num">{days(l.days)}</td>
            <td>
              <Cue status={l.status} />
              {#if l.limiting}<span class="hint">Limited by {l.limiting}</span>{:else if l.status === 'unmeasured'}<span class="hint">No critical items with a use rate yet</span>{/if}
            </td>
            <td>
              {#if ways.length}
                {#each ways as n, i (n.need)}{i ? ' · ' : ''}{n.name}: {n.independent} way{n.independent === 1 ? '' : 's'}{n.grid ? ' + grid' : ''} <span class="word">({STATE_WORD[n.state]})</span>{/each}
              {:else}<span class="hint">—</span>{/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table></div>
    <p class="hint">One way, or the grid alone, is flagged. Each lifeline opens on Readiness, with its pathways.</p>
    {#if lastEvac !== undefined}
      <p>
        <strong>If you leave:</strong>
        {#if lastEvac}
          last Bug-Out Test {lastEvac.runOn} ({lastEvac.mode === 'foot' ? 'on foot' : 'by vehicle'}): right now {evacDays(lastEvac.nowDays)}{#if lastEvac.nowDays != null && lastEvac.nowDays < 3} <strong>(under 72 hours)</strong>{/if}; with time to get ready {evacDays(lastEvac.readyDays)}.
        {:else}
          the Bug-Out Test has not been run yet.
        {/if}
        <button type="button" class="linkish" onclick={() => go('bugouttest')}>Bug-Out Test ›</button>
      </p>
    {/if}
  </section>

  {#if week && week.daysLogged > 0}
    <section class="card" aria-labelledby="eating-h">
      <h2 id="eating-h">How we are eating</h2>
      {#if underNames.length}
        <p class="warn" role="status"><strong>{underNames.join(', ')}</strong> ate under 2/3 of their daily calories on a day this week. Reduced rations are 2/3 of need (decided).</p>
      {/if}
      <table class="data">
        <caption class="sr-only">Share of each person's daily calories eaten, the last 7 days</caption>
        <thead><tr><th scope="col">Person</th>{#each week.dates as d (d)}<th scope="col" class="num">{dayHead(d)}</th>{/each}</tr></thead>
        <tbody>
          {#each week.people.filter((p) => p.daysLogged > 0) as p (p.personId)}
            <tr>
              <th scope="row">{p.name}</th>
              {#each p.days as c, i (i)}
                <td class="num">
                  {#if !c}<span class="hint" aria-label="nothing logged">—</span>
                  {:else if c.share != null}{Math.round(c.share * 100)}%{#if c.underFloor} <strong>under 2/3</strong>{/if}
                  {:else}{Math.round(c.kcal)} kcal{/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="hint">Share of each person's calorie need, from meals logged. A dash is a day with nothing logged.
        <button type="button" class="linkish" onclick={() => openMeals()}>Meals ›</button>
        <button type="button" class="linkish" onclick={() => openReport('meals')}>Meals and rations report, the whole emergency ›</button>
      </p>
    </section>
  {/if}

  <section class="card" aria-labelledby="actions-h">
    <h2 id="actions-h">This week's top actions</h2>
    {#if d.actions.length === 0}
      <p class="hint">Nothing needs doing. Well done.</p>
    {:else}
      <ol class="actions">
        {#each showAll ? [...d.actions, ...d.later] : d.actions as a, i (i)}
          <li>
            <Cue status={a.cue} />
            <div>
              <button type="button" class="link" onclick={() => go(a.screen as ScreenId)}>{a.title}</button>
              <p class="hint">{a.detail}</p>
              {#if a.products.length}
                <ul class="targets" aria-label={`Products for: ${a.title}`}>
                  {#each a.products.slice(0, SHOW_PRODUCTS) as p (p.id)}
                    <li><button type="button" onclick={() => openProduct(p.id, a.focus)}>{a.focus ? `${VERB[a.focus]} ` : 'Open '}{p.name}</button></li>
                  {/each}
                </ul>
                {#if a.products.length > SHOW_PRODUCTS}<p class="hint">And {a.products.length - SHOW_PRODUCTS} more in Inventory.</p>{/if}
              {/if}
            </div>
          </li>
        {/each}
      </ol>
      {#if d.moreActions}
        <p class="hint">{showAll ? 'All actions are shown, highest leverage first.' : `${d.moreActions} more, lower-leverage action${d.moreActions === 1 ? '' : 's'} after these.`}</p>
        <button type="button" onclick={() => (showAll = !showAll)} aria-expanded={showAll}>{showAll ? 'Show the top 7 only' : `Show all ${d.actions.length + d.moreActions} actions`}</button>
      {/if}
    {/if}
  </section>

  <MattersCard />

{/if}

<style>
  .statement {
    font-size: 1.15rem;
    max-width: 48rem;
  }
  .purpose textarea {
    width: 100%;
    max-width: 48rem;
  }
  .ll-table .word {
    font-weight: 700;
    font-size: 0.85em;
  }
  .actions {
    padding: 0;
    list-style: none;
    margin: 0;
  }
  .actions li {
    display: grid;
    grid-template-columns: minmax(0, min(9rem, 35%)) minmax(0, 1fr);
    gap: 0.75rem;
    padding: 0.5rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .actions .hint {
    margin: 0.15rem 0 0;
  }
  .actions .targets li {
    display: block;
    padding: 0;
    border: none;
  }
  .targets {
    list-style: none;
    padding: 0;
    margin: 0.4rem 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--text);
    font-weight: 700;
    text-decoration: underline;
    text-align: left;
    cursor: pointer;
  }
</style>
