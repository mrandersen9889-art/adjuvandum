<!--
  Emergency mode (spec, "Emergency mode"): a terminal-style view inside the
  same window, one keystroke away (Ctrl+E, and back). Dark only, no motion,
  and a single chime when a critical item first appears.

  It shows, in order: critical alerts; rations (daily use against plan, with
  a suggested level the household confirms); the plan's checklist; contacts
  and the communications plan; utility shutoffs; child pickup. Declaring an
  emergency starts the day count and tightens reminders; ending it asks for
  the after-action review.

  Energy: nothing runs on a timer. Figures are fetched when the view opens and
  after each action, so the view costs nothing while it sits on screen.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorText, stamp, type Calling, type GrabList, type DurationKey, type EmergencyView, type Plan, type TestScenario, type TieAudit, type Cynefin, type HazardTrigger } from '../api';
  import TieAuditFields from '../components/TieAuditFields.svelte';
  import CynefinField from '../components/CynefinField.svelte';
  import AlertButtons from '../components/AlertButtons.svelte';
  import { openWhereAmI } from '../stores/where.svelte';
  import { announce } from '../stores/announce.svelte';
  import { go, type ScreenId } from '../stores/nav.svelte';
  import { emergency, toggleEmergency } from '../stores/emergency.svelte';

  let v = $state<EmergencyView | null>(null);
  let scenarios = $state<TestScenario[]>([]);
  let loadError = $state('');
  let msg = $state('');
  let msgErr = $state(false);

  // Critical items already chimed for in this session: one chime per new item, never a loop.
  const chimed = new Set<string>();
  function chime() {
    try {
      const Ctx = (window as unknown as { AudioContext?: typeof AudioContext }).AudioContext;
      if (!Ctx) return;
      const ctx = new Ctx();
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.frequency.value = 880;
      g.gain.setValueAtTime(0.15, ctx.currentTime);
      g.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.6);
      o.connect(g).connect(ctx.destination);
      o.start();
      o.stop(ctx.currentTime + 0.6);
      o.onended = () => ctx.close();
    } catch {
      /* no sound device: the alert list still shows */
    }
  }

  async function load() {
    try {
      v = await api.emergencyView();
      calling = await api.calling();
      const fresh = v.critical.filter((r) => !chimed.has(r.key));
      fresh.forEach((r) => chimed.add(r.key));
      if (fresh.length) chime();
      // Choose the plan that answers the event, again whenever the event changes (walk-through,
      // 2026-12-08: declaring a winter storm kept the Tornado plan chosen before it).
      const sc = v.state.active ? (v.state.scenario ?? '') : null;
      if (!planId || !v.plans.plans.some((p) => p.id === planId) || planFor !== sc) {
        planId = defaultPlan(v)?.id ?? '';
        planFor = sc;
      }
    } catch (e) {
      loadError = errorText(e);
    }
  }

  // The screens most needed to respond to people and circumstances during an emergency.
  const RESPOND: [ScreenId, string, string][] = [
    ['inventory', 'Inventory', 'Take food, water and medicine from stock; logging use keeps the ration check honest.'],
    ['household', 'Household', 'Who is here, their needs and medical notes; record an arrival.'],
    ['relationships', 'Relationships', 'Neighbors, family and parish: who can help, who needs help; log help given and received; take someone in.'],
    ['giving', 'Giving', 'What can be given without going below the household’s floor.'],
    ['library', 'Library', 'Guides, quick cards and manuals: first aid, water, heat, sanitation.'],
    ['tasks', 'Tasks', 'Run a meal or a routine and post what it uses.'],
    ['plans', 'Emergency Plans', 'Change a plan, a role or a contact as things change.'],
    ['bugout', 'Bug out', 'Leaving home: what to grab, the kits, and who carries what.'],
    ['kits', 'Kits', 'What is packed in each kit and what it weighs.'],
    ['testrun', 'Hunker-Down Test', 'See what runs out next from today’s stock.'],
    ['bugouttest', 'Bug-Out Test', 'See how long the kits last if you leave now.'],
  ];

  // Dark only and no motion are set by the app frame (Shell) for the whole of Emergency mode.
  onMount(() => {
    load();
    api.testRunScenarios().then((s) => (scenarios = s)).catch(() => {});
  });

  function say(text: string, err = false) {
    msg = text;
    msgErr = err;
    announce(text);
  }
  async function act(fn: () => Promise<unknown>, done: string) {
    try {
      await fn();
      await load();
      emergency.changed++; // the banner over every screen rereads the state
      say(done);
      return true;
    } catch (e) {
      say(errorText(e), true);
      return false;
    }
  }

  // ----- declare and end
  let scen = $state('');
  let expected = $state<DurationKey>('likely');
  // Start at the length the household's risk tolerance plans for (Household › How we weigh risk).
  Promise.resolve().then(() => api.riskTolerance()).then((t) => { if (expected === 'likely' && (t.length === 'long' || t.length === 'short')) expected = t.length; }).catch(() => {});
  /** An evacuation (bug out) has its own lengths: 1, 3, 7 or 30 days. */
  let bugDays = $state<'1' | '3' | '7' | '30'>('3');
  const chosen = $derived(scenarios.find((s) => s.id === scen));
  async function declare(e: Event) {
    e.preventDefault();
    const bug = scen === 'bug_out';
    await act(
      () => api.startEmergency(scen || null, bug ? bugDays : expected),
      `Emergency declared: ${bug ? 'Evacuation (bug out)' : (chosen?.name ?? 'Emergency')}. Reminders are tightened.`,
    );
  }

  // ----- the grab list, while leaving (evacuation, "When it hits")
  let grab = $state<GrabList | null>(null);
  let grabbed = $state<Record<string, boolean>>({});
  $effect(() => {
    if (v?.state.active && v.state.scenario === 'bug_out' && v.state.phase === 'hits' && !grab) api.grabList().then((g) => (grab = g)).catch(() => {});
  });
  let calling = $state<Calling | null>(null);
  let ending = $state(false);
  let review = $state({ whatHappened: '', why: '', whatChanges: '', cynefin: null as Cynefin | null });
  let ties = $state<TieAudit>({ tiesHeld: [], tiesBroke: [], tiesNew: [] });
  /** Everyone outside the household, for the tie audit. */
  const outside = $derived(calling ? calling.tiers.filter((t) => t.key !== 'household').flatMap((t) => t.people) : []);
  function startEnding() {
    ending = true;
    // Whoever was reached during the emergency held: start the audit from there.
    ties = { tiesHeld: outside.filter((p) => p.reached).map((p) => p.id), tiesBroke: [], tiesNew: [] };
    queueMicrotask(() => document.getElementById('en-w')?.focus());
  }
  async function end(e: Event) {
    e.preventDefault();
    const ok = await act(
      () => api.endEmergency({ whatHappened: review.whatHappened || null, why: review.why || null, whatChanges: review.whatChanges || null, cynefin: review.cynefin, ...$state.snapshot(ties) }),
      'Emergency ended. The review is saved with it.',
    );
    if (ok) {
      ending = false;
      review = { whatHappened: '', why: '', whatChanges: '', cynefin: null };
      // Ending an emergency leaves Emergency mode too (user decision 2026-11-23).
      if (emergency.open) toggleEmergency();
    }
  }

  // ----- the stages after the event (the arc; Phase 8)
  const STAGE_LABEL: Record<string, string> = { acute: 'Acute', recovery: 'Recovery', rebuilding: 'Rebuilding' };
  const STAGE_WHAT: Record<string, string> = {
    acute: 'The first days: water, warmth, medicine, and reaching each other. Close ties carry the household.',
    recovery: 'Weeks: restoring routines and supplies, helping neighbors. Bridging ties matter more.',
    rebuilding: 'Months: repairs, work, school, aid. Linking ties to agencies and institutions matter most.',
  };

  // ----- tiered calling
  async function reached(pid: string, name: string, on: boolean) {
    try {
      calling = await api.setReached(pid, on);
      say(on ? `${name}: reached.` : `${name}: not reached.`);
    } catch (e) {
      say(errorText(e), true);
    }
  }

  // ----- plan checklist (ticks are kept only while the app is open)
  let planId = $state('');
  let planFor: string | null | undefined = undefined;
  let ticked = $state<Record<string, boolean>>({});
  function defaultPlan(x: EmergencyView): Plan | undefined {
    const sc = x.state.scenario;
    if (sc === 'bug_out') return x.plans.plans.find((p) => p.event === 'evacuation') ?? x.plans.plans[0];
    return (sc && x.plans.plans.find((p) => p.scenarios.includes(sc))) || x.plans.plans[0];
  }
  const plan = $derived(v?.plans.plans.find((p) => p.id === planId));
  // Triggers tied to the plan (batch H): loaded once when the screen opens.
  let triggers = $state<HazardTrigger[]>([]);
  api.hazardTriggers().then((t) => (triggers = t)).catch(() => {});
  const planTriggers = $derived(triggers.filter((t) => t.planId === planId && (t.line || t.action)));
  const roles = $derived(v ? v.plans.roles.filter((r) => r.planId === null || r.planId === planId) : []);
  // A sudden event is happening: "When it hits" comes first. Afterward: the aftermath list.
  const hitting = $derived(!!v?.state.active && v.state.phase === 'hits');
  const aftermath = $derived(!!v?.state.active && v.state.phase !== 'hits');
  // A slow-building event (a winter storm, an outage) starts in the aftermath with no moment of impact, and its
  // "When it hits" steps (heat one room, drip the faucets) still apply: both lists stay open (walk-through F30,
  // author 2026-12-08: "Lets see how it looks when you apply your proposal").
  const slow = $derived(aftermath && !!v?.state.aftermathAt && v.state.aftermathAt === v.state.startedAt);
  let showOther = $state(false);

  const n0 = (x: number | null) => (x === null ? '?' : x.toLocaleString('en-US', { maximumFractionDigits: 1 }));
</script>

<div class="terminal" role="region" aria-label="Emergency home">
  <div class="top">
    <div class="title-row">
      <h1 id="screen-title" tabindex="-1">Emergency home</h1>
      <button type="button" onclick={openWhereAmI}>Where am I now</button>
      <AlertButtons />
    </div>
    <p class="status" role="status">
      {#if v?.state.active && hitting}
        &gt; {v.state.scenarioName.toUpperCase()} · HAPPENING NOW · declared {stamp(v.state.startedAt)}
      {:else if v?.state.active}
        &gt; {v.state.scenarioName.toUpperCase()} · DAY {v.rations.day} OF {v.state.expectedDays} ({v.state.expectedLabel}) · since {stamp(v.state.aftermathAt ?? v.state.startedAt)}
      {:else if v}
        &gt; NO EMERGENCY DECLARED
      {/if}
    </p>
  </div>

  {#if msg}<p class={msgErr ? 'err' : 'okmsg'} role={msgErr ? 'alert' : 'status'}>{msg}</p>{/if}
  {#if loadError}<p class="err" role="alert">{loadError}</p>{/if}

  {#if v}
    {#if !v.state.active}
      <form class="block" onsubmit={declare} aria-labelledby="dc-h">
        <h2 id="dc-h">[0] Declare an emergency</h2>
        <p>Starts the day count and the ration check, and raises stock and drill warnings to critical until it ends.</p>
        <div class="line">
          <label for="em-s">Event</label>
          <select id="em-s" bind:value={scen}>
            <option value="">Another emergency (2 weeks)</option>
            <option value="bug_out">Evacuation (bug out): leaving home</option>
            {#each scenarios as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
          </select>
          {#if scen === 'bug_out'}
            <label for="em-bx">Expected length</label>
            <select id="em-bx" bind:value={bugDays}><option value="1">1 day</option><option value="3">3 days</option><option value="7">7 days</option><option value="30">30 days</option></select>
          {:else if chosen}
            <label for="em-x">Expected length</label>
            <select id="em-x" bind:value={expected}>
              <option value="short">{chosen.durations.short.label}</option>
              <option value="likely">{chosen.durations.likely.label}</option>
              <option value="long">{chosen.durations.long.label}</option>
            </select>
          {/if}
          <button type="submit">Declare</button>
        </div>
      </form>
    {/if}

    {#if v.state.active && !hitting}
      {@const stage = v.state.stage || 'acute'}
      <section class="block" aria-labelledby="stg-h">
        <h2 id="stg-h">Stage: {STAGE_LABEL[stage] ?? 'Acute'}</h2>
        <p class="dim">{STAGE_WHAT[stage] ?? ''}</p>
        <div class="line">
          {#each (['acute', 'recovery', 'rebuilding'] as const).filter((s) => s !== stage) as s (s)}
            <button type="button" onclick={() => act(() => api.setEmergencyStage(s), `Stage: ${STAGE_LABEL[s]}.`)}>Move to {STAGE_LABEL[s].toLowerCase()}</button>
          {/each}
        </div>
      </section>
    {/if}

    {#if hitting}
      <section class="block hits" aria-labelledby="hit-h">
        <h2 id="hit-h">Happening now</h2>
        {#if v.state.impact}<p>{v.state.impact}</p>{/if}
        <p>Follow the plan's "When it hits" steps below. When it has passed, start the aftermath: the day count, rations and the "Afterward" steps.</p>
        <button type="button" onclick={() => act(() => api.emergencyPassed(), `${v!.state.scenarioName} has passed. The aftermath begins: day 1.`)}>{v.state.scenario === 'bug_out' ? 'We are out: start the day count' : 'It has passed: start the aftermath'}</button>
      </section>
      {#if v.state.scenario === 'bug_out' && grab}
        <section class="block" aria-labelledby="gl-h">
          <h2 id="gl-h">Grab list</h2>
          {#each grab.tiers as [t, label] (t)}
            {@const rows = grab.rows.filter((r) => r.tier === t)}
            {#if rows.length}
              <h3>{label}{grab.targets[t === 'if_time' ? 'ifTime' : t] != null ? ` (in ${grab.targets[t === 'if_time' ? 'ifTime' : t]} minutes)` : ''}</h3>
              <ul class="checklist">
                {#each rows as r (r.kind + r.id)}
                  <li><label><input type="checkbox" bind:checked={grabbed[r.kind + r.id]} /> {r.name}{r.who ? ` (${r.who})` : ''}{r.place ? `, from ${r.place}` : ''}</label></li>
                {/each}
              </ul>
            {/if}
          {/each}
          {#if grab.rows.some((r) => !r.tier)}<p class="dim">Not sorted: {grab.rows.filter((r) => !r.tier).map((r) => r.name).join(', ')}.</p>{/if}
          {#if !grab.rows.length}<p class="dim">Nothing on the grab list. Kits and grab items are set on Kits and Bug out.</p>{/if}
        </section>
      {/if}
      {@render planBlock()}
    {/if}

    <section class="block" aria-labelledby="cr-h">
      <h2 id="cr-h">[1] Critical</h2>
      {#if v.critical.length}
        <ul>
          {#each v.critical as r (r.key)}<li><span class="crit">■ CRITICAL</span> {r.title}. <span class="dim">{r.detail}</span></li>{/each}
        </ul>
      {:else}<p>● Nothing critical.</p>{/if}
    </section>

    <section class="block" aria-labelledby="ra-h">
      <h2 id="ra-h">[2] Rations: {v.rations.level === 'reduced' ? 'REDUCED (2/3)' : 'NORMAL'}</h2>
      {#if v.rations.people.length}
        <table>
          <caption class="sr-only">Daily calories for each person</caption>
          <thead><tr><th scope="col">Person</th><th scope="col" class="num">Normal kcal/day</th><th scope="col" class="num">Reduced kcal/day</th></tr></thead>
          <tbody>
            {#each v.rations.people as p (p.name)}
              <tr class:on={v.rations.level === 'reduced'}><td>{p.name}</td><td class="num">{p.normalKcal.toLocaleString('en-US')}</td><td class="num">{p.reducedKcal.toLocaleString('en-US')}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
      {#if v.rations.incompleteProfiles.length}<p class="dim">Not counted (profile incomplete): {v.rations.incompleteProfiles.join(', ')}.</p>{/if}
      <p>
        Food: {n0(v.rations.foodDays)} days at normal, {n0(v.rations.foodDaysReduced)} at 2/3{v.rations.shelfStableOnly ? ', shelf-stable only (no fridge or freezer)' : ''}.
        Water: {n0(v.rations.waterDays)} days.
        {#if v.state.active}{v.rations.remainingDays} days expected to remain.{/if}
        {#if v.rations.actualKcalDay !== null}Logged use: {v.rations.actualKcalDay.toLocaleString('en-US')} kcal a day against {v.rations.planKcalDay.toLocaleString('en-US')} planned.{/if}
      </p>
      {#each v.rations.notes as n, i (i)}<p class="dim">{n}</p>{/each}
      {#if v.rations.suggestion}
        <div class="suggest" role="alert">
          <p><strong>Suggested: {v.rations.suggestion.to === 'reduced' ? 'reduced rations (2/3)' : 'back to normal rations'}.</strong> {v.rations.suggestion.why}</p>
          <button type="button" onclick={() => act(() => api.setRations(v!.rations.suggestion!.to), v!.rations.suggestion!.to === 'reduced' ? 'Reduced rations confirmed.' : 'Normal rations confirmed.')}>
            Confirm {v.rations.suggestion.to === 'reduced' ? 'reduced' : 'normal'} rations
          </button>
        </div>
      {:else if v.state.active}
        <button type="button" onclick={() => act(() => api.setRations(v!.rations.level === 'reduced' ? 'normal' : 'reduced'), 'Rations changed.')}>
          Switch to {v.rations.level === 'reduced' ? 'normal' : 'reduced (2/3)'} rations
        </button>
      {/if}
    </section>

    {#if !hitting}{@render planBlock()}{/if}

    <section class="block" aria-labelledby="ct-h">
      <h2 id="ct-h">[4] Contacts</h2>
      {#if v.plans.comms.outOfTown}
        <p>Out-of-town: <strong>{v.plans.comms.outOfTown.name}</strong>{v.plans.comms.outOfTown.phone ? ` · ${v.plans.comms.outOfTown.phone}` : ''}{v.plans.comms.outOfTown.radio ? ` · radio ${v.plans.comms.outOfTown.radio}` : ''}</p>
      {:else}<p class="dim">No out-of-town contact set.</p>{/if}
      {#if v.plans.comms.plan.radioChannels}<p>Radio: {v.plans.comms.plan.radioChannels}</p>{/if}
      {#if v.plans.comms.plan.checkinTimes}<p>Check in: {v.plans.comms.plan.checkinTimes}</p>{/if}
      {#if v.state.active && calling?.on}
        {#if calling.warning}<p class="crit" role="status">■ {calling.warning}</p>{/if}
        {#each calling.tiers as t (t.key)}
          <h3>{t.title}</h3>
          {#if t.people.length === 0}<p class="dim">Nobody listed.</p>{:else}
            <ul class="calls">
              {#each t.people as p (p.id)}
                <li>
                  <label class="check">
                    <input type="checkbox" checked={p.reached} onchange={(e) => reached(p.id, p.name, e.currentTarget.checked)} />
                    {p.name}{p.phone ? ` · ${p.phone}` : ''}{p.radio ? ` · radio ${p.radio}` : ''}
                  </label>
                  {#if p.note}<span class="dim">{p.note}</span>{/if}
                  {#if t.key === 'wider'}<span class="dim">{p.circle}{p.trust === 'yes' ? ' · would show up' : p.trust === 'likely' ? ' · likely' : p.trust === 'unsure' ? ' · unsure' : ''}</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
        {/each}
        <p class="dim">Tick each person once reached. Ticks are kept until the emergency ends, and start its review.</p>
      {:else if v.plans.comms.callingOrder.length}
        <ol>{#each v.plans.comms.callingOrder as c (c.id)}<li>{c.name}{c.phone ? ` · ${c.phone}` : ''}{c.radio ? ` · radio ${c.radio}` : ''}</li>{/each}</ol>
      {/if}
    </section>

    <section class="block" aria-labelledby="so-h">
      <h2 id="so-h">[5] Utility shutoffs</h2>
      {#if v.plans.shutoffs.length}
        <ul>
          {#each v.plans.shutoffs as s (s.id)}
            <li>{s.name}: {[s.location, s.whereText].filter(Boolean).join(', ') || 'place not set'}{s.tool || s.toolText ? `; tool: ${s.tool ?? s.toolText}` : ''}{#if s.toolMissing} <span class="crit">■ TOOL NOT ON HAND</span>{/if}{s.steps ? `. ${s.steps}` : ''}</li>
          {/each}
        </ul>
      {:else}<p class="dim">None recorded.</p>{/if}
    </section>

    <section class="block" aria-labelledby="pk-h">
      <h2 id="pk-h">[6] Child pickup</h2>
      {#if v.plans.pickups.length}
        <ul>{#each v.plans.pickups as k (k.id)}<li>{k.child} at {k.place}{k.arrangement ? `: ${k.arrangement}` : ''}. May pick up: {k.authorizedNames.join(', ') || 'no one listed'}.</li>{/each}</ul>
      {:else}<p class="dim">None recorded.</p>{/if}
    </section>

    <section class="block" aria-labelledby="rs-h">
      <h2 id="rs-h">[7] Respond</h2>
      <p>Every screen works in Emergency mode. The ones most often needed:</p>
      <ul class="respond">
        {#each RESPOND as [screen, label, why] (screen)}
          <li><button type="button" onclick={() => go(screen)}>{label}</button> <span class="dim">{why}</span></li>
        {/each}
      </ul>
    </section>

    {#if v.state.active}
      <section class="block" aria-labelledby="en-h">
        <h2 id="en-h">[8] End the emergency</h2>
        {#if ending}
          <form onsubmit={end}>
            <p>After-action review: what happened, why, and what changes.</p>
            <div class="line"><label for="en-w">What happened</label><input id="en-w" type="text" bind:value={review.whatHappened} /></div>
            <div class="line"><label for="en-y">Why</label><input id="en-y" type="text" bind:value={review.why} /></div>
            <div class="line"><label for="en-c">What changes</label><input id="en-c" type="text" bind:value={review.whatChanges} /></div>
            <CynefinField id="en-kind" bind:value={review.cynefin} />
            <TieAuditFields id="en-ties" people={outside} bind:value={ties} />
            <div class="line"><button type="submit">End the emergency</button><button type="button" onclick={() => (ending = false)}>Cancel</button></div>
          </form>
        {:else}
          <button type="button" onclick={startEnding}>End the emergency…</button>
        {/if}
      </section>
    {/if}
  {/if}
</div>

{#snippet steps(p: Plan, which: 'hits' | 'after')}
  {@const list = which === 'hits' ? p.steps : p.afterSteps}
  <h3>{which === 'hits' ? 'When it hits' : 'Afterward'}</h3>
  {#if list.length}
    <ol class="checklist">
      {#each list as s, i (i)}
        <li><label><input type="checkbox" bind:checked={ticked[`${p.id}:${which}:${i}`]} /> {s}</label></li>
      {/each}
    </ol>
  {:else}<p class="dim">No steps written.</p>{/if}
{/snippet}

{#snippet toggle()}
  <p><button type="button" class="link" aria-expanded={showOther} onclick={() => (showOther = !showOther)}>
    {showOther ? 'Hide' : 'Show'} the {hitting ? '"Afterward"' : '"When it hits"'} steps
  </button></p>
{/snippet}

{#snippet planBlock()}
  <section class="block" aria-labelledby="pl-h">
    <h2 id="pl-h">[3] Plan</h2>
    <div class="line">
      <label for="em-p">Plan</label>
      <select id="em-p" bind:value={planId}>{#each v?.plans.plans ?? [] as p (p.id)}<option value={p.id}>{p.title}</option>{/each}</select>
    </div>
    {#if plan}
      {#each [['Shelter spot', plan.shelterSpot], ['Ways out', plan.exits], ['Meet outside', plan.meetNear], ['Meet away', plan.meetFar], ['Destination', plan.destination], ['Routes', plan.routes]] as [k, val] (k)}
        {#if val}<p>{k}: <strong>{val}</strong></p>{/if}
      {/each}
      {#if planTriggers.length}
        <h3 id="em-tg-h">Triggers for this plan</h3>
        <ul aria-labelledby="em-tg-h">
          {#each planTriggers as t (t.id)}
            <li><strong>{t.hazard}</strong>{t.watch ? `: watch ${t.watch}` : ''}{t.line ? `; at ${t.line}` : ''}{t.action ? `, ${t.action}` : ''}</li>
          {/each}
        </ul>
      {/if}
      <!-- Always in the natural order of events: When it hits, then Afterward (user request 2026-11-20).
           The phase not yet or no longer current is folded away behind a button in its place. -->
      {#if slow}
        <p class="dim">A slow-building event: both lists apply from the start.</p>
        {@render steps(plan, 'hits')}
        {@render steps(plan, 'after')}
      {:else if hitting}
        {@render steps(plan, 'hits')}
        {@render toggle()}
        {#if showOther}{@render steps(plan, 'after')}{/if}
      {:else if aftermath}
        {@render toggle()}
        {#if showOther}{@render steps(plan, 'hits')}{/if}
        {@render steps(plan, 'after')}
      {:else}
        {@render steps(plan, 'hits')}
        {@render steps(plan, 'after')}
      {/if}
      {#if roles.length}
        <ul>{#each roles as r (r.id)}<li>{r.person}: {r.dutyLabel.toLowerCase()}{r.detail ? ` (${r.detail})` : ''}</li>{/each}</ul>
      {:else}<p class="dim">No roles set. <button type="button" class="link" onclick={() => go('plans')}>Set them in Emergency Plans</button></p>{/if}
    {/if}
  </section>
{/snippet}

<style>
  .terminal {
    font-family: Consolas, 'Cascadia Mono', 'Courier New', monospace;
    background: var(--bg);
    color: var(--text);
    min-height: 0;
    padding: 0 0 2rem;
    max-width: 70rem;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
    align-items: baseline;
    border-bottom: 2px solid var(--accent);
    padding-bottom: 0.5rem;
    margin-bottom: 1rem;
  }
  h1 {
    font-family: inherit;
    font-size: 1.4rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
    margin: 0;
  }
  h2 {
    font-family: inherit;
    font-size: 1.05rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--accent);
    margin: 0 0 0.4rem;
  }
  .status {
    margin: 0;
    font-weight: 700;
  }
  .block {
    border: 1px solid var(--border);
    padding: 0.6rem 0.9rem;
    margin-bottom: 0.9rem;
  }
  .block p,
  .block ul,
  .block ol {
    margin: 0.25rem 0;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 0.75rem;
    align-items: center;
    margin: 0.35rem 0;
  }
  .line input {
    min-width: 20rem;
  }
  button,
  select,
  input {
    font-family: inherit;
  }
  table {
    border-collapse: collapse;
    margin: 0.3rem 0;
  }
  th,
  td {
    text-align: left;
    padding: 0.15rem 1.2rem 0.15rem 0;
  }
  .num {
    text-align: right;
  }
  tr.on td:last-child {
    color: var(--accent);
    font-weight: 700;
  }
  .crit {
    color: var(--danger);
    font-weight: 700;
  }
  .calls {
    list-style: none;
    padding: 0;
  }
  .calls li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
    min-height: 2rem;
  }
  .calls .check {
    display: inline-flex;
    gap: 0.5rem;
    align-items: center;
  }
  .dim {
    color: var(--text-muted);
  }
  .err {
    color: var(--danger);
  }
  .okmsg {
    color: var(--ok);
  }
  .hits {
    border: 2px solid var(--danger);
  }
  h3 {
    font-family: inherit;
    font-size: 1rem;
    margin: 0.5rem 0 0.2rem;
  }
  .suggest {
    border: 2px solid var(--accent);
    padding: 0.4rem 0.7rem;
    margin: 0.4rem 0;
  }
  .respond {
    list-style: none;
    padding: 0;
  }
  .respond li {
    margin: 0.3rem 0;
  }
  .respond button {
    min-width: 11rem;
    text-align: left;
  }
  .checklist {
    list-style: decimal;
  }
  .checklist label {
    display: flex;
    gap: 0.5rem;
    align-items: baseline;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
  }
</style>
