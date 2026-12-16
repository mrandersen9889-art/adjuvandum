<!--
  Hunker-Down Test (Phase 6): pick a scenario and its length, run it day by day, and
  read what fails first. Visual view: a timeline above a grid of the seven
  lifelines turning amber, then red; each failure opens to its fixes. Written
  briefing: the same run in plain sentences, printable (Microsoft Print to PDF
  makes a PDF). Then the SWOT, 3 to 5 suggested actions the household may make
  into goals, an after-action review, and the saved runs. Nothing in
  inventory changes.
-->
<script lang="ts">
  import WhereThisSits from '../components/WhereThisSits.svelte';
  import { api, errorText, eventStamp, stamp, today, type CaseFigures, type DurationKey, type PresetKey, type PlanWalk, type Review, type RunResult, type SavedRun, type TestRunAssumptions, type TestScenario, type Cynefin, CYNEFIN } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { printHtml } from '../print';
  import { go, openGoals, openStoves } from '../stores/nav.svelte';
  import Cue from '../components/Cue.svelte';
  import CynefinField from '../components/CynefinField.svelte';

  let scenarios = $state<TestScenario[]>([]);
  let chosen = $state('');
  // A preset length, or the household's own number of days (batch G).
  let choice = $state<PresetKey | 'own'>('likely');
  let ownDays = $state(30);
  const ownOk = $derived(Number.isInteger(ownDays) && ownDays >= 1 && ownDays <= 730);
  const duration = $derived<DurationKey>(choice === 'own' ? (String(ownDays) as DurationKey) : choice);
  let result = $state<RunResult | null>(null);
  let runId = $state<string | null>(null);
  let approved = $state<string[]>([]);
  let picked = $state<string[]>([]);
  let view = $state<'visual' | 'briefing'>('visual');
  let saved = $state<SavedRun[]>([]);
  let reviews = $state<Review[]>([]);
  // The plans that answer this scenario, walked through with their gaps (spec: Emergency Plans).
  let walks = $state<PlanWalk[]>([]);
  $effect(() => {
    const sc = result?.scenario.id;
    if (!sc) return;
    api.planWalk(sc).then((w) => (walks = w)).catch(() => (walks = []));
  });
  let err = $state('');
  // Batch C: the everyday pantry is not tracked; it is used first, and never counted in a score.
  let pantry = $state('');
  let pantrySaved = $state<number | null>(null);
  api.pantryDays().then((d) => { pantrySaved = d; pantry = d === null ? '' : String(d); }).catch(() => {});
  async function savePantry() {
    try {
      const d = pantry === '' ? null : Number(pantry);
      await api.setPantryDays(d);
      pantrySaved = d;
      announce(d === null ? 'Pantry figure cleared.' : 'Pantry figure saved.');
    } catch (e) {
      err = errorText(e);
    }
  }
  let busy = $state(false);

  async function load() {
    try {
      scenarios = await api.testRunScenarios();
      if (!chosen) chosen = scenarios[0]?.id ?? '';
      saved = await api.savedTestRuns();
      // Start at the length the household's risk tolerance plans for (Household › How we weigh risk;
      // walk-through, 2026-12-08: Cautious still opened on the likely length).
      if (choice === 'likely') {
        const len = (await Promise.resolve().then(() => api.riskTolerance()).catch(() => null))?.length;
        if (len === 'long' || len === 'short') choice = len;
      }
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const sc = $derived(scenarios.find((s) => s.id === chosen) ?? null);
  const DUR_KEYS: PresetKey[] = ['short', 'likely', 'long'];
  const durLabel = $derived(!sc ? '' : choice === 'own' ? `${ownDays} day${ownDays === 1 ? '' : 's'} (your own length)` : sc.durations[choice].label);

  async function move(by: number) {
    const i = scenarios.findIndex((s) => s.id === chosen);
    const j = i + by;
    if (i < 0 || j < 0 || j >= scenarios.length) return;
    const next = [...scenarios];
    [next[i], next[j]] = [next[j], next[i]];
    scenarios = next;
    await api.saveScenarioOrder(next.map((s) => s.id));
    announce(`${next[j].name} moved ${by < 0 ? 'up' : 'down'} to number ${j + 1}.`);
  }

  async function run() {
    if (!sc) return;
    err = '';
    if (choice === 'own' && !ownOk) {
      err = 'Your own length is a whole number of days, 1 to 730.';
      return;
    }
    busy = true;
    try {
      const [id, r] = await api.runTest(sc.id, duration);
      show(id, r, []);
      saved = await api.savedTestRuns();
      announce(r.limiting ? `Hunker-Down Test done. ${r.limits[0]}.` : `Hunker-Down Test done. Everything measured outlasts the ${r.durationLabel}.`);
      queueMicrotask(() => document.getElementById('tr-result-h')?.focus());
    } catch (e) {
      err = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function show(id: string, r: RunResult, ok: string[]) {
    result = r;
    runId = id;
    approved = ok;
    picked = [];
    reviews = await api.reviews(id);
  }

  async function open(s: SavedRun) {
    try {
      await show(s.id, await api.testRun(s.id), s.approved);
      chosen = s.scenario;
      if (s.duration === 'short' || s.duration === 'likely' || s.duration === 'long') choice = s.duration;
      else {
        choice = 'own';
        ownDays = Number(s.duration);
      }
      queueMicrotask(() => document.getElementById('tr-result-h')?.focus());
    } catch (e) {
      err = errorText(e);
    }
  }

  async function removeRun(s: SavedRun) {
    await api.deleteTestRun(s.id);
    if (runId === s.id) result = null;
    saved = await api.savedTestRuns();
    announce(`Removed the run of ${s.scenarioName} on ${stamp(s.runAt, s.runOn)}.`);
  }

  let goalMsg = $state('');
  async function makeGoals() {
    if (!runId || !picked.length) return;
    try {
      const ids = await api.approveTestRunActions(runId, picked);
      approved = [...approved, ...picked];
      const already = picked.length - ids.length;
      goalMsg = `${already ? `${already} already underway; ` : ''}${ids.length} goal${ids.length === 1 ? '' : 's'} added.`;
      // Show "Goal underway" on what is now being pursued.
      if (result) result = await api.testRun(runId).catch(() => result);
      announce(`${goalMsg} See them under Goals, Active goals.`);
      picked = [];
      saved = await api.savedTestRuns();
    } catch (e) {
      goalMsg = errorText(e);
    }
  }

  // ----- after-action review
  let rvHappened = $state('');
  let rvWhy = $state('');
  let rvChanges = $state('');
  let rvKind = $state<Cynefin | null>(null);
  let rvErr = $state('');
  async function saveReview(e: SubmitEvent) {
    e.preventDefault();
    rvErr = '';
    try {
      await api.saveReview({ runId, kind: 'test_run', onDate: today(), whatHappened: rvHappened, why: rvWhy || null, whatChanges: rvChanges || null, cynefin: rvKind });
      rvHappened = rvWhy = rvChanges = '';
      rvKind = null;
      reviews = await api.reviews(runId);
      announce('Review saved.');
    } catch (x) {
      rvErr = errorText(x);
    }
  }

  // ----- the lifeline grid: up to 30 columns; long runs group days.
  const cols = $derived.by(() => {
    if (!result) return [] as { from: number; to: number }[];
    const n = result.durationDays;
    const size = Math.max(1, Math.ceil(n / 30));
    const out = [];
    for (let d = 1; d <= n; d += size) out.push({ from: d, to: Math.min(n, d + size - 1) });
    return out;
  });
  type Cell = 'ok' | 'low' | 'out' | 'unmeasured';
  function cell(fail: number | null, measured: boolean, c: { from: number; to: number }): Cell {
    if (!measured) return 'unmeasured';
    if (fail === null) return 'ok';
    if (c.to >= fail) return 'out';
    if (c.to >= fail - 3) return 'low';
    return 'ok';
  }
  const SYMBOL: Record<Cell, string> = { ok: '●', low: '▲', out: '■', unmeasured: '○' };
  function rowSummary(fail: number | null, measured: boolean): string {
    if (!measured) return 'not measured';
    if (fail === null) return `holds through day ${result?.durationDays}`;
    return fail <= 3 ? `fails on day ${fail}` : `amber from day ${Math.max(1, fail - 3)}, fails on day ${fail}`;
  }
  const colLabel = (c: { from: number; to: number }) => (c.from === c.to ? `${c.from}` : `${c.from}–${c.to}`);
  /** "Day 7", or for food "Day 7, at lunch" (author, 2026-12-05: the meal on the visible line). */
  const onDay = (f: { day: number; meal?: string | null }) => `Day ${f.day}${f.meal ? `, at ${f.meal}` : ''}`;
  const range = (f: { day: number; best: number | null; worst: number | null }, days: number) =>
    `best ${f.best ?? `beyond day ${days}`}, worst ${f.worst ?? `beyond day ${days}`}`;
  const tierName = ['', 'Physiological', 'Safety', 'Belonging', 'Esteem', 'Self-actualization'];

  // ----- the three cases: computed, never chosen
  const CASE_NAME: Record<string, string> = { best: 'Best case', likely: 'Likely case', worst: 'Worst case' };
  const CASES_NOTE =
    'These three cases are not options to choose. Each is worked out from the same household data under different assumptions, to show a range. The rest of this page follows the likely case.';

  // ----- assumptions the household can change (sourced defaults; testrun/assumptions.rs)
  const CASE_KEYS = ['best', 'likely', 'worst'] as const;
  type CaseKey = (typeof CASE_KEYS)[number];
  type FigKey = keyof CaseFigures;
  const FIELDS: { key: FigKey; label: string; kind: 'bool' | 'num'; step?: number; min?: number; max?: number; sources: string }[] = [
    { key: 'reducedRations', label: 'Food at reduced rations (2/3)', kind: 'bool', sources: '3' },
    { key: 'waterGal', label: 'Water, gallons per person a day', kind: 'num', step: 0.25, min: 0.5, max: 5, sources: '1' },
    { key: 'filtersCount', label: 'Water filters count (raw source at hand)', kind: 'bool', sources: '1' },
    { key: 'coldHoldHours', label: 'Hours cold food keeps without power', kind: 'num', step: 1, min: 0, max: 96, sources: '2' },
    { key: 'itemRate', label: 'Critical-item use, times usual', kind: 'num', step: 0.05, min: 0.5, max: 3, sources: 'estimate' },
    { key: 'phonesAfterGridDays', label: 'Days phones last after the grid', kind: 'num', step: 1, min: 0, max: 14, sources: '7' },
    { key: 'waterLostEarlierDays', label: 'City water lost this many days earlier', kind: 'num', step: 1, min: 0, max: 7, sources: '8' },
    { key: 'heaterHours', label: 'Fuel-heater hours a day', kind: 'num', step: 1, min: 1, max: 24, sources: '10 (estimate)' },
    { key: 'daysPerCord', label: 'Days of heat from a cord of wood', kind: 'num', step: 1, min: 5, max: 365, sources: '4, 5' },
    { key: 'solarWhPerWatt', label: 'Solar Wh a day per watt of panel', kind: 'num', step: 0.1, min: 0, max: 8, sources: '6' },
  ];
  let asm = $state<TestRunAssumptions | null>(null);
  let asmMsg = $state('');
  let asmErr = $state(false);
  async function loadAsm() {
    try {
      asm = await api.testRunAssumptions();
    } catch (e) {
      err = errorText(e);
    }
  }
  loadAsm();
  function setFig(k: CaseKey, key: FigKey, v: boolean | number) {
    if (!asm) return;
    (asm.current[k] as unknown as Record<string, boolean | number>)[key] = v;
  }
  async function saveAsm() {
    if (!asm) return;
    try {
      await api.saveTestRunAssumptions($state.snapshot(asm.current));
      asmErr = false;
      asmMsg = 'Saved. The next run uses these figures.';
    } catch (e) {
      asmErr = true;
      asmMsg = errorText(e);
    }
    announce(asmMsg);
  }
  async function resetAsm() {
    try {
      await api.resetTestRunAssumptions();
      await loadAsm();
      asmErr = false;
      asmMsg = 'Back to the sourced defaults.';
    } catch (e) {
      asmErr = true;
      asmMsg = errorText(e);
    }
    announce(asmMsg);
  }

  // ----- the written briefing
  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  function briefingHtml(r: RunResult): string {
    const li = (xs: string[]) => (xs.length ? `<ul>${xs.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : '<p>None.</p>');
    const fails = r.failures.map((f) => `${onDay(f)}: ${f.name} (${f.detail}; ${range(f, r.durationDays)})`);
    return `<!doctype html><html><head><meta charset="utf-8"><title>Hunker-Down Test: ${esc(r.scenario.name)}</title>
      <style>body{font-family:'Atkinson Hyperlegible',Arial,sans-serif;color:#000;background:#fff;max-width:46rem;margin:1.5rem auto;line-height:1.45}h1{font-size:1.5rem}h2{font-size:1.15rem;margin-top:1.4rem;border-bottom:1px solid #000}p.small{font-size:.9rem}</style>
      </head><body>
      <h1>Hunker-Down Test: ${esc(r.scenario.name)}, ${r.scenario.aftermath_lengths ? 'aftermath ' : ''}${esc(r.durationLabel)}</h1>
      ${r.scenario.impact ? `<p><b>When it hits:</b> ${esc(r.scenario.impact)} The plan's "When it hits" steps cover this moment.</p>` : ''}
      <p class="small">Run on ${esc(stamp(r.runAt, r.runOn))} for ${r.members} household member${r.members === 1 ? '' : 's'}. ${r.durationEstimate ? 'This length is an estimate. ' : ''}Sources: ${esc(r.scenario.sources)}.</p>
      <h2>Bottom line</h2>
      ${r.cases?.length ? `<ul>${r.cases.map((c) => `<li><strong>${CASE_NAME[c.case] ?? c.case}:</strong> ${esc(c.headline)}. <span class="small">${esc(c.how)}</span></li>`).join('')}</ul>
      <p class="small">${esc(CASES_NOTE)}</p>` : ''}
      <p>${esc(r.limits.length ? 'Likely case, in order: ' + r.limits.join('; ') + '.' : `Everything measured outlasts the ${r.durationLabel}.`)}</p>
      ${r.previous ? `<p>Compared with the last run of this scenario (${esc(stamp(r.previous.runAt, r.previous.runOn))}, ${esc(r.previous.durationLabel || r.durationLabel)}): first failure ${r.previous.firstFailure === null ? 'none' : `on day ${r.previous.firstFailure}`}.</p>` : `<p>First saved run of this scenario.</p>`}
      <h2>The scenario</h2><p>${esc(r.scenario.facts)}</p><p>Tried first: ${esc(r.scenario.tried_first)} Then: ${esc(r.scenario.then)}</p>
      <h2>What fails, in order</h2>${li(fails)}
      <h2>Strengths</h2>${li(r.swot.strengths)}<h2>Weaknesses</h2>${li(r.swot.weaknesses)}
      <h2>Opportunities</h2>${li(r.swot.opportunities)}<h2>Threats</h2>${li(r.swot.threats)}
      <h2>Suggested actions</h2>${li(r.actions.map((a) => `${a.title}. ${a.detail}`))}
      <h2>Assumptions</h2>${li(r.assumptions)}
      ${r.sources?.length ? `<h2>Sources</h2><ol>${r.sources.map((s) => `<li value="${s.n}">${esc(s.title)}. ${esc(s.says)} ${esc(s.url)}</li>`).join('')}</ol>` : ''}
      </body></html>`;
  }
  let printMsg = $state('');
  async function printBriefing() {
    if (!result) return;
    try {
      await printHtml(briefingHtml(result));
      printMsg = 'Sent to the print dialog. Choose Microsoft Print to PDF for a PDF.';
    } catch (e) {
      printMsg = errorText(e);
    }
  }
</script>

<h1 id="screen-title" tabindex="-1">Hunker-Down Test</h1>
<WhereThisSits here="testrun" />
<p>
  Step through a real scenario day by day with what the household holds now, and see what runs out first. Nothing in inventory changes.
  Only the length can be chosen; the scenario's effects come from the agencies named with it.
</p>
{#if err}<p class="error" role="alert">{err}</p>{/if}

<section class="card" aria-labelledby="tr-pick-h">
  <h2 id="tr-pick-h">Choose a scenario</h2>
  <div class="pantry">
    <p class="hint">The test counts only the <strong>stockpile</strong>. Your everyday groceries and supplies are not tracked: in an emergency, use them up first, then the stockpile. If you like, give a rough figure; it is shown beside the results and never counted.</p>
    <div class="row">
      <label for="tr-pantry">Everyday pantry would last about (days)</label>
      <input id="tr-pantry" type="number" min="0" step="1" bind:value={pantry} />
      <button type="button" onclick={savePantry}>Save</button>
    </div>
  </div>
  <p class="evac-link">
    <strong>Leaving instead of staying?</strong> The Bug-Out Test counts only what is in the kits, tested at 1, 3, 7 and 30 days, on foot or by vehicle.
    <button type="button" onclick={() => go('bugouttest')}>Open the Bug-Out Test</button>
  </p>
  <div class="pick">
    <fieldset>
      <legend>Scenario (a central United States order to start; move them to suit where you live)</legend>
      {#each scenarios as s, i (s.id)}
        <label class="opt"><input type="radio" name="tr-scenario" value={s.id} bind:group={chosen} /> {i + 1}. {s.name}</label>
      {/each}
      <div class="row">
        <button type="button" onclick={() => move(-1)} disabled={!sc || scenarios[0]?.id === chosen}>Move up</button>
        <button type="button" onclick={() => move(1)} disabled={!sc || scenarios[scenarios.length - 1]?.id === chosen}>Move down</button>
      </div>
    </fieldset>
    {#if sc}
      <div class="about">
        <fieldset>
          <legend>{sc.aftermath_lengths ? 'How long the aftermath lasts' : 'How long'}</legend>
          {#each DUR_KEYS as k (k)}
            <label class="opt">
              <input type="radio" name="tr-duration" value={k} bind:group={choice} />
              {k === 'short' ? 'Short' : k === 'likely' ? 'Likely' : 'Long'}: {sc.durations[k].label}{sc.durations[k].estimate ? ' (estimate)' : ''}
            </label>
          {/each}
          <label class="opt">
            <input type="radio" name="tr-duration" value="own" bind:group={choice} />
            Your own length
          </label>
          {#if choice === 'own'}
            <div class="field own">
              <label for="tr-own">Days (1 to 730)</label>
              <input id="tr-own" type="number" min="1" max="730" step="1" bind:value={ownDays} aria-describedby="tr-own-h" aria-invalid={!ownOk} />
              <span class="hint" id="tr-own-h">The scenario stays the same (what it takes away, and on which day); only the length changes. The use rates are the same sourced figures.</span>
            </div>
          {/if}
        </fieldset>
        {#if sc.impact}
          <p class="impact">
            <strong>When it hits:</strong> {sc.impact} The plan’s “When it hits” steps cover this moment;
            {sc.aftermath_lengths ? 'the run counts the days after it.' : 'the run counts the whole length.'}
          </p>
        {/if}
        <p><strong>Tried first:</strong> {sc.tried_first} <strong>Then:</strong> {sc.then}</p>
        <p>{sc.facts}</p>
        <p class="hint">Takes away: {sc.removes.join(', ')}. Sources: {sc.sources}.</p>
        <button type="button" class="primary" onclick={run} disabled={busy}>{busy ? 'Running…' : `Run ${sc.name}, ${sc.aftermath_lengths ? 'aftermath ' : ''}${durLabel}`}</button>
      </div>
    {/if}
  </div>
</section>

{#if result}
  {@const r = result}
  <section class="card" aria-labelledby="tr-result-h">
    <h2 id="tr-result-h" tabindex="-1">{r.scenario.name}, {r.scenario.aftermath_lengths ? 'aftermath ' : ''}{r.durationLabel}</h2>
    {#if pantrySaved !== null}
      <p class="hint">Before any of this: the everyday pantry, used first, about {pantrySaved} days (your figure; not counted below). The stockpile's days begin after it.</p>
    {/if}
    {#if r.cases?.length}
      <ul class="cases" aria-label="Three cases">
        {#each r.cases as c (c.case)}
          <li class={c.case}>
            <span class="big"><strong>{CASE_NAME[c.case] ?? c.case}:</strong> {c.headline}.</span>
            <span class="hint">{c.how}</span>
          </li>
        {/each}
      </ul>
      <p class="hint">{CASES_NOTE}</p>
      {#if r.limits.length > 1}<p>Likely case, in order: {r.limits.slice(0, 3).join('; ')}.</p>{/if}
    {:else}
      <p class="big">
        {#if r.limits.length}<strong>{r.limits[0]}</strong>{#if r.limits.length > 1}; {r.limits.slice(1, 3).join('; ')}{/if}.
        {:else}<strong>Everything measured outlasts the {r.durationLabel}.</strong>{/if}
      </p>
    {/if}
    <section class="compare" role="note" aria-label="Compared with your last run">
      <h3 class="compare-h">Since your last run</h3>
      <p>
      Compared with your last run:
      {#if r.previous}
        {stamp(r.previous.runAt, r.previous.runOn)}, {r.previous.durationLabel || 'same length'}{#if r.previous.duration && r.previous.duration !== r.duration} (a different length){/if}:
        first failure {r.previous.firstFailure === null ? 'none' : `on day ${r.previous.firstFailure}`}.
        {#if r.previous.firstFailure !== null && r.failures.length && r.failures[0].day !== r.previous.firstFailure}
          <strong>Now day {r.failures[0].day}: the buffer {r.failures[0].day > r.previous.firstFailure ? 'grew' : 'shrank'} by {Math.abs(r.failures[0].day - r.previous.firstFailure)} day{Math.abs(r.failures[0].day - r.previous.firstFailure) === 1 ? '' : 's'}.</strong>
        {:else if r.previous.firstFailure !== null && !r.failures.length}<strong>The buffer grew: nothing fails now.</strong>
        {:else if r.previous.firstFailure === null && r.failures.length}<strong>The buffer shrank: something now fails on day {r.failures[0].day}.</strong>
        {:else}<strong>No change.</strong>{/if}
      {:else}
        none yet. This is the first saved run of {r.scenario.name}; the next run will be compared with it.
      {/if}
      </p>
    </section>
    <div class="row" role="group" aria-label="View">
      <button type="button" aria-pressed={view === 'visual'} onclick={() => (view = 'visual')}>Visual view</button>
      <button type="button" aria-pressed={view === 'briefing'} onclick={() => (view = 'briefing')}>Written briefing</button>
    </div>

    {#if view === 'visual'}
      <h3>Timeline</h3>
      {#if r.timeline.length}
        <ol class="timeline">
          {#each r.timeline as e, i (i)}<li class={e.kind}><span class="day">Day {e.day}</span> {e.text}</li>{/each}
        </ol>
      {:else}<p class="hint">Nothing happens to the systems or the stocks in this run.</p>{/if}

      <h3 id="tr-grid-h">Lifelines, day by day</h3>
      <p class="hint">● OK · ▲ within 3 days of failing · ■ failed · ○ not measured.{cols.length && cols[0].to > cols[0].from ? ` Each column is ${cols[0].to - cols[0].from + 1} days.` : ''}</p>
      <div class="gridwrap">
        <table class="grid" aria-labelledby="tr-grid-h">
          <thead><tr><th scope="col">Lifeline</th>{#each cols as c (c.from)}<th scope="col" class="d">{colLabel(c)}</th>{/each}</tr></thead>
          <tbody>
            {#each r.lifelines as l (l.id)}
              <tr>
                <th scope="row">{l.name} <span class="sr-only">: {rowSummary(l.failDay, l.measured)}</span><span class="tier">{tierName[l.maslowTier]}</span></th>
                {#each cols as c (c.from)}{@const st = cell(l.failDay, l.measured, c)}<td class={`c ${st}`} aria-hidden="true">{SYMBOL[st]}</td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      <h3>What fails, and how to fix it</h3>
      {#if r.failures.length === 0}<p>Nothing measured fails in this run.</p>{/if}
      {#each r.failures as f (f.key)}
        <details class="fail">
          <summary>{onDay(f)}: {f.name} <span class="hint">({range(f, r.durationDays)})</span></summary>
          <p>{f.detail}.</p>
          {#if f.key === 'heat'}<p><button type="button" class="linkish" onclick={() => openStoves('add')}>Add a heater that burns fuel</button> · <button type="button" class="linkish" onclick={() => openStoves('top')}>Open Fuel & Heating</button></p>{/if}
          {#if f.people.length}<p><strong>Likely available to help:</strong> {f.people.join(' · ')}</p>{/if}
          {#if f.remedies.length}<p><strong>In the Reference Library:</strong> {f.remedies.join(' · ')}</p>{/if}
          {#if !f.people.length && !f.remedies.length}<p class="hint">No one rated likely available and no library entry matches this need yet.</p>{/if}
        </details>
      {/each}
      {#if r.holds.some((h) => h.daysLeft !== null)}
        <p class="hint">Holding: {r.holds.filter((h) => h.daysLeft !== null).map((h) => `${h.name} (${Math.floor(h.daysLeft!)} days to spare${h.key === 'food' ? ', drawn three meals a day' : ''})`).join(' · ')}</p>
      {/if}
    {:else}
      <article class="briefing" aria-label="Written briefing">
        <p><strong>Bottom line.</strong> {r.limits.length ? `${r.limits.join('; ')}.` : `Everything measured outlasts the ${r.durationLabel}.`}</p>
        <p><strong>The scenario.</strong> {r.scenario.facts} Tried first: {r.scenario.tried_first} Then: {r.scenario.then}</p>
        <p><strong>What fails, in order.</strong>
          {#each r.failures as f, i (f.key)}{i ? ' ' : ''}{onDay(f)}: {f.name} ({range(f, r.durationDays)}).{/each}
          {#if !r.failures.length}Nothing measured.{/if}
        </p>
        <p class="hint">Run on {stamp(r.runAt, r.runOn)} for {r.members} household member{r.members === 1 ? '' : 's'}. Sources: {r.scenario.sources}.</p>
        <button type="button" onclick={printBriefing}>Print the briefing</button>
        {#if printMsg}<p class="hint" role="status">{printMsg}</p>{/if}
      </article>
    {/if}

    <h3>Assumptions</h3>
    <ul class="small">{#each r.assumptions as a (a)}<li>{a}</li>{/each}</ul>
    {#if r.sources?.length}
      <h3 id="tr-sources-h">Sources</h3>
      <ol class="small sources" aria-labelledby="tr-sources-h">
        {#each r.sources as s (s.n)}<li value={s.n}>{s.title}. {s.says} <span class="url">{s.url}</span></li>{/each}
      </ol>
    {/if}
  </section>

  <section class="card" aria-labelledby="tr-plan-h">
    <h2 id="tr-plan-h">The plan for this scenario</h2>
    {#if walks.length === 0}
      <p class="hint">No Emergency Plan answers {r.scenario.name} yet. <button type="button" onclick={() => go('plans')}>Add or link one in Emergency Plans</button></p>
    {:else}
      {#each walks as w (w.planId)}
        <h3>{w.title}</h3>
        <h4>When it hits</h4>
        <ol>{#each w.steps as s, i (i)}<li>{s}</li>{/each}</ol>
        {#if w.afterSteps.length}
          <h4>Afterward</h4>
          <ol>{#each w.afterSteps as s, i (i)}<li>{s}</li>{/each}</ol>
        {/if}
        {#if w.roles.length}<p>Who: {w.roles.join('; ')}.</p>{/if}
        <p class="hint">Last drill: {w.lastDrill ? stamp(w.lastDrill) : 'never'}.</p>
        {#if w.gaps.length}
          <ul class="gaps" aria-label={`Gaps in the ${w.title} plan`}>{#each w.gaps as g, i (i)}<li><Cue status="low" label="GAP" /> {g}</li>{/each}</ul>
        {:else}<p><Cue status="ok" /> No gaps found.</p>{/if}
      {/each}
      <button type="button" onclick={() => go('plans')}>Open Emergency Plans</button>
    {/if}
  </section>

  <section class="card" aria-labelledby="tr-swot-h">
    <h2 id="tr-swot-h">SWOT for this scenario</h2>
    <div class="swot">
      {#each [['Strengths', r.swot.strengths], ['Weaknesses', r.swot.weaknesses], ['Opportunities', r.swot.opportunities], ['Threats', r.swot.threats]] as [title, xs] (title)}
        <section class="box" aria-label={String(title)}>
          <h3>{title}</h3>
          {#if (xs as string[]).length}<ul>{#each xs as string[] as x (x)}<li>{x}</li>{/each}</ul>{:else}<p class="hint">None found.</p>{/if}
        </section>
      {/each}
    </div>

    <h3 id="tr-act-h">Suggested actions: plan this</h3>
    <p class="hint">Ranked by leverage: the earliest failure first, since fixing it moves the limit outward. Tick the ones to plan, then press "Create Goals": each becomes a goal due in 90 days. Nothing is added unless you choose it.</p>
    <fieldset aria-labelledby="tr-act-h">
      {#each r.actions as a (a.key)}
        <label class="opt action">
          <input type="checkbox" value={a.key} bind:group={picked} disabled={approved.includes(a.key) || !!a.underway} />
          <span
            ><strong>{a.title}</strong>{approved.includes(a.key) && !a.underway ? ' (already a goal)' : ''}<br /><span class="hint">{a.detail}</span>
            {#if a.underway}<br /><span class="underway">{a.underway}</span>{/if}</span
          >
        </label>
      {/each}
    </fieldset>
    <button type="button" class="primary" onclick={makeGoals} disabled={!picked.length}>{picked.length === 1 ? 'Create Goal' : 'Create Goals'}</button>
    {#if goalMsg}<p role="status">{goalMsg}{#if goalMsg.endsWith('added.')}{' '}See them under <button type="button" class="linkish" onclick={() => openGoals('active')}>Goals › Active goals</button>.{/if}</p>{/if}
  </section>

  <section class="card" aria-labelledby="tr-aar-h">
    <h2 id="tr-aar-h">After-action review</h2>
    <p class="hint">What happened, why, and what changes. Accepted lessons become goals, plans and guides.</p>
    {#each reviews as v (v.id)}
      <div class="review"><strong>{eventStamp(v.onDate, v.recordedAt)}:</strong> {v.whatHappened}{v.why ? ` Why: ${v.why}` : ''}{v.whatChanges ? ` What changes: ${v.whatChanges}` : ''}{v.cynefin ? ` Kind: ${CYNEFIN.find((c) => c[0] === v.cynefin)?.[1]}.` : ''}</div>
    {/each}
    <form onsubmit={saveReview}>
      <div class="field"><label for="rv-what">What happened</label><textarea id="rv-what" rows="2" bind:value={rvHappened}></textarea></div>
      <div class="field"><label for="rv-why">Why</label><textarea id="rv-why" rows="2" bind:value={rvWhy}></textarea></div>
      <div class="field"><label for="rv-change">What changes</label><textarea id="rv-change" rows="2" bind:value={rvChanges}></textarea></div>
      <CynefinField id="rv-kind" bind:value={rvKind} />
      <button type="submit">Save the review</button>
      {#if rvErr}<p class="error" role="alert">{rvErr}</p>{/if}
    </form>
  </section>
{/if}

<section class="card" aria-labelledby="tr-asm-h">
  <h2 id="tr-asm-h">Assumptions you can change</h2>
  <p class="hint">
    Each case is a fixed combination: best is a frugal household in mild conditions, likely a frugal household in harsh
    conditions, worst heavy use in harsh conditions. The figures start from the sources listed below; change any to fit
    your home. Changes apply to the next run; saved runs keep the figures they were run with.
  </p>
  {#if asm}
    <details>
      <summary>Show the figures</summary>
      <div class="table-scroll"><table class="data asm">
        <caption class="sr-only">Hunker-Down Test figures by case</caption>
        <thead>
          <tr><th scope="col">Figure</th>{#each CASE_KEYS as k (k)}<th scope="col">{CASE_NAME[k]}</th>{/each}<th scope="col">Sources</th></tr>
        </thead>
        <tbody>
          {#each FIELDS as f (f.key)}
            <tr>
              <th scope="row">{f.label}</th>
              {#each CASE_KEYS as k (k)}
                <td>
                  {#if f.kind === 'bool'}
                    <input
                      type="checkbox"
                      checked={asm.current[k][f.key] as boolean}
                      onchange={(e) => setFig(k, f.key, (e.currentTarget as HTMLInputElement).checked)}
                      aria-label={`${f.label}, ${CASE_NAME[k].toLowerCase()}`}
                    />
                  {:else}
                    <input
                      type="number"
                      step={f.step}
                      min={f.min}
                      max={f.max}
                      value={asm.current[k][f.key] as number}
                      oninput={(e) => setFig(k, f.key, Number((e.currentTarget as HTMLInputElement).value))}
                      aria-label={`${f.label}, ${CASE_NAME[k].toLowerCase()}`}
                    />
                  {/if}
                  {#if asm.current[k][f.key] !== asm.defaults[k][f.key]}<span class="hint changed">(source default {String(asm.defaults[k][f.key])})</span>{/if}
                </td>
              {/each}
              <td>{f.sources}</td>
            </tr>
          {/each}
        </tbody>
      </table></div>
      <div class="row">
        <button type="button" onclick={saveAsm}>Save the figures</button>
        <button type="button" onclick={resetAsm}>Reset to the sourced defaults</button>
      </div>
      {#if asmMsg}<p class={asmErr ? 'error' : 'hint'} role={asmErr ? 'alert' : 'status'}>{asmMsg}</p>{/if}
      <h3 id="tr-asm-src-h">Sources</h3>
      <ol class="small sources" aria-labelledby="tr-asm-src-h">
        {#each asm.sources as s (s.n)}<li value={s.n}>{s.title}. {s.says} <span class="url">{s.url}</span></li>{/each}
      </ol>
    </details>
  {/if}
</section>

<section class="card" aria-labelledby="tr-saved-h">
  <h2 id="tr-saved-h">Saved runs</h2>
  {#if saved.length === 0}<p class="hint">No runs yet. Each run is saved, so later runs show whether the buffer grew.</p>
  {:else}
    <table class="data">
      <thead><tr><th scope="col">Date</th><th scope="col">Scenario</th><th scope="col">First failure</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
      <tbody>
        {#each saved as s (s.id)}
          <tr>
            <td>{stamp(s.runAt, s.runOn)}</td>
            <td>{s.scenarioName}, {s.durationLabel}</td>
            <td>{s.firstFailure === null ? 'None' : `${s.limiting}, day ${s.firstFailure}`}</td>
            <td>
              <button type="button" onclick={() => open(s)} aria-label={`Open the run of ${s.scenarioName} on ${stamp(s.runAt, s.runOn)}`}>Open</button>
              <button type="button" onclick={() => removeRun(s)} aria-label={`Remove the run of ${s.scenarioName} on ${stamp(s.runAt, s.runOn)}`}>Remove</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .underway {
    font-weight: 700;
    color: var(--ok);
  }
  .pick {
    display: flex;
    flex-wrap: wrap;
    gap: 1rem;
  }
  .pick > fieldset {
    flex: 1 1 18rem;
  }
  .about {
    flex: 2 1 22rem;
  }
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0 0 0.6rem;
  }
  .opt {
    display: flex;
    gap: 0.45rem;
    align-items: baseline;
    font-weight: normal;
    margin: 0.15rem 0;
  }
  .big {
    font-size: 1.15rem;
  }
  .sources .url {
    overflow-wrap: anywhere;
    opacity: 0.85;
  }
  .asm input[type='number'] {
    width: 5.5rem;
  }
  .asm .changed {
    display: block;
  }
  .cases {
    list-style: none;
    padding: 0;
    margin: 0 0 0.4rem;
  }
  .cases li {
    display: flex;
    flex-direction: column;
    padding: 0.35rem 0 0.35rem 0.75rem;
    margin-bottom: 0.3rem;
    border-left: 0.3rem solid var(--divider);
  }
  .cases li.likely {
    border-left-color: var(--accent);
  }
  .compare {
    border: 2px solid var(--accent);
    background: var(--surface);
    padding: 0.6rem 0.9rem 0.7rem;
    margin: 0.4rem 0 1rem;
    border-radius: 0.4rem;
  }
  .compare-h {
    margin: 0 0 0.3rem;
    font-size: 1rem;
    color: var(--accent-strong);
  }
  .compare p {
    margin: 0;
  }
  @media (forced-colors: active) {
    .compare {
      border-color: CanvasText;
    }
  }
  .timeline {
    list-style: none;
    padding: 0;
  }
  .timeline li {
    padding: 0.15rem 0;
  }
  .timeline li.failure {
    color: var(--danger);
    font-weight: 700;
  }
  .timeline li.failure::before {
    content: '■ ';
  }
  .timeline li.system::before {
    content: '◆ ';
  }
  .day {
    display: inline-block;
    min-width: 4.5rem;
    font-variant-numeric: tabular-nums;
  }
  .gridwrap {
    overflow-x: auto;
  }
  table.grid {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  table.grid th,
  table.grid td {
    border: 1px solid var(--divider);
    padding: 0.2rem 0.3rem;
    text-align: center;
  }
  table.grid th[scope='row'] {
    text-align: left;
    white-space: nowrap;
  }
  .tier {
    display: block;
    font-weight: normal;
    font-size: 0.75rem;
    color: var(--text-muted);
  }
  th.d {
    font-weight: normal;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  td.c.ok {
    color: var(--ok);
  }
  td.c.low {
    color: var(--accent);
  }
  td.c.out {
    color: var(--danger);
  }
  td.c.unmeasured {
    color: var(--text-muted);
  }
  .fail {
    border-left: 3px solid var(--danger);
    padding-left: 0.6rem;
    margin: 0.4rem 0;
  }
  .briefing {
    max-width: 50rem;
  }
  .small {
    font-size: 0.9rem;
  }
  .swot {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr));
    gap: 0.8rem;
  }
  .box {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0 0.7rem;
  }
  .action {
    margin: 0.4rem 0;
  }
  .review {
    margin: 0.3rem 0;
  }
  textarea {
    width: 100%;
    max-width: 50rem;
  }
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 0;
  }
</style>
