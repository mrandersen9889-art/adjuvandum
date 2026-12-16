<!--
  Goals (spec: "Goals"). The milestone ladder (72 hours to 5 years) with the
  household's target rung and the stock targets it implies; then goals,
  lower Maslow tiers first, each with a target date, an even-pace check, and
  every resource it needs (not only money) spread over the months left.
-->
<script lang="ts">
  import { currencyOf, currencyWords, fmtUnits, loadMoney } from '../stores/money.svelte';
  loadMoney();
  import {
    api, errorText, today, type Goal, type GoalCapacity, type GoalInput, type MeasureChoice, type Person, type Readiness, type ResourceKind, type Settings, type SmartCheck,
  } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go, pending } from '../stores/nav.svelte';
  import { tick } from 'svelte';
  import { emergency } from '../stores/emergency.svelte';
  import { fmt } from '../entry';
  import Cue from '../components/Cue.svelte';
  import FamilyPicker from '../components/FamilyPicker.svelte';
  import ReadList from '../components/ReadList.svelte';

  /** Every resource a goal can use, each counted in one fixed unit. */
  const RESOURCES: { key: ResourceKind; label: string; unit: string; help: string }[] = [
    { key: 'money', label: 'Money', unit: '$', help: 'In total, in this household\'s currency.' },
    { key: 'labor', label: 'Time and labor', unit: 'hours', help: 'Hours of work: building, installing, stocking.' },
    { key: 'learning', label: 'Attention and learning', unit: 'hours', help: 'Hours of study, practice or classes.' },
    { key: 'materials', label: 'Materials', unit: 'parts', help: 'How many parts and supplies it takes, as a count. For example, 4 for two barrels, a spigot and a hose.' },
    { key: 'land', label: 'Land and space', unit: 'sq ft', help: 'Floor, shelf or yard space.' },
    { key: 'fuel', label: 'Fuel and energy', unit: 'gal', help: 'Gallons of fuel it uses up.' },
    { key: 'goodwill', label: 'Goodwill', unit: 'favors', help: 'Favors asked of neighbors, family or parish.' },
  ];
  /** "$120" for money; "6 hours" for the rest. */
  const amountText = (n: number, unit: string, digits = 1) => (unit === '$' ? fmtUnits(n) : `${fmt(n, digits)} ${unit}`);
  const TIERS = ['1. Physiological', '2. Safety', '3. Belonging', '4. Esteem', '5. Self-actualization'];
  /** Each kind of goal, with what it means and an example title. */
  const KINDS: { key: string; label: string; help: string; example: string }[] = [
    { key: 'stock', label: 'Build up stock', help: 'More of something on the shelf.', example: 'Two weeks of water for everyone' },
    { key: 'skill', label: 'Learn or practice a skill', help: 'A person moves up a skill level.', example: 'Practice canning tomatoes' },
    { key: 'certification', label: 'Earn or renew a certification', help: 'A course with a card or certificate.', example: 'Renew CPR and first aid' },
    { key: 'pathway', label: 'Add a pathway', help: 'A second, independent way to meet a need.', example: 'Install a rain barrel' },
    { key: 'dependency', label: 'Remove a dependency', help: 'Rely less on an outside system.', example: 'Wood stove, so heat does not need the grid' },
    { key: 'learning', label: 'Study', help: 'Reading or a course without a certificate.', example: 'Read a wild-edibles field guide' },
    { key: 'other', label: 'Something else', help: 'Anything that does not fit above.', example: 'Meet the three nearest neighbors' },
  ];
  const kindOf = (k: string | undefined) => KINDS.find((x) => x.key === k) ?? KINDS[KINDS.length - 1];

  /** The goal being entered, read back in plain words, so the form shows what it will save. */
  function summary(g: GoalInput): string {
    const names = (g.personIds ?? []).map((id) => people.find((p) => p.id === id)?.name).filter(Boolean);
    const who = names.length ? names.join(' and ').replace(/ and (?=.* and )/g, ', ') : null;
    let line = `${g.title.trim() ? `“${g.title.trim()}”` : 'This goal'} for ${who ?? 'the whole household'}${g.targetDate ? `, by ${g.targetDate}` : ''}.`;
    const res = g.resources.filter((x) => Number(x.amount) > 0);
    if (res.length) {
      line += ` It needs ${res
        .map((x) => (x.resource === 'money' ? amountText(Number(x.amount), '$') : `${amountText(Number(x.amount), x.unit)} of ${labelFor(x.resource).toLowerCase()}`))
        .join(', ')} in all.`;
      const from = g.startDate && g.startDate > today() ? g.startDate : today();
      const months = g.targetDate ? (Date.parse(g.targetDate) - Date.parse(from)) / (30.44 * 864e5) : 0;
      const left = 1 - (Number(g.progressPct) || 0) / 100;
      if (months > 0 && left > 0) {
        line += ` That is about ${res.map((x) => amountText((Number(x.amount) * left) / Math.max(months, 1), x.unit)).join(', ')} a month.`;
      }
    }
    return line;
  }

  let r = $state<Readiness | null>(null);
  let settings = $state<Settings | null>(null);
  let list = $state<Goal[]>([]);
  let people = $state<Person[]>([]);
  let cap = $state<GoalCapacity | null>(null);
  let measures = $state<MeasureChoice[]>([]);
  let loadError = $state('');
  async function load() {
    try {
      const [dash, s, g, p, c] = await Promise.all([api.dashboard(), api.settings(), api.goals(), api.household(), api.goalCapacity()]);
      r = dash.readiness;
      settings = s;
      list = g;
      people = p;
      cap = c;
      capMoney = c.money ?? '';
      capHours = c.hours ?? '';
      if (pending.goal) {
        const t = pending.goal;
        pending.goal = null;
        await tick();
        const el = document.getElementById(t === 'active' ? 'active-h' : t === 'targets' ? 'targets-h' : `goal-${t}`) ?? document.getElementById('active-h');
        el?.scrollIntoView?.({ block: 'start' });
        el?.focus();
      }
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  // ----- monthly capacity: what the household can put toward all goals each month
  let capMoney = $state<number | ''>('');
  let capHours = $state<number | ''>('');
  let capMsg = $state('');
  async function saveCap(e: SubmitEvent) {
    e.preventDefault();
    capMsg = '';
    const n = (v: number | '') => (v === '' || v === null ? null : Number(v));
    try {
      await api.saveGoalCapacity(n(capMoney), n(capHours));
      capMsg = 'Monthly capacity saved.';
      announce(capMsg);
      await load();
    } catch (err) {
      capMsg = errorText(err);
    }
  }

  // ----- S.M.A.R.T., advisory: the same checks the backend makes, live while the form is filled in
  function smartPreview(g: GoalInput): SmartCheck[] {
    const words = g.title.trim().split(/\s+/).filter(Boolean).length;
    const amount = Number(g.targetAmount) || 0;
    const unit = (g.targetUnit ?? '').trim() || measureOf(g.measure)?.unit || '';
    const res = g.resources.filter((x) => Number(x.amount) > 0);
    const from = g.startDate || today();
    const months = g.targetDate ? Math.max(1, (Date.parse(g.targetDate) - Date.parse(from)) / (30.4375 * 864e5)) : 1;
    const left = 1 - (Number(g.progressPct) || 0) / 100;
    const ask = (keys: string[]) => res.filter((x) => keys.includes(x.resource)).reduce((n, x) => n + (Number(x.amount) * left) / months, 0);
    // What the other active goals already ask, so this one is judged with them.
    const others = list.filter((x) => x.status === 'active' && x.id !== editingId);
    const otherAsk = (keys: string[]) => others.reduce((n, x) => n + x.monthly.filter((m) => keys.includes(m.resource)).reduce((a, m) => a + m.perMonth, 0), 0);
    const over =
      (cap?.money != null && ask(['money']) > 0 && ask(['money']) + otherAsk(['money']) > cap.money + 0.005) ||
      (cap?.hours != null && ask(['labor', 'learning']) > 0 && ask(['labor', 'learning']) + otherAsk(['labor', 'learning']) > cap.hours + 0.005);
    const a: [boolean, string] = !res.length
      ? [false, 'Enter what it takes (step 4) to check it against the monthly capacity.']
      : cap?.money == null && cap?.hours == null
        ? [false, NEEDS_CAP]
        : over
          ? [false, 'Stretch: with the other active goals, this asks more each month than the household’s capacity.']
          : [true, 'Fits the household’s monthly capacity.'];
    const links = [g.lifeline && 'a lifeline', g.rungDays && 'a milestone', g.families?.length && 'a skill family'].filter(Boolean);
    return [
      { letter: 'S', name: 'Specific', ok: words >= 3, note: words >= 3 ? 'Says what will be done, and for whom.' : 'Say plainly what will be done, in a few words.' },
      { letter: 'M', name: 'Measurable', ok: amount > 0 && !!unit, note: amount > 0 && unit ? `Target: ${fmt(amount, 2)} ${unit}.` : amount > 0 ? 'Add the unit the target is counted in.' : 'Add a target amount and unit (step 3).' },
      { letter: 'A', name: 'Achievable', ok: a[0], note: a[1] },
      { letter: 'R', name: 'Relevant', ok: links.length > 0, note: links.length ? `Linked to ${links.join(', ')}.` : 'Link it to a lifeline or milestone (step 2) or a skill family (step 1).' },
      { letter: 'T', name: 'Time-bound', ok: !!g.targetDate && g.targetDate > from, note: g.targetDate ? (g.targetDate > from ? `By ${g.targetDate}.` : 'The target date should come after the start date.') : 'Add a target date (step 3).' },
    ];
  }
  const NEEDS_CAP = 'Can’t be checked yet: enter the household’s monthly capacity.';
  /** The Achievable note that needs the capacity, from the backend or the live preview. */
  const needsCap = (c: SmartCheck) => c.letter === 'A' && !c.ok && /monthly capacity/.test(c.note) && !/Stretch/.test(c.note);
  function goCapacity() {
    const el = document.getElementById('cap-money');
    el?.scrollIntoView?.({ block: 'center' });
    el?.focus();
  }
  /** Where each month's ask comes from: every active goal's share of money and hours. */
  const askRows = $derived(
    list
      .filter((g) => g.status === 'active')
      .map((g) => ({
        g,
        money: g.monthly.filter((m) => m.resource === 'money').reduce((n, m) => n + m.perMonth, 0),
        hours: g.monthly.filter((m) => m.resource === 'labor' || m.resource === 'learning').reduce((n, m) => n + m.perMonth, 0),
      }))
      .filter((x) => x.money > 0 || x.hours > 0),
  );
  const monthsLeft = (g: Goal) => Math.max(1, (Date.parse(g.targetDate) - Date.parse(today())) / (30.4375 * 864e5));
  const groups = $derived([
    { id: 'active', title: 'Active goals', items: list.filter((g) => g.status === 'active') },
    { id: 'closed', title: 'Done and dropped', items: list.filter((g) => g.status !== 'active') },
  ]);
  const measureOf = (key: string | null | undefined) => measures.find((m) => m.key === key);
  /** Stock goals with a target amount and a measure count their progress from Inventory. */
  const autoIn = (g: GoalInput) => g.kind === 'stock' && !!g.measure && Number(g.targetAmount) > 0;
  function pickMeasure(key: string) {
    if (!form) return;
    form.measure = key || null;
    const m = measureOf(key);
    if (m) {
      form.targetUnit = m.unit;
      if (!(Number(form.targetAmount) > 0) && m.suggested) form.targetAmount = Math.ceil(m.suggested);
    }
  }
  /** A goal slips when it is behind, overdue, or due a check-in: then its anti-vision is shown. */
  const slipping = (g: Goal) => g.status === 'active' && (g.behind || g.overdue || g.checkinDue);

  async function setTarget(days: number) {
    if (!settings) return;
    await api.saveSettings({ ...settings, targetRungDays: days });
    announce(`Target set to ${r?.ladder.find((x) => x.days === days)?.name}.`);
    await load();
  }

  // ----- check-ins: one rhythm for every goal, from each goal's start date
  const CHECKINS = [
    { days: 14, label: 'Every two weeks' },
    { days: 30, label: 'Monthly' },
  ];
  async function setCheckin(days: number) {
    if (!settings) return;
    try {
      await api.saveSettings({ ...settings, checkinDays: days });
      announce(`Goal check-ins set to ${CHECKINS.find((c) => c.days === days)?.label.toLowerCase()}.`);
      await load();
    } catch (e) {
      loadError = errorText(e);
    }
  }
  async function checkIn(g: Goal) {
    try {
      await api.checkInGoal(g.id);
      announce(`Checked in on ${g.title}.`);
      await load();
    } catch (e) {
      loadError = errorText(e);
    }
  }

  // ----- goal form
  const blank = (): GoalInput => ({ title: '', kind: 'stock', maslowTier: 1, targetDate: '', progressPct: 0, planTag: 'staple', resources: [], lifeline: null, rungDays: null, personIds: [], families: [],
    why: null, antiVision: null, targetAmount: null, targetUnit: null, measure: null });
  let form = $state<GoalInput | null>(null);
  let editingId = $state<string | null>(null);
  let formErr = $state('');
  /** In Emergency mode a goal needs only what, for whom and by when; the rest folds away. */
  let showAll = $state(false);
  const brief = $derived(emergency.open && !showAll);
  async function loadMeasures() {
    if (!measures.length) measures = await api.goalMeasures().catch(() => []);
  }
  function startNew() {
    form = blank();
    editingId = null;
    formErr = '';
    showAll = false;
    loadMeasures();
    queueMicrotask(() => document.getElementById('g-title')?.focus());
  }
  /** Edit a goal; `focus` brings a field forward (the "Add a why" prompt opens on the why). */
  function startEdit(g: Goal, focus = 'g-title') {
    form = { title: g.title, kind: g.kind, lifeline: g.lifeline, maslowTier: g.maslowTier, rungDays: g.rungDays, personIds: [...g.personIds], startDate: g.startDate,
      targetDate: g.targetDate, progressPct: g.progressPct, planTag: g.planTag, resources: g.resources.map((x) => ({ ...x })), status: g.status, notes: g.notes,
      families: [...g.families], why: g.why, antiVision: g.antiVision, targetAmount: g.targetAmount, targetUnit: g.targetUnit, measure: g.measure };
    editingId = g.id;
    formErr = '';
    showAll = focus !== 'g-title';
    loadMeasures();
    queueMicrotask(() => document.getElementById(focus)?.focus());
  }
  /** One box per resource: the amount entered for it, or blank. */
  function amountOf(k: ResourceKind): number | '' {
    const r = form?.resources.find((x) => x.resource === k);
    return r && r.amount > 0 ? r.amount : '';
  }
  function setAmount(k: ResourceKind, v: string) {
    if (!form) return;
    const n = v.trim() === '' ? 0 : Number(v);
    const i = form.resources.findIndex((x) => x.resource === k);
    if (!(n > 0)) {
      if (i >= 0) form.resources.splice(i, 1);
    } else if (i >= 0) {
      form.resources[i].amount = n;
    } else {
      form.resources.push({ resource: k, amount: n, unit: unitFor(k) });
    }
  }
  /** Money actually spent so far, beside the money planned (author, 2026-11-30). */
  function spentOf(k: ResourceKind = 'money'): number | '' {
    const r = form?.resources.find((x) => x.resource === k);
    return r?.spent != null ? r.spent : '';
  }
  function setSpent(v: string, k: ResourceKind = 'money') {
    const r = form?.resources.find((x) => x.resource === k);
    if (r) r.spent = v.trim() === '' ? null : Math.max(0, Number(v));
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    formErr = '';
    try {
      await api.saveGoal(editingId, $state.snapshot(form) as GoalInput);
      announce(editingId ? 'Goal saved.' : 'Goal added.');
      form = null;
      await load();
    } catch (err) {
      formErr = errorText(err);
    }
  }
  async function remove(g: Goal) {
    await api.deleteGoal(g.id);
    announce(`Goal removed: ${g.title}.`);
    await load();
  }
  const unitFor = (k: ResourceKind) => RESOURCES.find((x) => x.key === k)?.unit ?? '';
  const labelFor = (k: ResourceKind) => RESOURCES.find((x) => x.key === k)?.label ?? k;
</script>

{#snippet note(c: SmartCheck)}
  {#if c.letter === 'A' && !c.ok && /^Stretch/.test(c.note)}
    Stretch: with the other active goals, this asks more each month than the household’s <button type="button" class="linkish" onclick={goCapacity}>monthly capacity</button>.
  {:else if needsCap(c)}
    can’t be checked yet. Enter the household’s <button type="button" class="linkish" onclick={goCapacity}>monthly capacity</button>: the money and hours a month it can give all its goals together.
  {:else}{c.note}{/if}
{/snippet}

<h1 id="screen-title" tabindex="-1">Goals</h1>
<p class="hint"><strong>A goal is new ground:</strong> something the household can't yet do or doesn't yet have. It is strategic and wider in view, and finite: an end date, a measure and progress. What keeps up what is already within reach belongs on <button type="button" class="linkish" onclick={() => go('tasks')}>Tasks</button>.</p>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if !r || !settings}
  <p role="status">Loading…</p>
{:else}
  <section class="card" aria-labelledby="ladder-h">
    <h2 id="ladder-h">Milestone ladder</h2>
    <p class="hint">Each rung is reached when every measured lifeline covers that many days.</p>
    <ol class="ladder">
      {#each r.ladder as rung (rung.days)}
        <li class:target={rung.days === r.targetDays}>
          <span class="rung">{rung.name}</span>
          {#if rung.achieved}<Cue status="ok" label="REACHED" />{:else}<span class="hint">{rung.reached} of {rung.measured} lifelines</span>{/if}
          {#if rung.days === r.targetDays}<strong>Target</strong>{:else}<button type="button" onclick={() => setTarget(rung.days)} aria-label={`Make ${rung.name} the target`}>Set as target</button>{/if}
        </li>
      {/each}
    </ol>
    {#if r.expiringWithin5yPct !== null}
      <p class="hint">5-year rung: {fmt(r.expiringWithin5yPct, 0)}% of stored food calories expire inside 5 years and count only if rotation replaces them. Production (garden, seed saving, preserved harvest) is added as pathways.</p>
    {/if}
  </section>

  <section class="card" aria-labelledby="targets-h">
    <h2 id="targets-h" tabindex="-1">Stock targets for {r.ladder.find((x) => x.days === r!.targetDays)?.name}</h2>
    <p class="hint">From household profiles; they recalculate when a profile changes. Critical items need a use rate to get a target. Food, water, hygiene and basic medicine carry a 10% giving reserve on top.</p>
    <p class="hint">Buy what is missing: <button type="button" class="linkish" onclick={() => go('shopping')}>Shopping trip ›</button> lists every gap below.</p>
    {#if r.targets.length === 0}
      <p class="hint">Add household members and stock to see targets.</p>
    {:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">What the target rung needs, the giving reserve on top, what is on hand, and the gap</caption>
        <thead><tr><th scope="col">Target</th><th scope="col" class="num">Needed</th><th scope="col" class="num">Giving reserve</th><th scope="col" class="num">On hand</th><th scope="col" class="num">Gap</th></tr></thead>
        <tbody>
          {#each r.targets as t (t.name)}
            <tr>
              <th scope="row">{t.name}</th>
              <td class="num">{fmt(t.need, 0)} {t.unit}</td>
              <td class="num">{t.reserve > 0 ? `+${fmt(t.reserve, 1)} ${t.unit}` : '—'}</td>
              <td class="num">{fmt(t.have + t.reserveHave, 0)} {t.unit}{t.reserveHave > 0 ? ` (${fmt(t.reserveHave, 1)} in reserve)` : ''}</td>
              <td class="num">{#if t.gap > 0}<Cue status="low" label={`${fmt(t.gap, 0)} ${t.unit}`} />{:else}<Cue status="ok" label="MET" />{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
  </section>

  <section class="card" aria-labelledby="goals-h">
    <h2 id="goals-h">Goals</h2>
    <p class="hint">Lower Maslow tiers are listed first; higher tiers are never locked.</p>
    <fieldset class="checkin">
      <legend>Check in on every goal</legend>
      {#each CHECKINS as c (c.days)}
        <label class="opt">
          <input type="radio" name="checkin" value={c.days} checked={settings.checkinDays === c.days} onchange={() => setCheckin(c.days)} />
          {c.label}
        </label>
      {/each}
      <p class="hint">Counted from each goal's start date. A check-in due shows here and in the opening digest.</p>
    </fieldset>
    <form class="capacity" onsubmit={saveCap} aria-labelledby="cap-h">
      <h3 id="cap-h">Monthly capacity</h3>
      <p class="hint">What the household can put toward all its goals each month. When the active goals together ask for more, the ones drawing on it are marked <strong>STRETCH</strong>. Leave a line blank if you'd rather not count it. It is also the household's <strong>budget</strong> for each Stewardship period (Reports › Stewardship › Budget, in every resource).</p>
      <div class="cap-row">
        <div class="field">
          <label for="cap-money">Money a month ({currencyWords()})</label>
          <span class="amount"><span aria-hidden="true">{currencyOf().symbol}</span><input id="cap-money" type="number" min="0" step="any" bind:value={capMoney} /></span>
          {#if cap}<span class="hint">Active goals ask {amountText(cap.askMoney, '$')} a month.</span>{/if}
        </div>
        <div class="field">
          <label for="cap-hours">Hours a month (work and study)</label>
          <span class="amount"><input id="cap-hours" type="number" min="0" step="any" bind:value={capHours} /><span aria-hidden="true">hours</span></span>
          {#if cap}<span class="hint">Active goals ask {amountText(cap.askHours, 'hours')} a month.</span>{/if}
        </div>
        <button type="submit">Save capacity</button>
      </div>
      {#if askRows.length}
        <details class="ask">
          <summary>Where these monthly amounts come from</summary>
          <p class="hint">For each active goal: what it still needs (its total in step 4, less the share already done), spread evenly over the months left to its target date (at least one month). Hours are work plus study.</p>
          <div class="table-scroll"><table class="data">
            <caption class="sr-only">Each active goal's monthly share of money and hours</caption>
            <thead><tr><th scope="col">Goal</th><th scope="col" class="num">Still needed</th><th scope="col" class="num">Months left</th><th scope="col" class="num">Money a month</th><th scope="col" class="num">Hours a month</th></tr></thead>
            <tbody>
              {#each askRows as x (x.g.id)}
                <tr>
                  <th scope="row">{x.g.title}</th>
                  <td class="num">{x.g.resources.filter((r) => ['money', 'labor', 'learning'].includes(r.resource) && r.amount > 0).map((r) => amountText(r.amount * (1 - x.g.progressPct / 100), r.unit)).join(', ')}</td>
                  <td class="num">{fmt(monthsLeft(x.g), 1)}</td>
                  <td class="num">{x.money > 0 ? amountText(x.money, '$') : '—'}</td>
                  <td class="num">{x.hours > 0 ? amountText(x.hours, 'hours') : '—'}</td>
                </tr>
              {/each}
            </tbody>
          </table></div>
        </details>
      {/if}
      {#if capMsg}<p role="status">{capMsg}</p>{/if}
    </form>
    {#if list.length === 0}<p class="hint">No goals yet.</p>{/if}
    {#each groups as grp (grp.id)}
    {#if grp.items.length || grp.id === 'active'}
    <h3 id={`${grp.id}-h`} tabindex="-1">{grp.title}</h3>
    {#if !grp.items.length}<p class="hint">No active goals.</p>{/if}
    <ul class="goals" aria-labelledby={`${grp.id}-h`}>
      {#each grp.items as g (g.id)}
        <li id={`goal-${g.id}`} tabindex="-1">
          <div class="g-head">
            <strong>{g.title}</strong>
            <span class="hint">{TIERS[g.maslowTier - 1]} · {g.planTag === 'experiment' ? 'Experiment' : 'Staple'}{g.people.length ? ` · ${g.people.join(', ')}` : ' · Whole household'}</span>
            {#if g.status !== 'active'}<Cue status="ok" label={g.status === 'done' ? 'DONE' : 'DROPPED'} />
            {:else if g.overdue}<Cue status="out" label="OVERDUE" />
            {:else if g.behind}<Cue status="low" label="BEHIND" />
            {:else}<Cue status="ok" label="ON PACE" />{/if}
            {#if g.stretch}<Cue status="low" label="STRETCH" />{/if}
          </div>
          {#if g.why}
            <p class="why"><span class="hint">Why:</span> {g.why}</p>
          {:else if g.status === 'active'}
            <p class="why"><button type="button" class="linkish" onclick={() => startEdit(g, 'g-why')} aria-label={`Add a why to goal ${g.title}`}>Add a why</button> <span class="hint">What it is for, in your own words.</span></p>
          {/if}
          <div class="bar" role="img" aria-label={`${fmt(g.progressPct, 0)}% done; ${fmt(g.expectedPct, 0)}% expected by now`}>
            <span class="fill" style:width={`${g.progressPct}%`}></span><span class="pace" style:left={`${g.expectedPct}%`}></span>
          </div>
          <p class="hint">
            {fmt(g.progressPct, 0)}% done{#if g.autoProgress && g.onHand !== null}{' '}({fmt(g.onHand, 1)} of {fmt(g.targetAmount ?? 0, 1)} {g.measureUnit} on hand, counted from {g.measureName}){:else if g.targetAmount}{' '}of {fmt(g.targetAmount, 1)} {g.targetUnit ?? ''}{/if}
            · target {g.targetDate}
            {#each g.monthly as m (m.resource)} · {labelFor(m.resource)}: {amountText(m.perMonth, m.unit)} a month{/each}
          </p>
          {#if slipping(g)}
            {#if g.antiVision}
              <p class="anti"><strong>If this fails:</strong> {g.antiVision}</p>
            {:else}
              <p class="hint">No anti-vision yet: <button type="button" class="linkish" onclick={() => startEdit(g, 'g-anti')} aria-label={`Write what failure looks like for ${g.title}`}>write what failure looks like</button>.</p>
            {/if}
          {/if}
          {#if g.status === 'active'}
            <details class="smart">
              <summary>S.M.A.R.T.: {g.smart.filter((c) => c.ok).length} of 5 <span class="hint">(advice only)</span></summary>
              <ul>{#each g.smart as c (c.letter)}<li><Cue status={c.ok ? 'ok' : 'low'} label={c.ok ? 'YES' : 'NOT YET'} /> <strong>{c.letter}</strong> {c.name}: {@render note(c)}</li>{/each}</ul>
            </details>
          {/if}
          <ReadList families={g.families} text={`${g.title} ${g.notes ?? ''}`} label={g.title} />
          {#if g.status === 'active'}
            <p class={g.checkinDue ? 'due' : 'hint'}>
              {#if g.checkinDue}<Cue status="low" label="CHECK-IN DUE" /> Update its progress, then mark it checked in.
              {:else}Next check-in {g.nextCheckin}.{/if}
              {#if g.lastCheckin}<span class="hint">Last checked in {g.lastCheckin}.</span>{/if}
            </p>
          {/if}
          <div class="row">
            {#if g.status === 'active'}
              <button type="button" onclick={() => checkIn(g)} aria-label={`Mark goal ${g.title} checked in today`}>Checked in</button>
            {/if}
            <button type="button" onclick={() => startEdit(g)} aria-label={`Edit goal ${g.title}`}>Edit</button>
            <button type="button" onclick={() => remove(g)} aria-label={`Remove goal ${g.title}`}>Remove</button>
          </div>
        </li>
      {/each}
    </ul>
    {/if}
    {/each}
    {#if !form}<button type="button" class="primary" onclick={startNew}>Add a goal</button>{/if}
  </section>

  {#if form}
    <form class="card" onsubmit={save} aria-labelledby="gform-h">
      <h2 id="gform-h">{editingId ? 'Edit goal' : 'New goal'}</h2>
      {#if brief}
        <p class="hint">Emergency mode: only what, for whom and by when. <button type="button" class="linkish" onclick={() => (showAll = true)}>Show every step</button></p>
      {:else}
        <p class="hint">Four short steps. Only the goal and its target date are required; the S.M.A.R.T. checklist at the end is advice only.</p>
      {/if}

      <fieldset class="step">
        <legend><span class="num" aria-hidden="true">1</span> What do you want to achieve?</legend>
        <div class="grid">
          <div class="field">
            <label for="g-kind">Kind of goal</label>
            <select id="g-kind" bind:value={form.kind} aria-describedby="g-kind-h">{#each KINDS as k (k.key)}<option value={k.key}>{k.label}</option>{/each}</select>
            <span class="hint" id="g-kind-h">{kindOf(form.kind).help}</span>
          </div>
          <div class="field wide">
            <label for="g-title">Goal</label>
            <input id="g-title" type="text" bind:value={form.title} placeholder={`For example: ${kindOf(form.kind).example}`} aria-describedby="g-title-h" />
            <span class="hint" id="g-title-h">One short sentence you'd recognize on a list. Required.</span>
          </div>
          <fieldset class="field who" aria-describedby="g-person-h">
            <legend>Whose goal</legend>
            {#if people.length === 0}
              <p class="hint">No household members yet; the goal is for the whole household.</p>
            {:else}
              {#each people as p (p.id)}
                <label class="check">
                  <input type="checkbox" checked={form.personIds?.includes(p.id) ?? false}
                    onchange={(e) => { if (!form) return; const on = e.currentTarget.checked; const ids = (form.personIds ?? []).filter((x) => x !== p.id); form.personIds = on ? [...ids, p.id] : ids; }} />
                  {p.name}
                </label>
              {/each}
            {/if}
            <span class="hint" id="g-person-h">Check everyone it's for. Leave all unchecked for the whole household.</span>
          </fieldset>
          {#if !brief}
            <div class="wide">
              <FamilyPicker id="g-families" bind:families={form.families!} text={form.title} />
              <ReadList families={form.families ?? []} text={form.title} label={form.title || 'this goal'} />
            </div>
          {/if}
        </div>
      </fieldset>

      {#if brief}
        <div class="field">
          <label for="g-target">Target date</label>
          <input id="g-target" type="date" bind:value={form.targetDate} aria-describedby="g-target-h" />
          <span class="hint" id="g-target-h">When it must be done. Required.</span>
        </div>
      {:else}
      <fieldset class="step">
        <legend><span class="num" aria-hidden="true">2</span> Why it matters</legend>
        <p class="hint">The need it serves sets where the goal sits in the list. Everything here is optional.</p>
        <div class="field wide">
          <label for="g-why">Why (in your own words)</label>
          <textarea id="g-why" rows="2" value={form.why ?? ''} oninput={(e) => form && (form.why = e.currentTarget.value || null)} aria-describedby="g-why-h"></textarea>
          <span class="hint" id="g-why-h">What it is for, beside the need tier below. For example: "So the children have clean water if the city's fails."</span>
        </div>
        <div class="field wide">
          <label for="g-anti">If this fails (anti-vision)</label>
          <textarea id="g-anti" rows="2" value={form.antiVision ?? ''} oninput={(e) => form && (form.antiVision = e.currentTarget.value || null)} aria-describedby="g-anti-h"></textarea>
          <span class="hint" id="g-anti-h">What failure looks like, plainly. It shows beside the goal when it slips or a check-in is due, and in the Goals report.</span>
        </div>
        <div class="grid">
          <div class="field">
            <label for="g-tier">Need it serves (Maslow tier)</label>
            <select id="g-tier" bind:value={form.maslowTier} aria-describedby="g-tier-h">{#each TIERS as t, i (t)}<option value={i + 1}>{t}</option>{/each}</select>
            <span class="hint" id="g-tier-h">Water, food and warmth are 1; safety is 2; family and community are 3. Lower tiers are listed first.</span>
          </div>
          <div class="field">
            <label for="g-lifeline">Lifeline it strengthens</label>
            <select id="g-lifeline" value={form.lifeline ?? ''} onchange={(e) => form && (form.lifeline = e.currentTarget.value || null)}>
              <option value="">None</option>
              {#each r.lifelines as l (l.id)}<option value={l.id}>{l.name}</option>{/each}
            </select>
          </div>
          <div class="field">
            <label for="g-rung">Milestone it works toward</label>
            <select id="g-rung" value={form.rungDays ?? ''} onchange={(e) => form && (form.rungDays = e.currentTarget.value ? Number(e.currentTarget.value) : null)}>
              <option value="">None</option>
              {#each r.ladder as x (x.days)}<option value={x.days}>{x.name}</option>{/each}
            </select>
          </div>
        </div>
      </fieldset>

      <fieldset class="step">
        <legend><span class="num" aria-hidden="true">3</span> When, how much, and how far along</legend>
        <p class="hint">Progress is checked against an even pace from the start date to the target date. More than 10 points behind is flagged.</p>
        <div class="grid">
          <div class="field"><label for="g-start">Start date</label><input id="g-start" type="date" value={form.startDate ?? today()} onchange={(e) => form && (form.startDate = e.currentTarget.value)} /></div>
          <div class="field">
            <label for="g-target">Target date</label>
            <input id="g-target" type="date" bind:value={form.targetDate} aria-describedby="g-target-h" />
            <span class="hint" id="g-target-h">When it should be done. Required.</span>
          </div>
          <div class="field">
            <label for="g-amount">Target amount</label>
            <input id="g-amount" type="number" min="0" step="any" value={form.targetAmount ?? ''}
              oninput={(e) => form && (form.targetAmount = e.currentTarget.value === '' ? null : Number(e.currentTarget.value))} aria-describedby="g-amount-h" />
            <span class="hint" id="g-amount-h">How much, as a number: 56, 4, 1.</span>
          </div>
          <div class="field">
            <label for="g-unit">Counted in</label>
            <input id="g-unit" type="text" value={form.targetUnit ?? ''} oninput={(e) => form && (form.targetUnit = e.currentTarget.value || null)}
              placeholder="gal, people trained, cords" aria-describedby="g-unit-h" disabled={!!measureOf(form.measure)} />
            <span class="hint" id="g-unit-h">{measureOf(form.measure) ? 'Set by what it counts from.' : 'The unit of the target amount.'}</span>
          </div>
          {#if form.kind === 'stock'}
            <div class="field wide">
              <label for="g-measure">Count progress from</label>
              <select id="g-measure" value={form.measure ?? ''} onchange={(e) => pickMeasure(e.currentTarget.value)} aria-describedby="g-measure-h">
                <option value="">Nothing: I'll enter progress by hand</option>
                {#each measures as m (m.key)}<option value={m.key}>{m.name} ({fmt(m.onHand, 1)} {m.unit} on hand)</option>{/each}
              </select>
              <span class="hint" id="g-measure-h">A stock goal can fill in its own progress from Inventory: what is on hand now against the target amount.</span>
            </div>
          {/if}
          <div class="field">
            <label for="g-progress">Progress so far (%)</label>
            {#if autoIn(form)}
              <p class="auto" id="g-progress">
                {fmt(Math.min(100, ((measureOf(form.measure)?.onHand ?? 0) / Number(form.targetAmount)) * 100), 0)}%, counted from Inventory
              </p>
            {:else}
              <input id="g-progress" type="number" min="0" max="100" step="1" bind:value={form.progressPct} aria-describedby="g-progress-h" />
              <span class="hint" id="g-progress-h">0 for a new goal. Update it as you go.</span>
            {/if}
          </div>
          {#if editingId}
            <div class="field">
              <label for="g-status">Status</label>
              <select id="g-status" bind:value={form.status}><option value="active">Active</option><option value="done">Done</option><option value="dropped">Dropped</option></select>
            </div>
          {/if}
        </div>
      </fieldset>

      <fieldset class="step">
        <legend><span class="num" aria-hidden="true">4</span> What it will take</legend>
        <p class="hint">
          Everything it takes to make this work, as counts, not only money. Fill in the <strong>total for the whole goal</strong> on each line that applies,
          and leave the rest blank. The app spreads what's left over the months to the target date.
        </p>
        <div class="res-list">
          {#each RESOURCES as x (x.key)}
            <div class="field res-line">
              <label for={`g-amt-${x.key}`}>{x.label} ({x.unit === '$' ? currencyWords() : x.unit})</label>
              <span class="amount">
                {#if x.unit === '$'}<span aria-hidden="true">{currencyOf().symbol}</span>{/if}
                <input id={`g-amt-${x.key}`} type="number" min="0" step="any" value={amountOf(x.key)} oninput={(e) => setAmount(x.key, e.currentTarget.value)} aria-describedby={`g-amt-${x.key}-h`} />
                {#if x.unit !== '$'}<span aria-hidden="true">{x.unit}</span>{/if}
              </span>
              <span class="hint" id={`g-amt-${x.key}-h`}>{x.help}</span>
              {#if x.key === 'labor' && amountOf('labor') !== ''}
                <label for="g-put-in">Hours put in so far (optional)</label>
                <span class="amount"><input id="g-put-in" type="number" min="0" step="any" value={spentOf('labor')} oninput={(e) => setSpent(e.currentTarget.value, 'labor')} /><span aria-hidden="true">hours</span></span>
              {/if}
              {#if x.key === 'money' && amountOf('money') !== ''}
                <label for="g-spent">Spent so far (optional, {currencyWords()})</label>
                <span class="amount"><span aria-hidden="true">{currencyOf().symbol}</span><input id="g-spent" type="number" min="0" step="any" value={spentOf()} oninput={(e) => setSpent(e.currentTarget.value)} aria-describedby="g-spent-h" /></span>
                <span class="hint" id="g-spent-h">Money actually spent on this goal, beside what was planned. Stewardship counts it.</span>
              {/if}
            </div>
          {/each}
        </div>
        <div class="field tag">
          <label for="g-tag">Staple or experiment</label>
          <select id="g-tag" bind:value={form.planTag} aria-describedby="g-tag-h">
            <option value="staple">Staple (proven, low risk)</option>
            <option value="experiment">Experiment (small, affordable to lose)</option>
          </select>
          <span class="hint" id="g-tag-h">The barbell: most resources go to staples, and a small, capped share goes to experiments.</span>
        </div>
      </fieldset>

      <div class="field"><label for="g-notes">Notes</label><textarea id="g-notes" rows="2" value={form.notes ?? ''} oninput={(e) => form && (form.notes = e.currentTarget.value || null)}></textarea></div>

      <section class="smart-form" aria-labelledby="g-smart-h">
        <h3 id="g-smart-h">S.M.A.R.T. checklist <span class="hint">(advice only; the goal saves either way)</span></h3>
        <ul>
          {#each smartPreview(form) as c (c.letter)}
            <li><Cue status={c.ok ? 'ok' : 'low'} label={c.ok ? 'YES' : 'NOT YET'} /> <strong>{c.letter}</strong> {c.name}: {@render note(c)}</li>
          {/each}
        </ul>
      </section>
      {/if}

      <p class="summary" aria-live="polite"><strong>Summary:</strong> {summary(form)}</p>
      {#if formErr}<p class="error" role="alert">{formErr}</p>{/if}
      <div class="row">
        <button type="submit" class="primary">{editingId ? 'Save goal' : 'Add goal'}</button>
        <button type="button" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  {/if}
{/if}

<style>
  .checkin {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0 0 0.8rem;
  }
  .checkin .opt {
    display: inline-flex;
    gap: 0.4rem;
    align-items: baseline;
    margin-right: 1.2rem;
    font-weight: normal;
  }
  .due {
    margin: 0.3rem 0;
  }
  .capacity {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 0.75rem;
    margin: 0 0 0.8rem;
  }
  .capacity h3 {
    margin: 0.2rem 0;
  }
  .cap-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
    align-items: flex-end;
  }
  .why {
    margin: 0.25rem 0;
  }
  .anti {
    margin: 0.3rem 0;
    padding: 0.4rem 0.7rem;
    border: 1px solid var(--border);
    border-left: 4px solid var(--danger);
    max-width: 48rem;
  }
  .ask {
    margin-top: 0.5rem;
  }
  .ask summary,
  .smart summary {
    cursor: pointer;
  }
  .smart ul,
  .smart-form ul {
    list-style: none;
    padding: 0;
    margin: 0.3rem 0;
    display: grid;
    gap: 0.25rem;
  }
  .smart-form {
    max-width: 48rem;
    margin: 0.5rem 0 1rem;
  }
  .auto {
    margin: 0.3rem 0;
    font-style: italic;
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
  @media (forced-colors: active) {
    .anti {
      border-color: CanvasText;
    }
  }
  .ladder {
    list-style: none;
    padding: 0;
    display: grid;
    gap: 0.4rem;
  }
  .ladder li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1rem;
    padding: 0.4rem 0.8rem;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
  }
  .ladder li.target {
    border: 2px solid var(--accent);
  }
  .rung {
    font-weight: 700;
    min-width: 7rem;
  }
  .goals {
    list-style: none;
    padding: 0;
  }
  .goals li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .g-head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: baseline;
  }
  .bar {
    position: relative;
    height: 0.6rem;
    max-width: 30rem;
    margin: 0.4rem 0;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 0.3rem;
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--accent);
  }
  .pace {
    position: absolute;
    top: -0.25rem;
    bottom: -0.25rem;
    width: 2px;
    background: var(--text);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .wide input {
    width: 100%;
    max-width: 40rem;
  }
  .step {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem 0.75rem;
    margin: 0 0 1rem;
  }
  .step legend {
    font-weight: 700;
    font-size: 1.05rem;
    padding: 0 0.3rem;
  }
  .step .num {
    display: inline-block;
    min-width: 1.6rem;
    margin-right: 0.3rem;
    border: 2px solid var(--accent);
    border-radius: 50%;
    text-align: center;
  }
  .who {
    border: none;
    padding: 0;
    margin: 0 0 0.75rem;
  }
  .who legend {
    font-weight: 700;
    padding: 0;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.25rem;
  }
  .res-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(17rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .res-line {
    margin-bottom: 0.75rem;
  }
  .amount {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .amount input {
    max-width: 9rem;
  }
  .tag {
    margin-top: 1rem;
    max-width: 28rem;
  }
  .summary {
    padding: 0.6rem 0.8rem;
    border-left: 4px solid var(--accent);
    background: var(--surface-2);
    max-width: 48rem;
  }
  textarea {
    width: 100%;
    max-width: 40rem;
  }
</style>
