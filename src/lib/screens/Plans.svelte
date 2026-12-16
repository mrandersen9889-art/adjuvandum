<!--
  Emergency Plans (spec, "Emergency Plans"). One plan per event, linked to the
  Hunker-Down Test scenarios it answers, starting from Ready.gov's steps:
    1. plans by event (shelter spot, exits, meeting points, destination, routes, steps)
    2. roles per person (children, go-bags, medicine, documents ...)
    3. the communications plan (radio, check-in times, out-of-town contact, calling order)
    4. child pickup (school and daycare, who may pick up)
    5. utility shutoffs (where, the tool, linked to inventory)
    6. a one-page plan to print for the fridge
  plus drills and practice stressors, with the drill log and after-action review.
  Emergency mode (Ctrl+E) is one keystroke away.
-->
<script lang="ts">
  import {
    api, errorText, stamp, today,
    type Comms, type Contact, type Drill, type DrillInput, type Duty, type LocationRow, type Person, type PickupInput, type Plan, type PlanInput,
    type PlansView, type ProductRow, type RoleInput, type ShutoffInput, type TestScenario, type Utility,
    type GoesTo, type Route, type RouteInput, type Successor, type HouseOrder, type Cynefin,
  } from '../api';
  import { go, openDuty, openReport } from '../stores/nav.svelte';
  import { announce } from '../stores/announce.svelte';

  import { printHtml } from '../print';
  import Cue from '../components/Cue.svelte';
  import CynefinField from '../components/CynefinField.svelte';
  import TriggersCard from '../components/TriggersCard.svelte';

  let v = $state<PlansView | null>(null);
  let household = $state<Person[]>([]);
  let contacts = $state<Contact[]>([]);
  let scenarios = $state<TestScenario[]>([]);
  let locations = $state<LocationRow[]>([]);
  let products = $state<ProductRow[]>([]);
  let loadError = $state('');
  let msg = $state('');
  let msgErr = $state(false);

  async function load() {
    try {
      [v, household, contacts, scenarios, locations, products] = await Promise.all([
        api.emergencyPlans(), api.household(), api.contacts(), api.testRunScenarios(), api.locations(), api.products(null, null),
      ]);
      comms = structuredClone($state.snapshot(v.comms.plan));
      const [r, s, k, ho] = await Promise.all([api.routes(), api.succession(), api.calling(), api.householdOrder()]);
      house = ho;
      houseIds = ho.people.map((p) => p.id);
      routes = r;
      succession = s.map((x) => x.id);
      savedSuccession = s;
      tiered = k.on;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  /** Everyone who can hold a role or be called: the household, then other contacts. */
  const everyone = $derived([
    ...household.map((p) => ({ id: p.id, name: p.name })),
    ...contacts.filter((c) => !household.some((h) => h.id === c.id)).map((c) => ({ id: c.id, name: `${c.name} (${c.circle})` })),
  ]);
  const nameOf = (id: string) => everyone.find((p) => p.id === id)?.name ?? '';
  const scenarioName = (id: string) => scenarios.find((s) => s.id === id)?.name ?? id;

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

  // ----------------------------------------------------------- plans
  const FIELDS: Record<string, (keyof PlanInput)[]> = {
    tornado: ['shelterSpot'],
    fire: ['exits', 'meetNear'],
    evacuation: ['meetNear', 'meetFar', 'destination', 'routes'],
    shelter_in_place: ['shelterSpot'],
  };
  const ALL_FIELDS: (keyof PlanInput)[] = ['shelterSpot', 'exits', 'meetNear', 'meetFar', 'destination', 'routes'];
  const LABEL: Partial<Record<keyof PlanInput, [string, string]>> = {
    shelterSpot: ['Shelter spot', 'The safest place in the home: a basement, or a small interior room with no windows on the lowest floor.'],
    exits: ['Ways out', 'Two ways out of each room, room by room.'],
    meetNear: ['Outside meeting spot', 'Near the home, such as the mailbox or a neighbor’s tree.'],
    meetFar: ['Meeting point outside the neighborhood', 'Where to meet if you can’t get home.'],
    destination: ['Out-of-region destination', 'Where you go if you must leave the area: a relative or friend, in a different direction from the danger.'],
    routes: ['Routes', 'How to get to the meeting points and destination, with a second route.'],
  };
  const fieldsFor = (event: string) => FIELDS[event] ?? ALL_FIELDS;

  let editing = $state<string | null>(null); // plan id, or 'new'
  let pf = $state<PlanInput & { stepsText: string; afterText: string }>({ event: '', title: '', scenarios: [], shelterSpot: null, exits: null, meetNear: null, meetFar: null, destination: null, routes: null, steps: [], afterSteps: [], notes: null, stepsText: '', afterText: '' });
  function editPlan(p: Plan | null) {
    const base: PlanInput = p ?? { event: '', title: '', scenarios: [], shelterSpot: null, exits: null, meetNear: null, meetFar: null, destination: null, routes: null, steps: [], afterSteps: [], notes: null };
    pf = { ...structuredClone($state.snapshot(base)), stepsText: base.steps.join('\n'), afterText: (base.afterSteps ?? []).join('\n') };
    editing = p?.id ?? 'new';
    queueMicrotask(() => document.getElementById('pf-title')?.focus());
  }
  async function savePlan(e: Event) {
    e.preventDefault();
    const { stepsText, afterText, ...rest } = $state.snapshot(pf);
    const ok = await act(
      () => api.savePlan(editing === 'new' ? null : editing, { ...rest, steps: stepsText.split('\n'), afterSteps: afterText.split('\n') }),
      `Saved the ${pf.title || 'new'} plan.`,
    );
    if (ok) editing = null;
  }
  async function removePlan(p: Plan) {
    if (!confirm(`Remove the ${p.title} plan? Its roles go with it.`)) return;
    await act(() => api.deletePlan(p.id), `Removed the ${p.title} plan.`);
  }

  // ----------------------------------------------------------- roles
  let rf = $state<RoleInput>({ planId: null, personId: '', duty: 'children', detail: null, lead: true });
  async function addRole(e: Event) {
    e.preventDefault();
    if (await act(() => api.savePlanRole(null, rf), `Added: ${nameOf(rf.personId)}, ${v?.duties.find((d) => d[0] === rf.duty)?.[1] ?? ''}.`)) rf = { planId: null, personId: '', duty: 'children', detail: null, lead: true };
  }

  // ----------------------------------------------------------- the household's own calling order
  let house = $state<HouseOrder>({ people: [], custom: false });
  let houseIds = $state<string[]>([]);
  const houseName = (id: string) => house.people.find((p) => p.id === id)?.name ?? '';
  function moveHouse(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= houseIds.length) return;
    [houseIds[i], houseIds[j]] = [houseIds[j], houseIds[i]];
    announce(`${houseName(houseIds[j])} is now number ${j + 1}.`);
  }
  async function saveHouse(reset = false) {
    try {
      house = await api.saveHouseholdOrder(reset ? [] : $state.snapshot(houseIds));
      houseIds = house.people.map((p) => p.id);
      say(reset ? 'The household calling order is back to the default.' : 'Saved the household calling order.');
    } catch (e) {
      say(errorText(e), true);
    }
  }
  // Who each minor (or anyone who needs care) stays with: one or both adults (user decision 2026-11-24).
  const carers = (id: string) => house.people.filter((p) => p.id !== id && !p.needsCare && !p.staysWith && p.age !== null && p.age >= 14);
  async function setStays(id: string, adult: string, on: boolean) {
    const hp = house.people.find((p) => p.id === id);
    if (!hp) return;
    const now = new Set(hp.staysWithIds);
    if (on) now.add(adult);
    else now.delete(adult);
    try {
      house = await api.setStaysWith(id, [...now]);
      const n = house.people.find((p) => p.id === id);
      say(`${hp.name} stays with ${n?.staysWith ?? 'no one chosen'}.`);
    } catch (e) {
      say(errorText(e), true);
    }
  }
  async function resetStays(id: string) {
    try {
      house = await api.setStaysWith(id, []);
      say(`${houseName(id)}: back to the default.`);
    } catch (e) {
      say(errorText(e), true);
    }
  }
  /** Outside the household: the calling order and out-of-town contact are for them. */
  const outside = $derived(everyone.filter((p) => !household.some((h) => h.id === p.id)));

  // ----------------------------------------------------------- comms
  let comms = $state<Comms>({ radioChannels: null, checkinTimes: null, outOfTownId: null, outOfTownNote: null, callingOrder: [], notes: null });
  let addCall = $state('');
  function moveCall(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= comms.callingOrder.length) return;
    [comms.callingOrder[i], comms.callingOrder[j]] = [comms.callingOrder[j], comms.callingOrder[i]];
    announce(`${nameOf(comms.callingOrder[j])} is now number ${j + 1}.`);
  }
  async function saveComms(e: Event) {
    e.preventDefault();
    await act(() => api.saveComms($state.snapshot(comms)), 'Saved the communications plan.');
  }

  // ----------------------------------------------------------- tiered calling
  let tiered = $state(true);
  async function setTiered(on: boolean) {
    await act(() => api.setTieredCalling(on), on ? 'Tiered calling is on.' : 'Tiered calling is off.');
  }

  // ----------------------------------------------------------- succession
  let succession = $state<string[]>([]);
  let savedSuccession = $state<Successor[]>([]);
  let addSucc = $state('');
  function moveSucc(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= succession.length) return;
    [succession[i], succession[j]] = [succession[j], succession[i]];
    announce(`${nameOf(succession[j])} is now number ${j + 1}.`);
  }
  async function saveSuccession() {
    await act(() => api.saveSuccession($state.snapshot(succession)), 'Saved the succession order.');
  }

  // ----------------------------------------------------------- routes
  const GOES: [GoesTo, string][] = [
    ['meet_near', 'Meeting spot near home'], ['meet_far', 'Meeting point outside the neighborhood'], ['destination', 'Out-of-region destination'],
    ['hospital', 'Hospital or clinic'], ['shelter', 'Public shelter'], ['other', 'Somewhere else'],
  ];
  const MODES: [RouteInput['mode'], string][] = [['either', 'On foot or by vehicle'], ['foot', 'On foot'], ['vehicle', 'By vehicle']];
  let routes = $state<Route[]>([]);
  const blankRoute = (): RouteInput => ({ planId: null, name: '', goesTo: 'meet_far', toText: null, via: null, mode: 'either', miles: null, notes: null });
  let rtf = $state<RouteInput>(blankRoute());
  async function addRoute(e: Event) {
    e.preventDefault();
    const miles = rtf.miles == null || String(rtf.miles) === '' ? null : Number(rtf.miles);
    if (await act(() => api.saveRoute(null, { ...$state.snapshot(rtf), miles }), `Added the route ${rtf.name}.`)) rtf = blankRoute();
  }
  /** Places with only one route: a second one is the backup. */
  const singleRoute = $derived(GOES.filter(([k]) => routes.filter((r) => r.goesTo === k).length === 1).map(([, l]) => l));

  // ----------------------------------------------------------- pickup
  let kf = $state<PickupInput>({ childId: '', place: '', arrangement: null, authorized: [], notes: null });
  async function addPickup(e: Event) {
    e.preventDefault();
    if (await act(() => api.savePickup(null, $state.snapshot(kf)), `Added pickup at ${kf.place}.`)) kf = { childId: '', place: '', arrangement: null, authorized: [], notes: null };
  }

  // ----------------------------------------------------------- shutoffs
  const UTILITIES: [Utility, string][] = [['electric', 'Electric'], ['gas', 'Gas'], ['water', 'Water'], ['propane', 'Propane'], ['other', 'Other']];
  const blankShutoff = (): ShutoffInput => ({ utility: 'gas', name: '', locationId: null, whereText: null, toolProductId: null, toolText: null, steps: null, notes: null });
  let sf = $state<ShutoffInput>(blankShutoff());
  async function addShutoff(e: Event) {
    e.preventDefault();
    if (await act(() => api.saveShutoff(null, $state.snapshot(sf)), 'Added the shutoff.')) sf = blankShutoff();
  }
  const productLabel = (p: ProductRow) => `${p.brand ? `${p.brand} ` : ''}${p.name}`;

  // ----------------------------------------------------------- drills
  const blankDrill = (): DrillInput => ({ planId: null, kind: 'drill', name: '', everyDays: 182, nextDue: today(), notes: null });
  let df = $state<DrillInput | null>(null);
  async function addDrill(e: Event) {
    e.preventDefault();
    if (df && (await act(() => api.saveDrill(null, $state.snapshot(df!)), `Scheduled ${df.name}.`))) df = null;
  }
  let logging = $state<string | null>(null);
  let lf = $state({ minutes: null as number | null, wentWrong: '', why: '', whatChanges: '', cynefin: null as Cynefin | null });
  function startLog(d: Drill) {
    logging = d.id;
    lf = { minutes: null, wentWrong: '', why: '', whatChanges: '', cynefin: null };
    queueMicrotask(() => document.getElementById('lf-min')?.focus());
  }
  async function logDrill(e: Event, d: Drill) {
    e.preventDefault();
    const ok = await act(
      () => api.logDrill({ drillId: d.id, minutes: lf.minutes, wentWrong: lf.wentWrong || null, why: lf.why || null, whatChanges: lf.whatChanges || null, cynefin: lf.cynefin }),
      `Logged ${d.name}. The next one is due in ${d.everyDays} days.`,
    );
    if (ok) logging = null;
  }

  // ----------------------------------------------------------- one-page plan
  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  function onePage(): string {
    if (!v) return '';
    const line = (k: string, val: string | null) => (val ? `<p><b>${esc(k)}:</b> ${esc(val)}</p>` : '');
    const plans = v.plans
      .map((p) => {
        const roles = v!.roles.filter((r) => r.planId === null || r.planId === p.id).map((r) => `${r.person}: ${r.dutyLabel.toLowerCase()}${r.lead === false ? ' (backup)' : ''}`);
        const open = v!.undesignated.filter((u) => u.plans.includes(p.title)).map((u) => u.dutyLabel.toLowerCase());
        return `<section><h2>${esc(p.title)}</h2>${fieldsFor(p.event).map((f) => line(LABEL[f]![0], p[f] as string | null)).join('')}
          <p><b>When it hits:</b></p><ol>${p.steps.map((s) => `<li>${esc(s)}</li>`).join('')}</ol>
          ${p.afterSteps.length ? `<p><b>Afterward:</b></p><ol>${p.afterSteps.map((s) => `<li>${esc(s)}</li>`).join('')}</ol>` : ''}${roles.length ? `<p><b>Who does what:</b> ${esc(roles.join('; '))}</p>` : ''}${open.length ? `<p><b>Not yet designated:</b> ${esc(open.join('; '))}</p>` : ''}</section>`;
      })
      .join('');
    const c = v.comms;
    const calls = c.callingOrder.map((x) => `${x.name}${x.phone ? ` ${x.phone}` : ''}${x.radio ? ` (radio ${x.radio})` : ''}`);
    const shut = v.shutoffs.map((s) => `${s.name}: ${[s.location, s.whereText].filter(Boolean).join(', ')}${s.tool || s.toolText ? `; tool: ${s.tool ?? s.toolText}` : ''}`);
    const pick = v.pickups.map((k) => `${k.child} at ${k.place}${k.authorizedNames.length ? `; may pick up: ${k.authorizedNames.join(', ')}` : ''}`);
    const list = (xs: string[]) => (xs.length ? `<ul>${xs.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : '<p>Not set.</p>');
    return `<!doctype html><html><head><meta charset="utf-8"><title>Emergency plan</title>
      <style>@page{margin:1.2cm}body{font-family:'Atkinson Hyperlegible',Arial,sans-serif;color:#000;background:#fff;font-size:9.5pt;line-height:1.3;columns:2;column-gap:1.2cm}
      h1{column-span:all;font-size:15pt;margin:0 0 .4rem;border-bottom:2px solid #000}h2{font-size:11pt;margin:.5rem 0 .2rem;border-bottom:1px solid #000}
      section{break-inside:avoid}p,ol,ul{margin:.15rem 0}ol,ul{padding-left:1.1rem}</style></head><body>
      <h1>Emergency plan · printed ${esc(today())}</h1>
      <section><h2>Call and check in</h2>
      ${line('Out-of-town contact', c.outOfTown ? `${c.outOfTown.name}${c.outOfTown.phone ? `, ${c.outOfTown.phone}` : ''}${c.outOfTown.radio ? `, radio ${c.outOfTown.radio}` : ''}` : null)}
      ${line('Radio channels', c.plan.radioChannels)}${line('Check-in times', c.plan.checkinTimes)}
      <p><b>Household, in order:</b></p>${list(house.people.map((h) => `${h.name}${h.staysWith ? ` (stays with ${h.staysWith})` : ''}`))}
      <p><b>Then outside the household:</b></p>${list(calls)}</section>
      ${plans}
      <section><h2>Utility shutoffs</h2>${list(shut)}</section>
      <section><h2>Child pickup</h2>${list(pick)}</section>
      <p>Steps from Ready.gov. Water is never rationed.</p></body></html>`;
  }
  async function print() {
    try {
      await printHtml(onePage());
    } catch (e) {
      say(errorText(e), true);
    }
  }
</script>

<h1 id="screen-title" tabindex="-1">Emergency Plans</h1>
<p class="hint">One plan for each kind of event, with who does what, how you reach each other, and the drills that keep it fresh. Each plan is linked to the Hunker-Down Test scenarios it answers.</p>
<div class="row">
  <button type="button" onclick={print} disabled={!v}>Print the one-page plan</button>
</div>
{#if msg}<p class={msgErr ? 'error' : 'ok'} role={msgErr ? 'alert' : 'status'}>{msg}</p>{/if}

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if v}
  <!-- ------------------------------------------------------------ plans -->
  <section class="card" aria-labelledby="pl-h">
    <h2 id="pl-h">Plans by event</h2>
    <ul class="items">
      {#each v.plans as p (p.id)}
        {@const mine = v.roles.filter((r) => !r.planId || r.planId === p.id)}
        {@const missing = v.undesignated.filter((u) => u.plans.includes(p.title))}
        <li>
          <h3>{p.title}</h3>
          <p class="hint">Answers: {p.scenarios.length ? p.scenarios.map(scenarioName).join(', ') : 'no Hunker-Down Test scenario'}</p>
          <p class="hint">Protect the fuel for leaving: <strong>{p.protect.on ? 'on' : 'off'}</strong> ({p.protect.why}).</p>
          <!-- Plans that leave home link to what goes (flowchart gap, 2026-12-15): those with ways out or a destination. -->
          {#if fieldsFor(p.event).some((f) => f === 'exits' || f === 'destination')}
            <p class="hint">Leaving: check <button type="button" class="linkish" onclick={() => go('kits')}>Kits ›</button> and <button type="button" class="linkish" onclick={() => go('bugout')}>Bug out ›</button></p>
          {/if}
          <dl class="facts">
            {#each fieldsFor(p.event) as f (f)}
              <dt>{LABEL[f]?.[0]}</dt>
              <dd>{#if p[f]}{p[f]}{:else}<Cue status="low" label="NOT SET" />{/if}</dd>
            {/each}
          </dl>
          <div class="phases">
            <div>
              <h4>When it hits</h4>
              {#if p.steps.length}<ol class="steps">{#each p.steps as s, i (i)}<li>{s}</li>{/each}</ol>{:else}<p><Cue status="low" label="NOT SET" /></p>{/if}
            </div>
            <div>
              <h4>Afterward</h4>
              {#if p.afterSteps.length}<ol class="steps">{#each p.afterSteps as s, i (i)}<li>{s}</li>{/each}</ol>{:else}<p><Cue status="low" label="NOT SET" /></p>{/if}
            </div>
          </div>
          <h4>Who does what</h4>
          {#if mine.length}<p>{mine.map((r) => `${r.person}: ${r.dutyLabel}${r.lead === false ? ' (backup)' : ''}`).join('; ')}</p>{:else}<p><Cue status="low" label="NOT SET" /></p>{/if}
          {#if missing.length}
            <p class="hint">Not yet designated:</p>
            <ul class="open-duties">
              {#each missing as u (u.duty)}<li>{u.dutyLabel} <button type="button" class="linkish" onclick={() => openDuty(u.duty)} aria-label={`Choose someone: ${u.dutyLabel}`}>Choose someone ›</button></li>{/each}
            </ul>
          {/if}
          <p><a href="#ro-h" class="linkish" onclick={(e) => { e.preventDefault(); const h = document.getElementById('ro-h'); h?.scrollIntoView({ block: 'start' }); h?.setAttribute('tabindex', '-1'); h?.focus(); }}>Who does what, for every plan</a></p>
          <div class="row">
            <button type="button" onclick={() => editPlan(p)} aria-label={`Edit the ${p.title} plan`}>Edit</button>
            <button type="button" onclick={() => removePlan(p)} aria-label={`Remove the ${p.title} plan`}>Remove</button>
          </div>
          {#if editing === p.id}{@render planForm()}{/if}
        </li>
      {/each}
    </ul>
    {#if editing === 'new'}{@render planForm()}{:else}<button type="button" onclick={() => editPlan(null)}>Add a plan</button>{/if}
  </section>

  <!-- ------------------------------------------------------------ triggers: when to act comes before who does what (author, 2026-12-03) -->
  <TriggersCard plans={v.plans} />

  <!-- ------------------------------------------------------------ roles -->
  <section class="card" aria-labelledby="ro-h">
    <h2 id="ro-h">Who does what</h2>
    {#if v.roles.length}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Roles</caption>
        <thead><tr><th scope="col">Person</th><th scope="col">Duty</th><th scope="col">Lead or backup</th><th scope="col">Plan</th><th scope="col">Detail</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
        <tbody>
          {#each v.roles as r (r.id)}
            <tr>
              <td>{r.person}</td><td>{r.dutyLabel}</td><td>{r.lead === false ? 'Backup' : 'Lead'}</td><td>{r.planId ? (v.plans.find((p) => p.id === r.planId)?.title ?? '') : 'Every plan'}</td><td>{r.detail ?? ''}</td>
              <td><button type="button" onclick={() => act(() => api.deletePlanRole(r.id), `Removed ${r.person}’s role.`)} aria-label={`Remove ${r.person}: ${r.dutyLabel}`}>Remove</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {:else}<p class="hint">No roles yet: who gets the children, the go-bags, the medicine and the documents?</p>{/if}
    <p class="hint">Each duty needs one lead and at least one backup; vital duties (the children, medicine and first aid, communications) want two backups. Two leads for the same duty is "too many chiefs": in a crisis, nobody knows whose word goes.</p>
    <form class="sub" onsubmit={addRole} aria-label="Add a role">
      <div class="grid">
        <div class="field"><label for="rf-p">Person</label>
          <select id="rf-p" bind:value={rf.personId} required><option value="" disabled>Choose…</option>{#each everyone as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div>
        <div class="field"><label for="rf-d">Duty</label>
          <select id="rf-d" bind:value={rf.duty}>{#each v.duties as [k, l] (k)}<option value={k as Duty}>{l}</option>{/each}</select></div>
        <div class="field"><label for="rf-pl">Plan</label>
          <select id="rf-pl" bind:value={rf.planId}><option value={null}>Every plan</option>{#each v.plans as p (p.id)}<option value={p.id}>{p.title}</option>{/each}</select></div>
        <div class="field"><label for="rf-l">Lead or backup</label>
          <select id="rf-l" value={rf.lead === false ? 'backup' : 'lead'} onchange={(e) => (rf.lead = e.currentTarget.value === 'lead')}><option value="lead">Lead</option><option value="backup">Backup</option></select></div>
        <div class="field"><label for="rf-x">Detail</label><input id="rf-x" type="text" bind:value={rf.detail} placeholder="For example: Felix’s comfort blanket too" /></div>
      </div>
      <button type="submit">Add the role</button>
    </form>
  </section>

  <!-- ------------------------------------------------------------ succession -->
  <section class="card" aria-labelledby="su-h">
    <h2 id="su-h">Who takes charge</h2>
    <p class="hint">The head of household first, then who coordinates if they can't: hurt, away, or out of reach. Each person on the list should know the plans. Someone outside the household, such as a grandparent nearby, may be on it.</p>
    {#if succession.length}
      <ol class="calls">
        {#each succession as id, i (id)}
          <li>
            <span>{nameOf(id)}{i === 0 ? ' (in charge)' : ''}</span>
            <button type="button" onclick={() => moveSucc(i, -1)} disabled={i === 0} aria-label={`Move ${nameOf(id)} up`}>Up</button>
            <button type="button" onclick={() => moveSucc(i, 1)} disabled={i === succession.length - 1} aria-label={`Move ${nameOf(id)} down`}>Down</button>
            <button type="button" onclick={() => succession.splice(i, 1)} aria-label={`Take ${nameOf(id)} off the order`}>Remove</button>
          </li>
        {/each}
      </ol>
    {:else}<p><Cue status="low" label="GAP" /> Nobody is named. If the head of household can't act, who does?</p>{/if}
    {#if savedSuccession.length === 1}<p class="hint">Only one person is named: add a second so the plan doesn't stop with one person.</p>{/if}
    <div class="row line">
      <div class="field"><label for="su-add">Add to the order</label>
        <select id="su-add" bind:value={addSucc}><option value="">Choose…</option>{#each everyone.filter((p) => !succession.includes(p.id)) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div>
      <button type="button" disabled={!addSucc} onclick={() => { succession.push(addSucc); addSucc = ''; }}>Add</button>
    </div>
    <button type="button" class="primary" onclick={saveSuccession}>Save the order</button>
  </section>

  <!-- ------------------------------------------------------------ comms -->
  <form class="card" onsubmit={saveComms} aria-labelledby="cm-h">
    <h2 id="cm-h">Communications plan</h2>
    <p><button type="button" class="linkish" onclick={() => openReport('calling')}>Open the Calling lists report</button> (print it for the binder or the car).</p>
    <p class="hint">Its purpose: when the family is split up and the phones are jammed, everyone already knows whom to call, in what order, on which channel, and when. The household calls each other first; then the people outside it, starting with the out-of-town contact, so there is always a link to help beyond the home.</p>
    <fieldset class="step">
      <legend>The household, in calling order</legend>
      <p class="hint">By default: the heads of household call each other first (the supreme head on top), then everyone else from oldest to youngest. Minors stay with their parents (one or both), or the nearest kin; anyone marked "Needs ongoing care" stays with their next of kin. Tick the adults each one stays with to change it. Change the order if your family works differently.</p>
      {#if houseIds.length}
        <ol class="calls">
          {#each houseIds as id, i (id)}
            {@const hp = house.people.find((p) => p.id === id)}
            <li>
              <span>{houseName(id)}{#if hp?.supreme} <span class="hint">(supreme head)</span>{:else if hp?.head} <span class="hint">(head)</span>{/if}{#if hp?.staysWith}<br /><span class="hint">Stays with {hp.staysWith}: {hp.staysReason}</span>
                  <span class="stays" role="group" aria-label={`Who ${houseName(id)} stays with`}>
                    {#each carers(id) as a (a.id)}
                      <label><input type="checkbox" checked={hp.staysWithIds.includes(a.id)} onchange={(e) => setStays(id, a.id, e.currentTarget.checked)} /> {a.name}</label>
                    {/each}
                    {#if hp.staysCustom}<button type="button" class="linkish" onclick={() => resetStays(id)}>Back to the default</button>{/if}
                  </span>{/if}</span>
              <button type="button" onclick={() => moveHouse(i, -1)} disabled={i === 0} aria-label={`Move ${houseName(id)} up the household order`}>Up</button>
              <button type="button" onclick={() => moveHouse(i, 1)} disabled={i === houseIds.length - 1} aria-label={`Move ${houseName(id)} down the household order`}>Down</button>
            </li>
          {/each}
        </ol>
        <div class="row">
          <button type="button" onclick={() => saveHouse()}>Save the household order</button>
          {#if house.custom}<button type="button" onclick={() => saveHouse(true)}>Back to the default order</button>{/if}
        </div>
      {:else}<p class="hint">Add the household on the Household screen first.</p>{/if}
    </fieldset>
    <div class="grid">
      <div class="field"><label for="cm-r">Radio channels</label><input id="cm-r" type="text" bind:value={comms.radioChannels} placeholder="For example: GMRS 20, then FRS 1" /></div>
      <div class="field"><label for="cm-t">Check-in times</label><input id="cm-t" type="text" bind:value={comms.checkinTimes} placeholder="For example: on the hour, 5 minutes, 8 a.m. to 8 p.m." /></div>
      <div class="field"><label for="cm-o">Out-of-town contact</label>
        <select id="cm-o" bind:value={comms.outOfTownId}><option value={null}>Not chosen</option>{#each outside as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
        <span class="hint">Someone outside the household who lives out of the area (a relative or trusted friend in another region), so the same disaster is unlikely to hit them. Long-distance calls often get through when local lines are jammed; everyone checks in with this person.</span></div>
      <div class="field"><label for="cm-on">Note for the out-of-town contact</label><input id="cm-on" type="text" bind:value={comms.outOfTownNote} /></div>
    </div>
    <fieldset class="step">
      <legend>Calling order: people outside the household</legend>
      <p class="hint">Who the household calls after itself: trusted extended family, close friends and neighbors who can help or pass word along. Household members are not listed here; they have their own order above.</p>
      {#if comms.callingOrder.length}
        <ol class="calls">
          {#each comms.callingOrder as id, i (id)}
            <li>
              <span>{nameOf(id)}{#if v.comms.callingOrder.find((c) => c.id === id)?.phone} · {v.comms.callingOrder.find((c) => c.id === id)?.phone}{/if}</span>
              <button type="button" onclick={() => moveCall(i, -1)} disabled={i === 0} aria-label={`Move ${nameOf(id)} up`}>Up</button>
              <button type="button" onclick={() => moveCall(i, 1)} disabled={i === comms.callingOrder.length - 1} aria-label={`Move ${nameOf(id)} down`}>Down</button>
              <button type="button" onclick={() => comms.callingOrder.splice(i, 1)} aria-label={`Take ${nameOf(id)} off the list`}>Remove</button>
            </li>
          {/each}
        </ol>
      {:else}<p class="hint">Nobody yet.</p>{/if}
      <div class="row line">
        <div class="field"><label for="cm-add">Add to the list</label>
          <select id="cm-add" bind:value={addCall}><option value="">Choose…</option>{#each outside.filter((p) => !comms.callingOrder.includes(p.id)) as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div>
        <button type="button" disabled={!addCall} onclick={() => { comms.callingOrder.push(addCall); addCall = ''; }}>Add</button>
      </div>
    </fieldset>
    <div class="field"><label for="cm-n">Notes</label><textarea id="cm-n" rows="2" bind:value={comms.notes}></textarea></div>
    <button type="submit" class="primary">Save the communications plan</button>
    <div class="field tiered">
      <label class="check"><input type="checkbox" checked={tiered} onchange={(e) => setTiered(e.currentTarget.checked)} aria-describedby="cm-tier-h" /> Call in tiers during an emergency (recommended)</label>
      <span class="hint" id="cm-tier-h">Emergency mode lists the household first, then the calling order and out-of-town contact, then the wider circles, and warns until someone outside the household has been reached. Saved right away.</span>
    </div>
  </form>

  <!-- ------------------------------------------------------------ routes -->
  <section class="card" aria-labelledby="rt-h">
    <h2 id="rt-h">Routes</h2>
    <p class="hint">Each way to a meeting point, the destination or the hospital. Two routes to each place means a closed road doesn't strand you.</p>
    {#if routes.length}
      <ul class="items">
        {#each routes as r (r.id)}
          <li>
            <strong>{r.name}</strong> → {r.goesToLabel}{r.toText ? `: ${r.toText}` : ''}
            <span class="hint">{MODES.find((m) => m[0] === r.mode)?.[1]}{r.miles != null ? ` · ${r.miles} mi` : ''}{r.planId ? ` · ${v.plans.find((p) => p.id === r.planId)?.title ?? ''}` : ''}</span>
            {#if r.via}<div class="hint">Via {r.via}</div>{/if}
            <button type="button" onclick={() => act(() => api.deleteRoute(r.id), `Removed the route ${r.name}.`)} aria-label={`Remove the route ${r.name}`}>Remove</button>
          </li>
        {/each}
      </ul>
      {#if singleRoute.length}<p class="hint">Only one route to: {singleRoute.join('; ')}. Add a second for each.</p>{/if}
    {:else}<p class="hint">No routes yet.</p>{/if}
    <form class="sub" onsubmit={addRoute} aria-label="Add a route">
      <div class="grid">
        <div class="field"><label for="rt-n">Route name</label><input id="rt-n" type="text" bind:value={rtf.name} placeholder="North on 72nd to the church" required /></div>
        <div class="field"><label for="rt-g">Goes to</label>
          <select id="rt-g" bind:value={rtf.goesTo}>{#each GOES as [k, l] (k)}<option value={k}>{l}</option>{/each}</select></div>
        <div class="field"><label for="rt-t">The place</label><input id="rt-t" type="text" bind:value={rtf.toText} placeholder="St. Mary's parking lot" /></div>
        <div class="field"><label for="rt-v">The way</label><input id="rt-v" type="text" bind:value={rtf.via} placeholder="Roads, turns, landmarks" /></div>
        <div class="field"><label for="rt-m">How</label>
          <select id="rt-m" bind:value={rtf.mode}>{#each MODES as [k, l] (k)}<option value={k}>{l}</option>{/each}</select></div>
        <div class="field"><label for="rt-mi">Miles</label><input id="rt-mi" type="number" min="0" step="0.1" bind:value={rtf.miles} /></div>
        <div class="field"><label for="rt-p">Plan</label>
          <select id="rt-p" bind:value={rtf.planId}><option value={null}>Any plan</option>{#each v.plans as p (p.id)}<option value={p.id}>{p.title}</option>{/each}</select></div>
      </div>
      <button type="submit">Add the route</button>
    </form>
  </section>

  <!-- ------------------------------------------------------------ pickup -->
  <section class="card" aria-labelledby="pk-h">
    <h2 id="pk-h">Child pickup</h2>
    {#if v.pickups.length}
      <ul class="items">
        {#each v.pickups as k (k.id)}
          <li>
            <strong>{k.child}</strong> at {k.place}
            {#if k.arrangement}<p>{k.arrangement}</p>{/if}
            <p class="hint">May pick up: {k.authorizedNames.length ? k.authorizedNames.join(', ') : 'no one listed'}</p>
            <button type="button" onclick={() => act(() => api.deletePickup(k.id), `Removed pickup at ${k.place}.`)} aria-label={`Remove pickup for ${k.child} at ${k.place}`}>Remove</button>
          </li>
        {/each}
      </ul>
    {:else}<p class="hint">No school or daycare arrangements yet.</p>{/if}
    <form class="sub" onsubmit={addPickup} aria-label="Add a pickup arrangement">
      <div class="grid">
        <div class="field"><label for="kf-c">Child</label>
          <select id="kf-c" bind:value={kf.childId} required><option value="" disabled>Choose…</option>{#each household as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select></div>
        <div class="field"><label for="kf-p">School, daycare or center</label><input id="kf-p" type="text" bind:value={kf.place} required /></div>
        <div class="field"><label for="kf-a">Arrangement</label><input id="kf-a" type="text" bind:value={kf.arrangement} placeholder="What the school does in an emergency, and what we do" /></div>
      </div>
      <fieldset class="step">
        <legend>Who may pick up</legend>
        <div class="checks">
          {#each everyone as p (p.id)}
            <label class="check"><input type="checkbox" value={p.id} bind:group={kf.authorized} /> {p.name}</label>
          {/each}
        </div>
      </fieldset>
      <button type="submit">Add the arrangement</button>
    </form>
  </section>

  <!-- ------------------------------------------------------------ shutoffs -->
  <section class="card" aria-labelledby="sh-h">
    <h2 id="sh-h">Utility shutoffs</h2>
    {#if v.shutoffs.length}
      <ul class="items">
        {#each v.shutoffs as s (s.id)}
          <li>
            <strong>{s.name}</strong>
            <p>{[s.location, s.whereText].filter(Boolean).join(': ') || 'Place not set'}</p>
            <p>Tool: {s.tool ?? s.toolText ?? 'none needed'} {#if s.toolMissing}<Cue status="out" label="NOT ON HAND" />{/if}</p>
            {#if s.steps}<p class="hint">{s.steps}</p>{/if}
            <button type="button" onclick={() => act(() => api.deleteShutoff(s.id), `Removed ${s.name}.`)} aria-label={`Remove ${s.name}`}>Remove</button>
          </li>
        {/each}
      </ul>
    {:else}<p class="hint">No shutoffs recorded yet.</p>{/if}
    <form class="sub" onsubmit={addShutoff} aria-label="Add a shutoff">
      <div class="grid">
        <div class="field"><label for="sf-u">Utility</label><select id="sf-u" bind:value={sf.utility}>{#each UTILITIES as [k, l] (k)}<option value={k}>{l}</option>{/each}</select></div>
        <div class="field"><label for="sf-n">Name</label><input id="sf-n" type="text" bind:value={sf.name} placeholder="For example: Gas meter valve" /></div>
        <div class="field"><label for="sf-l">Location</label>
          <select id="sf-l" bind:value={sf.locationId}><option value={null}>Not chosen</option>{#each locations as l (l.id)}<option value={l.id}>{l.path}</option>{/each}</select></div>
        <div class="field"><label for="sf-w">Exactly where</label><input id="sf-w" type="text" bind:value={sf.whereText} placeholder="East wall, behind the furnace" /></div>
        <div class="field"><label for="sf-t">Tool from inventory</label>
          <select id="sf-t" bind:value={sf.toolProductId}><option value={null}>None, or not in inventory</option>{#each products as p (p.id)}<option value={p.id}>{productLabel(p)}</option>{/each}</select></div>
        <div class="field"><label for="sf-tt">Tool (if not in inventory)</label><input id="sf-tt" type="text" bind:value={sf.toolText} /></div>
      </div>
      <div class="field"><label for="sf-s">Steps</label><textarea id="sf-s" rows="2" bind:value={sf.steps} placeholder="Quarter turn so the valve sits across the pipe. Only the gas company turns it back on."></textarea></div>
      <button type="submit">Add the shutoff</button>
    </form>
  </section>

  <!-- ------------------------------------------------------------ drills -->

  <section class="card" aria-labelledby="dr-h">
    <h2 id="dr-h">Drills and practice stressors</h2>
    <p class="hint">Ready.gov: “Practice your home fire escape plan twice each year.” Practice stressors (a lights-off weekend, an eat-from-storage week) are scheduled here too. Each one ends with what went wrong and what changes.</p>
    <ul class="items">
      {#each v.drills as d (d.id)}
        <li>
          <div class="head">
            <strong>{d.name}</strong>
            <span class="hint">{d.kind === 'practice' ? 'Practice stressor' : 'Drill'} · every {d.everyDays} days · next {d.nextDue}{d.plan ? ` · ${d.plan} plan` : ''}</span>
            {#if d.overdue}<Cue status="out" label="OVERDUE" />{/if}
          </div>
          {#if d.logs.length}
            <div class="table-scroll"><table class="data">
              <caption class="sr-only">Log of {d.name}</caption>
              <thead><tr><th scope="col">When</th><th scope="col" class="num">Minutes</th><th scope="col">What went wrong</th><th scope="col">Why</th><th scope="col">What changes</th></tr></thead>
              <tbody>
                {#each d.logs as l (l.id)}
                  <tr><td>{stamp(l.doneAt)}</td><td class="num">{l.minutes ?? ''}</td><td>{l.wentWrong ?? ''}</td><td>{l.why ?? ''}</td><td>{l.whatChanges ?? ''}</td></tr>
                {/each}
              </tbody>
            </table></div>
          {/if}
          <div class="row">
            <button type="button" class:primary={d.overdue} onclick={() => startLog(d)} aria-label={`Log ${d.name} as practiced`}>Log as practiced</button>
            <button type="button" onclick={() => act(() => api.deleteDrill(d.id), `Removed ${d.name}.`)} aria-label={`Remove ${d.name}`}>Remove</button>
          </div>
          {#if logging === d.id}
            <form class="sub" onsubmit={(e) => logDrill(e, d)} aria-label={`Log ${d.name}`}>
              <p class="hint">Logged now, {stamp(new Date().toISOString())}.</p>
              <div class="grid">
                <div class="field"><label for="lf-min">Time taken (minutes)</label><input id="lf-min" type="number" min="0" step="any" bind:value={lf.minutes} /></div>
                <div class="field"><label for="lf-w">What went wrong</label><input id="lf-w" type="text" bind:value={lf.wentWrong} /></div>
                <div class="field"><label for="lf-y">Why</label><input id="lf-y" type="text" bind:value={lf.why} /></div>
                <div class="field"><label for="lf-c">What changes</label><input id="lf-c" type="text" bind:value={lf.whatChanges} /></div>
              </div>
              <CynefinField id={`lf-kind-${d.id}`} bind:value={lf.cynefin} />
              <div class="row"><button type="submit" class="primary">Save the log</button><button type="button" onclick={() => (logging = null)}>Cancel</button></div>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
    {#if df}
      <form class="sub" onsubmit={addDrill} aria-label="Schedule a drill">
        <div class="grid">
          <div class="field"><label for="df-n">Name</label><input id="df-n" type="text" bind:value={df.name} required placeholder="For example: Lights-off weekend" /></div>
          <div class="field"><label for="df-k">Kind</label><select id="df-k" bind:value={df.kind}><option value="drill">Drill</option><option value="practice">Practice stressor</option></select></div>
          <div class="field"><label for="df-p">Plan</label><select id="df-p" bind:value={df.planId}><option value={null}>None</option>{#each v.plans as p (p.id)}<option value={p.id}>{p.title}</option>{/each}</select></div>
          <div class="field"><label for="df-e">Every (days)</label><input id="df-e" type="number" min="1" step="1" bind:value={df.everyDays} /></div>
          <div class="field"><label for="df-d">Next due</label><input id="df-d" type="date" bind:value={df.nextDue} /></div>
        </div>
        <div class="row"><button type="submit" class="primary">Schedule it</button><button type="button" onclick={() => (df = null)}>Cancel</button></div>
      </form>
    {:else}
      <button type="button" onclick={() => { df = blankDrill(); queueMicrotask(() => document.getElementById('df-n')?.focus()); }}>Schedule a drill or practice stressor</button>
    {/if}
  </section>

  <section class="card" aria-labelledby="src-h">
    <h2 id="src-h">Sources</h2>
    <ol class="sources">{#each v.sources as s (s.n)}<li>{s.title}. {s.url}</li>{/each}</ol>
  </section>
{/if}

{#snippet planForm()}
  <form class="sub" onsubmit={savePlan} aria-label={editing === 'new' ? 'New plan' : `Edit the ${pf.title} plan`}>
    <div class="grid">
      <div class="field"><label for="pf-title">Plan name</label><input id="pf-title" type="text" bind:value={pf.title} required /></div>
    </div>
    {#each fieldsFor(pf.event) as f (f)}
      <div class="field">
        <label for={`pf-${f}`}>{LABEL[f]?.[0]}</label>
        <input id={`pf-${f}`} type="text" bind:value={pf[f] as string | null} aria-describedby={`pf-${f}-h`} />
        <span class="hint" id={`pf-${f}-h`}>{LABEL[f]?.[1]}</span>
      </div>
    {/each}
    <div class="field">
      <label for="pf-steps">When it hits: steps, one per line</label>
      <textarea id="pf-steps" rows="6" bind:value={pf.stepsText} aria-describedby="pf-steps-h"></textarea>
      <span class="hint" id="pf-steps-h">The minutes or hours of the event itself: take shelter, get out, seal the room.</span>
    </div>
    <div class="field">
      <label for="pf-after">Afterward: steps, one per line</label>
      <textarea id="pf-after" rows="6" bind:value={pf.afterText} aria-describedby="pf-after-h"></textarea>
      <span class="hint" id="pf-after-h">The aftermath, when the Hunker-Down Test’s days are counted: injuries, utilities, damage, recovery.</span>
    </div>
    <fieldset class="step">
      <legend>Hunker-Down Test scenarios this plan answers</legend>
      <div class="checks">
        {#each scenarios as s (s.id)}<label class="check"><input type="checkbox" value={s.id} bind:group={pf.scenarios} /> {s.name}</label>{/each}
      </div>
    </fieldset>
    <fieldset class="step">
      <legend>Protect the fuel for leaving</legend>
      <div class="checks" role="radiogroup" aria-describedby="pf-protect-h">
        <label class="check"><input type="radio" name="pf-protect" checked={pf.protectLeaving == null} onchange={() => (pf.protectLeaving = null)} /> As usual</label>
        <label class="check"><input type="radio" name="pf-protect" checked={pf.protectLeaving === true} onchange={() => (pf.protectLeaving = true)} /> On</label>
        <label class="check"><input type="radio" name="pf-protect" checked={pf.protectLeaving === false} onchange={() => (pf.protectLeaving = false)} /> Off</label>
      </div>
      <span class="hint" id="pf-protect-h">
        On: the fuel each vehicle keeps for leaving (set in Kits) is held back first, then the generator; small engines go without first. Off: in a minor event the
        generator comes first, then the vehicles. As usual: on for leaving home and for anything likely to last more than 3 days, off for a short hunker-down.
      </span>
    </fieldset>
    <div class="field"><label for="pf-notes">Notes</label><input id="pf-notes" type="text" bind:value={pf.notes} /></div>
    <div class="row"><button type="submit" class="primary">Save the plan</button><button type="button" onclick={() => (editing = null)}>Cancel</button></div>
  </form>
{/snippet}

<style>
  .stays {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1rem;
    align-items: center;
  }
  .items {
    list-style: none;
    padding: 0;
  }
  .items > li {
    padding: 0.6rem 0;
    border-bottom: 1px solid var(--divider);
  }
  .items h3 {
    margin: 0 0 0.2rem;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: baseline;
  }
  .facts {
    display: grid;
    grid-template-columns: fit-content(40%) minmax(0, 1fr);
    gap: 0.2rem 1rem;
    margin: 0.4rem 0;
  }
  .facts dt {
    font-weight: 700;
  }
  .facts dd {
    margin: 0;
  }
  .steps {
    margin: 0.3rem 0 0.5rem;
  }
  .phases {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(18rem, 100%), 1fr));
    gap: 0 1.5rem;
  }
  .phases h4 {
    margin: 0.4rem 0 0;
  }
  .tiered {
    margin-top: 1rem;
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
  .checks {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  .calls li {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    flex-wrap: wrap;
    margin-bottom: 0.25rem;
  }
  .calls li span {
    min-width: min(14rem, 100%);
  }
  .line {
    align-items: flex-end;
  }
  textarea {
    width: 100%;
    max-width: 40rem;
  }
  .ok {
    color: var(--ok);
  }
  .sources {
    font-size: 0.9rem;
  }
</style>
