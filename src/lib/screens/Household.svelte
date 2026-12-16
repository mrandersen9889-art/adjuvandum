<!--
  Household: a profile for each member, entered in U.S. units (feet, inches,
  pounds), and each person's daily needs: energy (NASEM 2023, with its likely
  range), protein, carbohydrate and fat, and vitamins and minerals (DRI).
-->
<script lang="ts">
  import { api, errorText, today, type LeftItem, type Memorial, type MemberKind, type Needs, type Person, type PersonInput, type Relation, type RelationRole } from '../api';
  import TakeOver from '../components/TakeOver.svelte';
  import { fmt } from '../entry';
  import { announce } from '../stores/announce.svelte';
  import { go, pending } from '../stores/nav.svelte';
  import TagInput from '../components/TagInput.svelte';
  import SkillsLink from '../components/SkillsLink.svelte';
  import CareerWork from '../components/CareerWork.svelte';
  import WhatTheyBring from '../components/WhatTheyBring.svelte';
  import RiskWeigh from '../components/RiskWeigh.svelte';
  import UndesignatedRoles from '../components/UndesignatedRoles.svelte';
  import { splitTags } from '../tags';

  let people = $state<Person[]>([]);
  /** The people have been read once: the risk card waits for it, so it is placed once (F2). */
  let peopleLoaded = $state(false);
  let relations = $state<Relation[]>([]);
  let needs = $state<Record<string, Needs>>({});
  let error = $state('');
  let editing = $state<{ id: string | null; p: PersonInput } | null>(null);
  let formErr = $state('');
  let open = $state<string | null>(null);
  let memorials = $state<Memorial[]>([]);
  // Bumped when careers or skills change, so the panels beside them read again.
  let ver = $state<Record<string, number>>({});
  const bump = (id: string) => (ver = { ...ver, [id]: (ver[id] ?? 0) + 1 });
  const editStage = $derived(stageOf(editing?.p.birthDate, editing?.p.emancipated ?? false));

  /** The life stage for a date of birth, as the backend works it out (batch A). */
  function stageOf(birth: string | null | undefined, emancipated: boolean): { key: string; label: string; age: number | null } {
    if (!birth) return { key: 'unknown', label: 'Life stage unknown (no date of birth)', age: null };
    const [y, m, d] = birth.split('-').map(Number);
    const [ty, tm, td] = today().split('-').map(Number);
    const age = ty - y - (tm < m || (tm === m && td < d) ? 1 : 0);
    if (age < 14) return { key: 'child', label: 'Child', age };
    if (age < 18) return { key: 'transitional', label: emancipated ? 'Transitional adult (emancipated or trusted as an adult)' : 'Transitional adult', age };
    if (age < 21) return { key: 'adult', label: 'Adult', age };
    if (age < 26) return { key: 'maturity', label: 'Maturity', age };
    return { key: 'unique', label: 'Unique person', age };
  }

  // ----- death records: entered under the date of birth
  let deathFor = $state<{ id: string; diedOn: string; note: string } | null>(null);
  // Missing (Phase 9, intake A2): not counted among those who decide, until found.
  let missingFor = $state<{ id: string; since: string } | null>(null);
  let missingErr = $state('');
  async function saveMissing(x: Person, since: string | null) {
    missingErr = '';
    try {
      await api.setMissing(x.id, since);
      missingFor = null;
      announce(since ? `${x.name} marked missing.` : `${x.name} found.`);
      await load();
    } catch (e) {
      missingErr = errorText(e);
    }
  }
  let deathErr = $state('');
  let handOver = $state<{ name: string; id: string; items: LeftItem[] } | null>(null);
  async function saveDeath(x: Person) {
    if (!deathFor) return;
    deathErr = '';
    try {
      const items = await api.recordDeath(x.id, deathFor.diedOn, deathFor.note.trim() || null);
      deathFor = null;
      handOver = { name: x.name, id: x.id, items };
      announce(`Death recorded for ${x.name}. ${items.length ? 'Choose who takes up what they left.' : ''}`);
      await load();
      queueMicrotask(() => document.getElementById('handover-h')?.focus());
    } catch (e) {
      deathErr = errorText(e);
    }
  }
  async function openHandOver(m: Memorial) {
    handOver = { name: m.name, id: m.personId, items: await api.leftOpen(m.personId) };
    queueMicrotask(() => document.getElementById('handover-h')?.focus());
  }
  let confirmUndo = $state<string | null>(null);
  async function undoDeath(m: Memorial) {
    confirmUndo = null;
    await api.undoDeath(m.personId);
    if (handOver?.id === m.personId) handOver = null;
    announce(`The death record for ${m.name} was removed; ${m.name} is listed again.`);
    await load();
  }

  async function load() {
    try {
      [people, relations, memorials] = await Promise.all([api.household(), api.householdRelations(), api.memorials()]);
      peopleLoaded = true;
      const all = await Promise.all(people.map((p) => api.personNeeds(p.id)));
      needs = Object.fromEntries(people.map((p, i) => [p.id, all[i]]));
      // Arriving from the Social Map: open that person's profile.
      const want = pending.person && people.find((p) => p.id === pending.person);
      if (want) {
        pending.person = null;
        startEdit(want);
      }
    } catch (e) {
      error = errorText(e);
    }
  }
  load();

  const ACTIVITY: [string, string][] = [
    ['inactive', 'Inactive: daily living only'],
    ['low_active', 'Low active: some walking and light activity'],
    ['active', 'Active: regular activity or active work'],
    ['very_active', 'Very active: hard daily exertion'],
  ];

  // ----- relationships: one per pair, entered from either person
  const ROLE_CHOICES: [RelationRole, string][] = [
    ['husband', 'Husband'], ['wife', 'Wife'], ['spouse', 'Spouse'], ['father', 'Father'], ['mother', 'Mother'], ['parent', 'Parent'],
    ['son', 'Son'], ['daughter', 'Daughter'], ['child', 'Child'], ['grandparent', 'Grandparent'], ['grandchild', 'Grandchild'],
    ['sibling', 'Sibling'], ['sibling_in_law', 'Sibling-in-law'], ['other_relative', 'Other relative'],
    ['household_member', 'Household member (renter, boarder, caregiver, visitor)'], ['hosts', 'Host (takes in a household member)'],
  ];
  const KINDS: [MemberKind, string][] = [['renter', 'Renter'], ['boarder', 'Boarder'], ['caregiver', 'Caregiver'], ['prolonged_visitor', 'Prolonged visitor'], ['other', 'Other']];
  const PARENT_CHILD: string[] = ['father', 'mother', 'parent', 'son', 'daughter', 'child'];
  type RelDraft = { role: RelationRole | ''; memberKind: MemberKind; adopted: boolean };
  let rel = $state<Record<string, RelDraft>>({});
  function draftRelations(id: string | null) {
    rel = Object.fromEntries(
      people.filter((o) => o.id !== id).map((o) => {
        const r = relations.find((x) => x.personId === id && x.otherId === o.id);
        return [o.id, { role: r?.role ?? '', memberKind: r?.memberKind ?? 'renter', adopted: r?.adopted ?? false }];
      }),
    );
  }
  async function saveRelations(id: string) {
    // Settings first, removals last: removing a household member from one
    // family member removes them from the whole family.
    const entries = Object.entries($state.snapshot(rel)).sort((a, b) => Number(a[1].role === '') - Number(b[1].role === ''));
    for (const [other, d] of entries) {
      const cur = relations.find((x) => x.personId === id && x.otherId === other);
      const kind = d.role === 'household_member' || d.role === 'hosts' ? d.memberKind : null;
      const adopted = PARENT_CHILD.includes(d.role) && d.adopted;
      const same = cur ? cur.role === d.role && (cur.memberKind ?? null) === kind && cur.adopted === adopted : d.role === '';
      if (!same) await api.setRelation(id, other, d.role || null, kind, adopted);
    }
  }
  // Parents (walk-through F29, author, 2026-12-08): asked on each child's profile, so "stays with" names a
  // parent, not the oldest adult. A tick sets this child as Son, Daughter or Child to that adult.
  const CHILD_ROLES: string[] = ['son', 'daughter', 'child'];
  function ageOf(birth: string | null | undefined): number | null {
    if (!birth) return null;
    const b = new Date(birth + 'T00:00:00');
    const t = new Date(today() + 'T00:00:00');
    let a = t.getFullYear() - b.getFullYear();
    if (t.getMonth() < b.getMonth() || (t.getMonth() === b.getMonth() && t.getDate() < b.getDate())) a--;
    return a;
  }
  const isChild = (birth: string | null | undefined, emancipated?: boolean) => { const a = ageOf(birth); return a != null && a < 18 && !emancipated; };
  function setParent(otherId: string, on: boolean) {
    if (!editing || !rel[otherId]) return;
    const sex = editing.p.sex;
    rel[otherId].role = on ? (sex === 'male' ? 'son' : sex === 'female' ? 'daughter' : 'child') : '';
  }
  const hasParent = (id: string) => relations.some((r) => r.personId === id && CHILD_ROLES.includes(r.role));
  const kindName = (k: MemberKind | null) => KINDS.find((x) => x[0] === k)?.[1] ?? 'Household member';
  /** "Husband to Kaia · Father to Felix, Clara (adopted)" */
  function relationLine(id: string): string {
    const groups = new Map<string, string[]>();
    for (const r of relations.filter((x) => x.personId === id)) {
      const head = r.role === 'hosts' ? 'Hosts' : r.role === 'household_member' ? `${kindName(r.memberKind)} with` : `${r.label} to`;
      const name = r.other + (r.adopted ? ' (adopted)' : '') + (r.role === 'hosts' ? ` (${kindName(r.memberKind).toLowerCase()})` : '');
      groups.set(head, [...(groups.get(head) ?? []), name]);
    }
    return [...groups.entries()].map(([h, names]) => `${h} ${names.join(', ')}`).join(' · ');
  }

  function startAdd() {
    editing = { id: null, p: { name: '' } };
    draftRelations(null);
    formErr = '';
    queueMicrotask(() => document.getElementById('p-name')?.focus());
  }
  function startEdit(x: Person) {
    const { id, ageYears: _a, weightUpdatedOn: _w, tier: _t, livingSince: _l, lifeStage: _s, lifeStageLabel: _sl, supremeHead: _sh, ...p } = x;
    editing = { id, p: { ...p } };
    draftRelations(id);
    formErr = '';
    queueMicrotask(() => document.getElementById('p-name')?.focus());
  }
  // Hobbies only on the profile (audit P2, author 2026-12-11): skills, each with its level, are kept on the
  // Skills screen; the profile shows how many and links there, in yellow and bold so it is seen.
  let held = $state<{ personId: string; skill: string; level: number }[]>([]);
  async function loadSkills() {
    const mine = await api.personSkills().catch(() => []);
    held = mine.map((x) => ({ personId: x.personId, skill: x.skill, level: x.level }));
  }
  loadSkills();
  const skillCount = (id: string | null) => (id ? held.filter((h) => h.personId === id).length : 0);
  // Medicines the same way (flowchart gap, 2026-12-15): how many, and a link to that person on Medicines.
  let medOwners = $state<(string | null)[]>([]);
  api.medicines().then((m) => (medOwners = m.map((x) => x.personId))).catch(() => {});
  const medCount = (id: string | null) => (id ? medOwners.filter((p) => p === id).length : 0);
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!editing) return;
    formErr = '';
    try {
      const id = await api.savePerson(editing.id, $state.snapshot(editing.p));
      await saveRelations(editing.id ?? id);
      ver[editing.id ?? id] = (ver[editing.id ?? id] ?? 0) + 1;
      announce(`${editing.p.name} saved.`);
      editing = null;
      await load();
    } catch (err) {
      formErr = errorText(err);
    }
  }
  let confirmRemove = $state<string | null>(null);
  async function remove(x: Person) {
    confirmRemove = null;
    await api.removePerson(x.id);
    announce(`${x.name} removed.`);
    await load();
  }

  // ----- arrival and departure (the stay log)
  let stayFor = $state<{ id: string; mode: 'arrived' | 'left'; date: string } | null>(null);
  let stayErr = $state('');
  async function saveStay(x: Person) {
    if (!stayFor) return;
    stayErr = '';
    try {
      if (stayFor.mode === 'arrived') {
        await api.takeIn({ personId: x.id, arrivedOn: stayFor.date, memberKind: x.tier === 'Family' ? 'family' : (relations.find((r) => r.personId === x.id && r.role === 'household_member')?.memberKind ?? 'other') });
        announce(`Recorded: ${x.name} came to live with us on ${stayFor.date}.`);
      } else {
        const tier = await api.depart(x.id, stayFor.date);
        announce(`${x.name} left on ${stayFor.date} and is now listed under ${tier} on the Relationships screen.`);
      }
      stayFor = null;
      await load();
    } catch (e) {
      stayErr = errorText(e);
    }
  }

  const num = (v: string) => (v === '' ? null : Number(v));
  const str = (v: string) => (v === '' ? null : v);
  const kcal = (n: Needs | undefined) => (n?.energy.kcal == null ? null : Math.round(n.energy.kcal / 10) * 10);
</script>

<h1 id="screen-title" tabindex="-1">Household</h1>
<p>Each person's profile sets their daily calorie and nutrient needs, which drive every readiness score. Ages and needs update on their own as time passes. <button type="button" class="linkish" onclick={() => go('socialmap')}>Open the Social Map</button></p>

{#if error}<p class="error" role="alert">{error}</p>{/if}

{#each people as x (x.id)}
  {@const n = needs[x.id]}
  <section class="card person" data-start-folded aria-labelledby={`h-${x.id}`}>
    <div class="row top">
      <h2 id={`h-${x.id}`}>{x.name}</h2>
      <div class="facts">
        <span class="hint">
          {x.tier} tier · {x.livingSince ? `Living with us since ${x.livingSince} · ` : ''}{x.headOfHousehold ? 'Head of household · ' : ''}{x.needsCare ? 'Needs ongoing care · ' : ''}{x.ageYears !== null ? `${x.ageYears} years` : 'Age not set'}{x.heightFeet != null ? ` · ${x.heightFeet} ft ${fmt(x.heightInches ?? 0)} in` : ''}{x.weightLb != null ? ` · ${fmt(x.weightLb)} lb` : ''}
        </span>
        <!-- Calories on the line right below the tier, age, height and weight, in yellow, bold words at the same size, no highlight (author, hand-tests 2026-12-11 and 2026-12-13). -->
        {#if n}
          {#if n.energy.kcal !== null}
            <span class="kcal-line hint">
              <span class="kcal">About {fmt(kcal(n), 0)} calories a day</span>
              <span>(likely {fmt(Math.round(n.energy.low! / 10) * 10, 0)}–{fmt(Math.round(n.energy.high! / 10) * 10, 0)})</span>
            </span>
          {:else}
            <span class="kcal-line"><span class="cue warn">Needs more information</span> {n.energy.missing.join(', ')}</span>
          {/if}
        {/if}
      </div>
    </div>
    {#if n}{#each n.energy.notes as note (note)}<p class="hint">{note}</p>{/each}{/if}
    <p class="stage">
      {#if x.birthDate}Born {x.birthDate} · {/if}<strong>{x.lifeStageLabel}</strong>
      {#if x.supremeHead}<br /><strong>Supreme head of household</strong> <span class="hint">More responsibility and burdens, not power over the others.</span>{/if}
    </p>
    {#if relationLine(x.id)}<p class="relations">{relationLine(x.id)}</p>{/if}
    {#if x.ageYears !== null && x.ageYears < 18 && !x.emancipated && !hasParent(x.id) && people.some((o) => o.id !== x.id && (o.ageYears ?? 0) >= 18)}
      <p class="hint">Who are {x.name}'s parents? <button type="button" class="linkish" onclick={() => startEdit(x)}>Edit {x.name}</button> and tick them, so plans name a parent to stay with.</p>
    {/if}
    {#each [['Allergies', x.allergies], ['Diet', x.dietRestrictions], ['Medical', x.medicalHistory], ['Hobbies', x.skillsHobbies]] as [label, v] (label)}
      {#if splitTags(v).length}
        <p class="tagline"><span class="tl">{label}:</span> {#each splitTags(v) as t (t)}<span class="tag">{t}</span>{/each}</p>
      {/if}
    {/each}
    <SkillsLink personId={x.id} name={x.name} count={skillCount(x.id)} />
    <SkillsLink to="medicines" personId={x.id} name={x.name} count={medCount(x.id)} />
    <CareerWork personId={x.id} personName={x.name} onchanged={() => bump(x.id)} />
    {#key ver[x.id]}<WhatTheyBring personId={x.id} personName={x.name} onchanged={() => bump(x.id)} />{/key}
    <div class="row">
      <button type="button" onclick={() => startEdit(x)}>Edit profile</button>
      {#if !x.livingSince}<button type="button" onclick={() => (stayFor = { id: x.id, mode: 'arrived', date: today() })}>Record arrival</button>{/if}
      <button type="button" onclick={() => (stayFor = { id: x.id, mode: 'left', date: today() })}>Moved out</button>
      {#if n?.energy.kcal !== null}
        <button type="button" aria-expanded={open === x.id} onclick={() => (open = open === x.id ? null : x.id)}>
          {open === x.id ? 'Hide' : 'Show'} daily nutrient needs
        </button>
      {/if}
      <button type="button" onclick={() => { deathFor = { id: x.id, diedOn: today(), note: '' }; deathErr = ''; queueMicrotask(() => document.getElementById(`died-${x.id}`)?.focus()); }}>Record a death</button>
      {#if x.missingSince}
        <button type="button" onclick={() => saveMissing(x, null)}>{x.name} is found</button>
      {:else}
        <button type="button" onclick={() => { missingFor = { id: x.id, since: today() }; missingErr = ''; }}>Missing</button>
      {/if}
      {#if confirmRemove === x.id}
        <button type="button" class="danger" onclick={() => remove(x)}>Yes, remove {x.name}</button>
        <button type="button" onclick={() => (confirmRemove = null)}>Keep</button>
      {:else}
        <button type="button" class="danger" onclick={() => (confirmRemove = x.id)}>Remove</button>
      {/if}
    </div>

    {#if x.missingSince}
      <p class="missing" role="note"><strong>Missing since {x.missingSince}.</strong> Until {x.name} is found, decisions on what the household shares pass to the next in line (Village).</p>
    {/if}
    {#if missingFor?.id === x.id}
      <form class="stay" aria-label={`Mark ${x.name} missing`} onsubmit={(e) => { e.preventDefault(); saveMissing(x, missingFor!.since); }}>
        <p class="hint">Use this when {x.name} cannot be reached and may be lost, held or hurt. Nothing else changes: plans and supplies still count them. Their say on what the household shares passes to the next in line until they are found.</p>
        <div class="row">
          <div class="field"><label for={`missing-${x.id}`}>Missing since</label><input id={`missing-${x.id}`} type="date" bind:value={missingFor.since} required /></div>
          <button type="submit">Mark missing</button>
          <button type="button" onclick={() => (missingFor = null)}>Cancel</button>
        </div>
        {#if missingErr}<p class="error" role="alert">{missingErr}</p>{/if}
      </form>
    {/if}
    {#if deathFor?.id === x.id}
      <form class="stay" aria-label={`Record the death of ${x.name}`} onsubmit={(e) => { e.preventDefault(); saveDeath(x); }}>
        <p class="hint">{x.name} will no longer count in any plan, list or figure. Their duties and what they carried are offered to the living, and the In Memory report keeps their last assignments. If it was entered by mistake, it can be removed under In memory below.</p>
        <div class="row">
          <div class="field"><label for={`died-${x.id}`}>Date of death</label><input id={`died-${x.id}`} type="date" bind:value={deathFor.diedOn} required /></div>
          <div class="field"><label for={`dnote-${x.id}`}>Note (optional)</label><input id={`dnote-${x.id}`} type="text" bind:value={deathFor.note} /></div>
        </div>
        <div class="row">
          <button type="submit" class="primary">Record the death</button>
          <button type="button" onclick={() => (deathFor = null)}>Cancel</button>
        </div>
        {#if deathErr}<p class="error" role="alert">{deathErr}</p>{/if}
      </form>
    {/if}

    {#if stayFor?.id === x.id}
      <form class="row stay" aria-label={stayFor.mode === 'arrived' ? `When ${x.name} came to live with us` : `When ${x.name} moved out`} onsubmit={(e) => { e.preventDefault(); saveStay(x); }}>
        <div class="field">
          <label for={`stay-${x.id}`}>{stayFor.mode === 'arrived' ? 'Came to live with us on' : 'Moved out on'}</label>
          <input id={`stay-${x.id}`} type="date" bind:value={stayFor.date} />
        </div>
        <button type="submit" class="primary">Save</button>
        <button type="button" onclick={() => (stayFor = null)}>Cancel</button>
        {#if stayFor.mode === 'left'}<p class="hint">They leave the household figures. {x.tier === 'Family' ? 'Family move to Extended family' : 'They move to Parish, town and civic'} on the Relationships screen, with their stays kept.</p>{/if}
        {#if stayErr}<p class="error" role="alert">{stayErr}</p>{/if}
      </form>
    {/if}

    {#if open === x.id && n}
      <div class="needs">
        <h3>Daily needs</h3>
        <p class="hint">Energy: {n.energy.basis}.</p>
        {#if n.macros}
          <table class="data">
            <caption class="sr-only">Calories, protein, carbohydrate and fat for {x.name}</caption>
            <thead><tr><th scope="col">Energy and macronutrients</th><th scope="col">Per day</th></tr></thead>
            <tbody>
              {#if n.energy.kcal !== null}
                <tr><th scope="row">Calories</th><td>About {fmt(kcal(n), 0)} (likely {fmt(Math.round(n.energy.low! / 10) * 10, 0)}–{fmt(Math.round(n.energy.high! / 10) * 10, 0)})</td></tr>
              {/if}
              <tr><th scope="row">Protein</th><td>{fmt(n.macros.proteinG, 0)} g or more</td></tr>
              {#if n.macros.carbsG}<tr><th scope="row">Carbohydrate</th><td>{fmt(n.macros.carbsG[0], 0)}–{fmt(n.macros.carbsG[1], 0)} g ({n.macros.carbsPct![0]}–{n.macros.carbsPct![1]}% of calories)</td></tr>{/if}
              {#if n.macros.fatG}<tr><th scope="row">Fat</th><td>{fmt(n.macros.fatG[0], 0)}–{fmt(n.macros.fatG[1], 0)} g ({n.macros.fatPct![0]}–{n.macros.fatPct![1]}% of calories)</td></tr>{/if}
            </tbody>
          </table>
          <p class="hint">{n.macros.basis}.</p>
        {/if}
        {#if n.micros}
          <h4>Vitamins and minerals: {n.micros.lifeStage}</h4>
          <table class="data">
            <caption class="sr-only">Vitamins and minerals for {x.name}</caption>
            <thead><tr><th scope="col">Nutrient</th><th scope="col" class="num">Per day</th><th scope="col">Type</th><th scope="col">Note</th></tr></thead>
            <tbody>
              {#each n.micros.needs as m (m.key)}
                <tr>
                  <th scope="row">{m.name}</th>
                  <td class="num">{fmt(m.amount, 3)} {m.unit}</td>
                  <td><abbr title={m.kind === 'RDA' ? 'Recommended Dietary Allowance' : 'Adequate Intake'}>{m.kind}</abbr></td>
                  <td>{m.note ?? ''}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          <p class="hint">RDA: a firm daily target. AI: the best estimate where evidence is thinner. {n.micros.basis}.</p>
        {/if}
      </div>
    {/if}
  </section>
{/each}

{#if handOver}
  <TakeOver name={handOver.name} items={handOver.items} onclose={() => (handOver = null)} ondone={load} />
{/if}

{#if memorials.length}
  <section class="card" aria-labelledby="mem-h">
    <h2 id="mem-h">In memory</h2>
    <p class="hint">Kept so their last assignments and ties are not lost. The In Memory report on the Reports screen shows them in full.</p>
    <ul class="memorials">
      {#each memorials as m (m.personId)}
        <li>
          <strong>{m.name}</strong> <span class="hint">{m.household ? '' : '(a relation outside the household) · '}died {m.diedOn}{m.note ? ` · ${m.note}` : ''}</span>
          <div class="row">
            <button type="button" onclick={() => openHandOver(m)} aria-label={`What ${m.name} left that is not yet taken up`}>What they left</button>
            {#if confirmUndo === m.personId}
              <button type="button" class="danger" onclick={() => undoDeath(m)}>Yes, remove the record</button>
              <button type="button" onclick={() => (confirmUndo = null)}>Keep it</button>
            {:else}
              <button type="button" onclick={() => (confirmUndo = m.personId)} aria-label={`Remove the death record for ${m.name} (entered by mistake)`}>Entered by mistake</button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<!-- An empty household starts with its people (walk-through F2, author, 2026-12-08): risk tolerance comes after. -->
{#if peopleLoaded && people.length}<UndesignatedRoles {people} /><RiskWeigh />{/if}

{#if editing}
  <form class="card" onsubmit={save} aria-labelledby="pf-h">
    <h2 id="pf-h">{editing.id ? `Edit ${editing.p.name}` : 'Add a household member'}</h2>
    <div class="grid">
      <div class="field"><label for="p-name">Name</label><input id="p-name" type="text" bind:value={editing.p.name} required /></div>
      <div class="field">
        <label class="check"><input id="p-head" type="checkbox" checked={editing.p.headOfHousehold ?? false} onchange={(e) => editing && (editing.p.headOfHousehold = e.currentTarget.checked)} aria-describedby="p-head-h" /> Head of household</label>
        <span class="hint" id="p-head-h">Heads of household approve gifts from surplus (Giving). Husband and wife are both heads; the husband is the supreme head, and a wife heading the household alone with her children takes it up. Supreme headship is more responsibility and burdens, not power over the others.</span>
      </div>
      <div class="field">
        <label class="check"><input id="p-care" type="checkbox" checked={editing.p.needsCare ?? false} onchange={(e) => editing && (editing.p.needsCare = e.currentTarget.checked)} aria-describedby="p-care-h" /> Needs ongoing care</label>
        <span class="hint" id="p-care-h">Infirm, disabled, or recovering: someone others must help. Plans and the Hunker-Down Test will account for it.</span>
      </div>
      <div class="field">
        <label for="p-birth">Birth date</label><input id="p-birth" type="date" value={editing.p.birthDate ?? ''} oninput={(e) => editing && (editing.p.birthDate = str(e.currentTarget.value))} aria-describedby="p-stage" />
        <span class="hint" id="p-stage">Life stage: <strong>{editStage.label}</strong>. It updates by age: child to 13, transitional adult 14–17, adult 18–20, maturity 21–25, unique person from 26.</span>
        <label class="check"><input id="p-eman" type="checkbox" checked={editing.p.emancipated ?? false} disabled={editStage.key !== 'transitional'} onchange={(e) => editing && (editing.p.emancipated = e.currentTarget.checked)} aria-describedby="p-eman-h" /> Emancipated or trusted as an adult</label>
        <span class="hint" id="p-eman-h">{editStage.key === 'transitional' ? 'Counted as an adult in plans: they need not stay with the oldest adult.' : 'Only for the transitional-adult stage (14–17).'}</span>
      </div>
      <div class="field">
        <label for="p-sex">Sex</label>
        <select id="p-sex" value={editing.p.sex ?? ''} onchange={(e) => editing && (editing.p.sex = (e.currentTarget.value || null) as PersonInput['sex'])} aria-describedby="p-sex-h">
          <option value="">Not set</option><option value="female">Female</option><option value="male">Male</option>
        </select>
        <span class="hint" id="p-sex-h">Every standard energy formula needs it.</span>
      </div>
      <fieldset class="field inline">
        <legend>Height</legend>
        <div class="row">
          <label for="p-ft" class="small">Feet</label><input id="p-ft" type="number" min="0" max="8" step="1" value={editing.p.heightFeet ?? ''} oninput={(e) => editing && (editing.p.heightFeet = num(e.currentTarget.value))} />
          <label for="p-in" class="small">Inches</label><input id="p-in" type="number" min="0" max="11.9" step="0.5" value={editing.p.heightInches ?? ''} oninput={(e) => editing && (editing.p.heightInches = num(e.currentTarget.value))} />
        </div>
      </fieldset>
      <div class="field"><label for="p-lb">Weight (lb)</label><input id="p-lb" type="number" min="0" step="0.1" value={editing.p.weightLb ?? ''} oninput={(e) => editing && (editing.p.weightLb = num(e.currentTarget.value))} /></div>
      <div class="field">
        <label for="p-act">Activity level</label>
        <select id="p-act" value={editing.p.activityLevel ?? ''} onchange={(e) => editing && (editing.p.activityLevel = (e.currentTarget.value || null) as PersonInput['activityLevel'])} aria-describedby="p-act-h">
          <option value="">Not set</option>
          {#each ACTIVITY as [v, label] (v)}<option value={v}>{label}</option>{/each}
        </select>
        <span class="hint" id="p-act-h">Not used under age 3.</span>
      </div>
      <div class="field"><label for="p-blood">Blood type</label><input id="p-blood" type="text" value={editing.p.bloodType ?? ''} oninput={(e) => editing && (editing.p.bloodType = str(e.currentTarget.value))} /></div>
      <div class="field"><label for="p-bf">Body-fat % (optional)</label><input id="p-bf" type="number" min="2" max="70" step="0.1" value={editing.p.bodyFatPct ?? ''} oninput={(e) => editing && (editing.p.bodyFatPct = num(e.currentTarget.value))} /></div>
    </div>

    {#if editing.p.sex === 'female'}
      <fieldset class="sub">
        <legend>Pregnancy and breastfeeding</legend>
        <div class="grid">
          <div class="field"><label for="p-due">Due date (if pregnant)</label><input id="p-due" type="date" value={editing.p.dueDate ?? ''} oninput={(e) => editing && (editing.p.dueDate = str(e.currentTarget.value))} /></div>
          <div class="field"><label for="p-prelb">Weight before pregnancy (lb)</label><input id="p-prelb" type="number" min="0" step="0.1" value={editing.p.prepregnancyWeightLb ?? ''} oninput={(e) => editing && (editing.p.prepregnancyWeightLb = num(e.currentTarget.value))} /></div>
          <div class="field">
            <label for="p-bfk">Breastfeeding</label>
            <select id="p-bfk" value={editing.p.breastfeeding ?? ''} onchange={(e) => editing && (editing.p.breastfeeding = (e.currentTarget.value || null) as PersonInput['breastfeeding'])}>
              <option value="">No</option><option value="exclusive">Exclusively</option><option value="partial">Partly</option>
            </select>
          </div>
          <div class="field"><label for="p-bfs">Baby's birth date</label><input id="p-bfs" type="date" value={editing.p.breastfeedingSince ?? ''} oninput={(e) => editing && (editing.p.breastfeedingSince = str(e.currentTarget.value))} /></div>
        </div>
      </fieldset>
    {/if}

    {#if Object.keys(rel).length && isChild(editing.p.birthDate, editing.p.emancipated)}
      {@const adults = people.filter((o) => o.id !== editing?.id && (o.ageYears ?? 0) >= 18 && rel[o.id])}
      {#if adults.length}
        <fieldset class="sub">
          <legend>Who are {editing.p.name || 'this child'}'s parents?</legend>
          <p class="hint">In an emergency a child stays with a parent. Tick each parent in the household; adopted and step-parents count.</p>
          {#each adults as o (o.id)}
            <label class="check"><input type="checkbox" checked={CHILD_ROLES.includes(rel[o.id].role)} onchange={(e) => setParent(o.id, e.currentTarget.checked)} /> {o.name}</label>
          {/each}
        </fieldset>
      {/if}
    {/if}
    {#if Object.keys(rel).length}
      <fieldset class="sub">
        <legend>Relationships in this household</legend>
        <p class="hint">One relationship for each other member. The other side is filled in for you: choosing Husband to Kaia makes Kaia Wife to {editing.p.name || 'this person'}. A household member (renter, boarder, caregiver, visitor) set with one family member is a household member to the whole family.</p>
        {#each people.filter((o) => o.id !== editing?.id) as o (o.id)}
          {#if rel[o.id]}
            <div class="row relrow" role="group" aria-label={`Relationship to ${o.name}`}>
              <div class="field">
                <label for={`rel-${o.id}`}>{editing.p.name || 'This person'} is … to {o.name}</label>
                <select id={`rel-${o.id}`} bind:value={rel[o.id].role}>
                  <option value="">Not set</option>
                  {#each ROLE_CHOICES as [k, v] (k)}<option value={k}>{v}</option>{/each}
                </select>
              </div>
              {#if PARENT_CHILD.includes(rel[o.id].role)}
                <label class="check"><input type="checkbox" bind:checked={rel[o.id].adopted} /> Adopted</label>
              {/if}
              {#if rel[o.id].role === 'household_member' || rel[o.id].role === 'hosts'}
                <div class="field">
                  <label for={`kind-${o.id}`}>Kind</label>
                  <select id={`kind-${o.id}`} bind:value={rel[o.id].memberKind}>{#each KINDS as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
                </div>
              {/if}
            </div>
          {/if}
        {/each}
      </fieldset>
    {/if}

    <div class="grid wide">
      <TagInput id="p-all" label="Allergies (food and drug)" field="allergies" bind:value={editing.p.allergies} help="Food allergies keep matching foods out of this person's share." />
      <TagInput id="p-diet" label="Diet restrictions" field="diet" bind:value={editing.p.dietRestrictions} help={'"Vegetarian" or "Vegan" adjusts the iron and zinc notes.'} />
      <TagInput id="p-med" label="Medical history" field="medical" bind:value={editing.p.medicalHistory} />
      <TagInput id="p-hob" label="Hobbies" field="hobbies" bind:value={editing.p.skillsHobbies} help="Hobbies only. Skills, with how well each is known, are kept on the Skills screen." />
      <SkillsLink personId={editing.id} name={editing.p.name} count={skillCount(editing.id)} />
    </div>
    {#if formErr}<p class="error" role="alert">{formErr}</p>{/if}
    <div class="row">
      <button type="submit" class="primary">Save</button>
      <button type="button" onclick={() => (editing = null)}>Cancel</button>
    </div>
  </form>
{:else}
  <button type="button" class="primary" onclick={startAdd}>Add a household member</button>
{/if}

{#if peopleLoaded && !people.length}<RiskWeigh />{/if}

<style>
  .linkish {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    min-height: 0;
  }
  .tagline {
    margin: 0.2rem 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    align-items: baseline;
  }
  .tl {
    font-weight: 700;
    margin-right: 0.2rem;
  }
  .tagline .tag {
    padding: 0 0.5rem;
    border: 1px solid var(--border);
    border-radius: 1rem;
    background: var(--surface-2);
  }
  .relations {
    margin: 0.25rem 0 0.5rem;
  }
  .relrow {
    align-items: flex-end;
    gap: 1rem;
  }
  .check {
    display: flex;
    gap: 0.5rem;
    align-items: center;
    min-height: 2.5rem;
  }
  .top {
    justify-content: space-between;
    align-items: baseline;
  }
  .top h2 {
    margin: 0;
  }
  .facts {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    text-align: right;
    gap: 0.3rem;
  }
  .kcal-line {
    display: block;
  }
  /* Yellow, bold words at the same size as the line above; no highlight (author, hand-test 2026-12-13).
     Light mode uses a dark gold, since bright yellow can't be read on a light page. */
  .kcal {
    color: #e6ff00;
    font-weight: 800;
  }
  :global(html[data-theme='light']) .kcal {
    color: #7a6400;
  }
  @media (forced-colors: active) {
    .kcal {
      color: Mark;
    }
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(14rem, 100%), 1fr));
    gap: 0 1.25rem;
  }
  .grid.wide {
    grid-template-columns: repeat(auto-fill, minmax(min(20rem, 100%), 1fr));
  }
  .inline {
    border: none;
    padding: 0;
    margin: 0 0 1rem;
  }
  .inline legend {
    font-weight: 700;
    padding: 0;
  }
  .inline input {
    width: 5rem;
  }
  .small {
    font-weight: 400;
  }
  .sub {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    padding: 0.5rem 1rem;
    margin: 0 0 1rem;
  }
  .needs {
    margin-top: 1rem;
  }
  .stage {
    margin: 0.2rem 0;
  }
  .memorials {
    list-style: none;
    padding: 0;
  }
  .memorials li {
    margin: 0.4rem 0;
  }
  .missing {
    border-left: 4px solid var(--danger);
    padding-left: 0.6rem;
  }
</style>
