<!--
  Tasks (spec: Task Building). A task is a reusable template, like a recipe
  or bill of materials: the consumables an activity depletes, and the reusable
  items it utilizes (logged in hours or uses). Running it posts everything at once. The run
  form starts from the planned amounts; correct them to what was really
  used, and the plan learns from the last 5 runs. A recurring task comes due
  in the opening digest and moves to its next date when run.
-->
<script lang="ts">
  import CostBox from '../components/CostBox.svelte';
  import { otherCurrency } from '../stores/money.svelte';
  import { api, errorText, eventStamp, today, type Person, type ProductRow, type RunRecord, type Task, type TaskInput, type TaskKind, type TaskLineInput } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { fmt } from '../entry';
  import Cue from '../components/Cue.svelte';
  import FamilyPicker from '../components/FamilyPicker.svelte';
  import ReadList from '../components/ReadList.svelte';
  import { go, openMeals } from '../stores/nav.svelte';

  const KINDS: [TaskKind, string][] = [
    ['maintenance', 'Maintenance'],
    ['project', 'Project'],
    ['drill', 'Drill'],
    ['routine', 'Routine'],
  ];
  const kindName = (k: TaskKind) => KINDS.find((x) => x[0] === k)?.[1] ?? k;

  let list = $state<Task[]>([]);
  let products = $state<ProductRow[]>([]);
  let people = $state<Person[]>([]);
  let loadError = $state('');
  let loaded = $state(false);
  async function load() {
    try {
      [list, products, people] = await Promise.all([api.tasks(), api.products(null, null), api.household().catch(() => [] as Person[])]);
      loaded = true;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();
  /** Whose chore, in words. */
  const whose = (t: Task) => (t.personIds ?? []).map((id) => people.find((p) => p.id === id)?.name).filter(Boolean).join(', ');
  const productName = (id: string) => {
    const p = products.find((x) => x.id === id);
    return p ? `${p.brand ? `${p.brand} ` : ''}${p.name}` : '';
  };

  // ----- edit
  let form = $state<(TaskInput & { repeat: boolean }) | null>(null);
  let editingId = $state<string | null>(null);
  let formErr = $state('');
  function startNew() {
    form = { name: '', kind: 'maintenance', notes: null, everyDays: 30, nextDue: today(), lines: [], repeat: false, families: [], antiVision: null, personIds: [] };
    editingId = null;
    formErr = '';
    queueMicrotask(() => document.getElementById('t-name')?.focus());
  }
  function startEdit(t: Task) {
    form = {
      name: t.name, kind: t.kind, notes: t.notes, everyDays: t.everyDays ?? 30, nextDue: t.nextDue ?? today(), repeat: t.everyDays !== null, families: [...t.families], antiVision: t.antiVision, personIds: [...(t.personIds ?? [])],
      lines: t.lines.map((l) => ({ id: l.id, productId: l.productId, mode: l.mode, planned: l.planned, wearUnit: l.wearUnit })),
    };
    editingId = t.id;
    formErr = '';
    queueMicrotask(() => document.getElementById('t-name')?.focus());
  }
  function addLine(mode: 'consume' | 'wear') {
    form?.lines.push({ productId: products[0]?.id ?? '', mode, planned: 1, wearUnit: mode === 'wear' ? 'hours' : null });
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    formErr = '';
    const { repeat, ...t } = $state.snapshot(form);
    try {
      await api.saveTask(editingId, { ...t, everyDays: repeat ? Number(t.everyDays) : null, nextDue: repeat ? t.nextDue : null,
        lines: t.lines.map((l: TaskLineInput) => ({ ...l, planned: Number(l.planned) })) });
      announce(editingId ? 'Task saved.' : 'Task added.');
      form = null;
      await load();
    } catch (err) {
      formErr = errorText(err);
    }
  }
  async function remove(t: Task) {
    await api.deleteTask(t.id);
    announce(`Task removed: ${t.name}.`);
    await load();
  }

  // ----- run
  let running = $state<Task | null>(null);
  let runOn = $state(today());
  // Money spent this time beyond the stock used (Stewardship, author 2026-11-30).
  let runCost = $state('');
  let runCurrency = $state('');
  let runHours = $state('');
  let actual = $state<Record<string, number>>({});
  let runNotes = $state('');
  let runErr = $state('');
  function startRun(t: Task) {
    running = t;
    runOn = today();
    runCost = '';
    runCurrency = '';
    runHours = '';
    actual = Object.fromEntries(t.lines.map((l) => [l.id, l.planned]));
    runNotes = '';
    runErr = '';
    queueMicrotask(() => document.getElementById('run-h')?.focus());
  }
  async function run(e: SubmitEvent) {
    e.preventDefault();
    if (!running) return;
    runErr = '';
    try {
      await api.runTask(running.id, { runOn, notes: runNotes || null, costCents: runCost === '' ? null : Math.round(Number(runCost) * 100), currency: runCost === '' ? null : otherCurrency(runCurrency), hours: Number(runHours) > 0 ? Number(runHours) : null, lines: running.lines.map((l) => ({ lineId: l.id, actual: Number(actual[l.id]) })) });
      announce(`Ran ${running.name}. Stock and wear are updated.`);
      running = null;
      await load();
    } catch (err) {
      runErr = errorText(err);
    }
  }

  // ----- history
  let historyOf = $state<string | null>(null);
  let history = $state<RunRecord[]>([]);
  async function showHistory(t: Task) {
    if (historyOf === t.id) {
      historyOf = null;
      return;
    }
    history = await api.taskRuns(t.id);
    historyOf = t.id;
  }
  const signed = (n: number) => (n > 0 ? `+${fmt(n, 2)}` : fmt(n, 2));
</script>

<h1 id="screen-title" tabindex="-1">Tasks</h1>
<p class="hint"><strong>A task keeps up what is already within reach:</strong> tactical and immediate, a to-do or a rhythm (daily, weekly, each season). New ground to develop belongs on <button type="button" class="linkish" onclick={() => go('goals')}>Goals</button>.</p>
<p class="hint">A task lists what an activity uses, like a recipe. Running it takes consumables out of stock and logs hours or uses on tools, all at once.</p>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if loaded}
  <section class="card" aria-labelledby="tasks-h">
    <h2 id="tasks-h">Your tasks</h2>
    {#if list.length === 0}<p class="hint">No tasks yet. Examples: a monthly generator test, a pot of bean soup, a lights-off weekend.</p>{/if}
    <ul class="tasks">
      {#each list as t (t.id)}
        <li>
          <div class="t-head">
            <strong>{t.name}</strong>
            <span class="hint">{kindName(t.kind)}{t.everyDays ? ` · every ${t.everyDays} days, next ${t.nextDue}` : ' · as needed'}{t.lastRun ? ` · last run ${t.lastRun}` : ''}{whose(t) ? ` · chore for ${whose(t)}` : ''}</span>
            {#if t.overdue}<Cue status="out" label="OVERDUE" />{:else if t.due}<Cue status="low" label="DUE" />{/if}
          </div>
          {#if (t.due || t.overdue) && t.antiVision}
            <p class="anti"><strong>If it isn't done:</strong> {t.antiVision}</p>
          {/if}
          {#if t.lines.length}
            <ul class="lines">
              {#each t.lines as l (l.id)}
                <li>{l.mode === 'consume' ? 'Depletes' : 'Utilizes'} {fmt(l.planned, 2)} {l.unitLabel} · {l.product}{#if l.onHand !== null} <span class="hint">({fmt(l.onHand, 2)} on hand)</span>{/if}</li>
              {/each}
            </ul>
          {:else}
            <p class="hint">Nothing listed yet.</p>
          {/if}
          <ReadList families={t.families} text={`${t.name} ${t.notes ?? ''}`} label={t.name} />
          <div class="row">
            <button type="button" class:primary={t.due} onclick={() => startRun(t)} aria-label={`Run ${t.name}`}>Run</button>
            <button type="button" onclick={() => startEdit(t)} aria-label={`Edit ${t.name}`}>Edit</button>
            <button type="button" onclick={() => showHistory(t)} aria-expanded={historyOf === t.id} aria-label={`History of ${t.name}`}>History ({t.runs})</button>
            <button type="button" onclick={() => remove(t)} aria-label={`Remove ${t.name}`}>Remove</button>
          </div>

          {#if running?.id === t.id}
            <form class="sub" onsubmit={run} aria-labelledby="run-h">
              <h3 id="run-h" tabindex="-1">Run: {t.name}</h3>
              <p class="hint">Starts from the plan. Change any amount to what was really used.</p>
              <div class="field"><label for="run-on">Date</label><input id="run-on" type="date" bind:value={runOn} /></div>
              {#each t.lines as l (l.id)}
                <div class="field">
                  <label for={`act-${l.id}`}>{l.product}: {l.mode === 'consume' ? 'depleted' : 'utilized'} ({l.unitLabel})</label>
                  <input id={`act-${l.id}`} type="number" min="0" step="any" bind:value={actual[l.id]} aria-describedby={`act-${l.id}-h`} />
                  <span class="hint" id={`act-${l.id}-h`}>Planned {fmt(l.planned, 2)}{l.onHand !== null ? `; ${fmt(l.onHand, 2)} on hand` : ''}.</span>
                </div>
              {/each}
              <div class="field"><label for="run-notes">Notes</label><input id="run-notes" type="text" bind:value={runNotes} /></div>
              <div class="field"><label for="run-hours">Hours it took (optional)</label><input id="run-hours" type="number" min="0" step="0.25" bind:value={runHours} aria-describedby="run-hours-h" /><span class="hint" id="run-hours-h">Counted in the time-and-labor budget (Reports › Stewardship).</span></div>
              <CostBox id="run-cost" label="Money spent this time" hint="Beyond the stock it used: fuel bought, a fee, a part." bind:amount={runCost} bind:currency={runCurrency} />
              {#if runErr}<p class="error" role="alert">{runErr}</p>{/if}
              <div class="row">
                <button type="submit" class="primary">Post what was used</button>
                <button type="button" onclick={() => (running = null)}>Cancel</button>
              </div>
            </form>
          {/if}

          {#if historyOf === t.id}
            {#if history.length === 0}
              <p class="hint">Not run yet.</p>
            {:else}
              <table class="data">
                <caption class="sr-only">Runs of {t.name}: planned against actual</caption>
                <thead><tr><th scope="col">Date</th><th scope="col">Item</th><th scope="col" class="num">Planned</th><th scope="col" class="num">Actual</th><th scope="col" class="num">Difference</th></tr></thead>
                <tbody>
                  {#each history as h (h.id)}
                    {#each h.lines as l, i (i)}
                      <tr><td>{i === 0 ? eventStamp(h.runOn, h.recordedAt) : ''}</td><td>{l.product}</td><td class="num">{fmt(l.planned, 2)}</td><td class="num">{fmt(l.actual, 2)}</td><td class="num">{signed(l.variance)}</td></tr>
                    {/each}
                  {/each}
                </tbody>
              </table>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
    {#if !form}<button type="button" class="primary" onclick={startNew}>Add a task</button>{/if}
  </section>

  {#if form}
    <form class="card" onsubmit={save} aria-labelledby="tform-h">
      <h2 id="tform-h">{editingId ? 'Edit task' : 'New task'}</h2>
      <div class="grid">
        <div class="field">
          <label for="t-name">Task</label>
          <input id="t-name" type="text" bind:value={form.name} placeholder="For example: Monthly generator test" />
        </div>
        <div class="field">
          <label for="t-kind">Kind</label>
          <select id="t-kind" bind:value={form.kind}>{#each KINDS as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
          <span class="hint">Meals are made and eaten in <button type="button" class="linkish" onclick={() => openMeals()}>Inventory › Meals</button>; a task can't use up food.</span>
        </div>
      </div>
      <FamilyPicker id="t-families" bind:families={form.families!} text={form.name} />
      <ReadList families={form.families ?? []} text={form.name} label={form.name || 'this task'} />
      <div class="field">
        <label class="check"><input type="checkbox" bind:checked={form.repeat} /> Repeats on a schedule</label>
      </div>
      {#if form.repeat}
        <div class="grid">
          <div class="field"><label for="t-every">Every (days)</label><input id="t-every" type="number" min="1" step="1" bind:value={form.everyDays} /></div>
          <div class="field"><label for="t-next">Next due</label><input id="t-next" type="date" bind:value={form.nextDue} /></div>
        </div>
      {/if}

      {#if people.length}
        <fieldset class="field who" aria-describedby="t-who-h">
          <legend>Whose chore</legend>
          <span class="hint" id="t-who-h">Optional. A child's chores show on their kids' page, where they can mark them done.</span>
          {#each people as p (p.id)}
            <label class="check">
              <input type="checkbox" checked={form.personIds?.includes(p.id) ?? false}
                onchange={(e) => { if (!form) return; const on = e.currentTarget.checked; const ids = (form.personIds ?? []).filter((x) => x !== p.id); form.personIds = on ? [...ids, p.id] : ids; }} />
              {p.name}
            </label>
          {/each}
        </fieldset>
      {/if}

      <fieldset class="step">
        <legend>What it depletes and utilizes</legend>
        <p class="hint">
          <strong>Depletes</strong>: a consumable that is used up and leaves stock, such as fuel, food or batteries (counted in pills or other units when the item sets them, otherwise whole containers).
          <strong>Utilizes</strong>: a reusable tool or machine that stays on hand; the run logs its hours or uses toward wear and maintenance, such as the generator itself.
        </p>
        {#if products.length === 0}<p class="hint">Add items in Inventory first.</p>{/if}
        {#each form.lines as l, i (i)}
          <div class="row line" role="group" aria-label={`Item ${i + 1}`}>
            <div class="field">
              <label for={`tl-p-${i}`}>Item</label>
              <select id={`tl-p-${i}`} bind:value={l.productId}>{#each products as p (p.id)}<option value={p.id}>{productName(p.id)}</option>{/each}</select>
            </div>
            <div class="field">
              <label for={`tl-m-${i}`}>How</label>
              <select id={`tl-m-${i}`} bind:value={l.mode} onchange={() => (l.wearUnit = l.mode === 'wear' ? (l.wearUnit ?? 'hours') : null)}>
                <option value="consume">Depletes (consumable)</option>
                <option value="wear">Utilizes (reusable)</option>
              </select>
            </div>
            <div class="field"><label for={`tl-q-${i}`}>Planned amount</label><input id={`tl-q-${i}`} type="number" min="0" step="any" bind:value={l.planned} /></div>
            {#if l.mode === 'wear'}
              <div class="field">
                <label for={`tl-u-${i}`}>Counted in</label>
                <select id={`tl-u-${i}`} bind:value={l.wearUnit}><option value="hours">hours</option><option value="uses">uses</option></select>
              </div>
            {/if}
            <button type="button" onclick={() => form?.lines.splice(i, 1)} aria-label={`Remove item ${i + 1}`}>Remove</button>
          </div>
        {/each}
        <div class="row">
          <button type="button" onclick={() => addLine('consume')} disabled={products.length === 0}>Add a consumable it depletes</button>
          <button type="button" onclick={() => addLine('wear')} disabled={products.length === 0}>Add a reusable item it utilizes</button>
        </div>
      </fieldset>
      <div class="field"><label for="t-notes">Notes or steps</label><textarea id="t-notes" rows="3" value={form.notes ?? ''} oninput={(e) => form && (form.notes = e.currentTarget.value || null)}></textarea></div>
      <div class="field">
        <label for="t-anti">If it isn't done (anti-vision)</label>
        <textarea id="t-anti" rows="2" value={form.antiVision ?? ''} oninput={(e) => form && (form.antiVision = e.currentTarget.value || null)} aria-describedby="t-anti-h"></textarea>
        <span class="hint" id="t-anti-h">What failure looks like if this slips, in a sentence. It shows beside the task when it comes due. Optional.</span>
      </div>
      {#if formErr}<p class="error" role="alert">{formErr}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">{editingId ? 'Save task' : 'Add task'}</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {/if}
{:else}
  <p role="status">Loading…</p>
{/if}

<style>
  .anti {
    margin: 0.3rem 0;
    padding: 0.4rem 0.7rem;
    border: 1px solid var(--border);
    border-left: 4px solid var(--danger);
    max-width: 48rem;
  }
  .tasks {
    list-style: none;
    padding: 0;
  }
  .tasks > li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .t-head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: baseline;
  }
  .lines {
    margin: 0.3rem 0 0.5rem;
    padding-left: 1.25rem;
  }
  .sub {
    margin: 0.75rem 0;
    padding: 0.5rem 1rem 1rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .step {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 0.75rem;
    margin: 0 0 1rem;
  }
  .step legend {
    font-weight: 700;
  }
  .line {
    align-items: flex-end;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  textarea {
    width: 100%;
    max-width: 40rem;
  }
</style>
