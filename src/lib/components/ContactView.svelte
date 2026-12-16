<!--
  One person outside the household (spec: "Human Capital and Relationships"):
  details and offline contact, how they relate to us, skills, tools and
  resources, availability by scenario, and the log of help given and
  received. New people start with the details form only.
-->
<script lang="ts">
  import QuickPerson from './QuickPerson.svelte';
  import CareerWork from './CareerWork.svelte';
  import WhatTheyBring from './WhatTheyBring.svelte';
  import { api, errorText, eventStamp, today, type Contact, type ContactGroup, type ContactInput, type PeopleOptions, type Person, type Rating, type SkillSuggestion, type StayKind, type Trust, type TrustState } from '../api';
  import { announce } from '../stores/announce.svelte';

  let { id, options, household, onclose }: { id: string | null; options: PeopleOptions; household: Person[]; onclose: (changed: boolean) => void } = $props();

  const LEVELS = ['Novice', 'Practiced', 'Proficient', 'Can teach'];
  const RATINGS: [Rating | '', string][] = [['', 'Not rated'], ['yes', 'Yes'], ['likely', 'Likely'], ['unsure', 'Unsure'], ['no', 'No']];
  const blank = (): ContactInput => ({ name: '', circleId: options.circles[0]?.key ?? '', sex: null, consent: false, contactKind: 'person', trust: null, orgKind: null });

  let c = $state<Contact | null>(null);
  let form = $state<ContactInput>(blank());
  let err = $state('');
  let changed = false;
  let bringVer = $state(0);
  let suggestions = $state<SkillSuggestion[]>([]);

  function fill(x: Contact) {
    c = x;
    form = {
      name: x.name, circleId: x.circleId, sex: x.sex, trade: x.trade, address: x.address, phone: x.phone, radio: x.radio, meetingPoint: x.meetingPoint,
      distanceMiles: x.distanceMiles, walkMinutes: x.walkMinutes, driveMinutes: x.driveMinutes, mayNeed: x.mayNeed, notes: x.notes, consent: x.consent,
      contactKind: x.contactKind, trust: x.trust, orgKind: x.orgKind,
    };
  }
  // Stale ties count as unsure until reconfirmed (people/trust.rs).
  let ts = $state<TrustState | null>(null);
  async function reload(pid: string) {
    fill(await api.personDetail(pid));
    ts = await api.trustState(pid).catch(() => null);
  }
  $effect(() => {
    if (id) reload(id).catch((e) => (err = errorText(e)));
  });
  api.skillSuggestions().then((s) => (suggestions = s)).catch(() => {});

  /** A number field's value: Svelte hands back a number (or null) when bound, text otherwise. */
  const num = (v: unknown) => (v == null || String(v).trim() === '' ? null : Number(v));
  async function saveDetails(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    try {
      const saved = await api.saveContact(c?.id ?? null, $state.snapshot(form));
      changed = true;
      announce(`Saved ${form.name.trim()}.`);
      await reload(saved);
    } catch (x) {
      err = errorText(x);
    }
  }
  async function reconfirm() {
    if (!c) return;
    try {
      await api.reconfirmTrust(c.id);
      changed = true;
      announce(`Reconfirmed: ${c.name} counts as rated again.`);
      await reload(c.id);
    } catch (x) {
      err = errorText(x);
    }
  }
  async function remove() {
    if (!c) return;
    await api.removeContact(c.id);
    announce(`Removed ${c.name} from the list.`);
    onclose(true);
  }

  // ----- a death record (batch A): out of every list and figure, kept for In Memory
  let death = $state<{ on: string; note: string } | null>(null);
  async function recordDeath() {
    if (!c || !death) return;
    err = '';
    try {
      await api.recordDeath(c.id, death.on, death.note.trim() || null);
      announce(`Death recorded for ${c.name}. They are kept in the In Memory report.`);
      onclose(true);
    } catch (x) {
      err = errorText(x);
    }
  }

  // ----- relationships
  let relMember = $state('');
  let relRole = $state('');
  let relErr = $state('');
  const roleIsFamily = $derived(options.roles.find((r) => r.key === relRole)?.family ?? false);
  async function setRel(e: SubmitEvent) {
    e.preventDefault();
    relErr = '';
    if (!c) return;
    if (!relRole) return void (relErr = 'Choose a relationship.');
    try {
      await api.setContactRelation(c.id, relMember || null, relRole);
      changed = true;
      const label = options.roles.find((r) => r.key === relRole)?.label;
      announce(`${c.name} is ${label} to ${relMember ? household.find((p) => p.id === relMember)?.name : 'everyone in the household'}.`);
      await reload(c.id);
    } catch (x) {
      relErr = errorText(x);
    }
  }
  async function clearRel(memberId: string) {
    if (!c) return;
    await api.setContactRelation(c.id, memberId, null);
    changed = true;
    await reload(c.id);
  }

  // ----- skills
  let skName = $state('');
  let skLevel = $state(2);
  let skErr = $state('');
  async function addSkill(e: SubmitEvent) {
    e.preventDefault();
    skErr = '';
    if (!c) return;
    try {
      const hit = suggestions.find((s) => s.name.toLowerCase() === skName.trim().toLowerCase());
      await api.savePersonSkill({ personId: c.id, skill: skName, level: skLevel, need: hit?.need ?? null, maslowTier: hit?.maslowTier ?? null });
      changed = true;
      announce(`${c.name}: ${skName}, ${LEVELS[skLevel - 1]}.`);
      skName = '';
      await reload(c.id);
    } catch (x) {
      skErr = errorText(x);
    }
  }
  async function removeSkill(sid: string) {
    if (!c) return;
    await api.deletePersonSkill(sid);
    changed = true;
    await reload(c.id);
  }

  // ----- tools and resources
  let resName = $state('');
  let resServes = $state<string[]>([]);
  let resErr = $state('');
  async function addResource(e: SubmitEvent) {
    e.preventDefault();
    resErr = '';
    if (!c) return;
    try {
      await api.saveResource(null, { personId: c.id, name: resName, serves: $state.snapshot(resServes) });
      changed = true;
      announce(`${c.name} has ${resName}.`);
      resName = '';
      resServes = [];
      await reload(c.id);
    } catch (x) {
      resErr = errorText(x);
    }
  }
  async function removeResource(rid: string) {
    if (!c) return;
    await api.deleteResource(rid);
    changed = true;
    await reload(c.id);
  }
  const needLabel = (k: string) => options.needs.find((n) => n.key === k)?.label ?? k;

  // ----- availability
  const ratingOf = (scenario: string) => c?.availability.find((a) => a.scenario === scenario);
  let reasons = $state<Record<string, string>>({});
  async function setAvail(scenario: string, rating: string) {
    if (!c) return;
    const reason = reasons[scenario] ?? ratingOf(scenario)?.reason ?? null;
    await api.setAvailability(c.id, scenario, (rating || null) as Rating | null, reason);
    changed = true;
    announce(rating ? `${c.name}: ${rating}.` : `${c.name}: not rated.`);
    await reload(c.id);
  }
  async function saveReason(scenario: string) {
    const r = ratingOf(scenario);
    if (r) await setAvail(scenario, r.rating);
  }

  // ----- help log
  let hDir = $state<'given' | 'received'>('given');
  let hDate = $state(today());
  let hWhat = $state('');
  let hHours = $state<number | null>(null);
  let hErr = $state('');
  async function addHelp(e: SubmitEvent) {
    e.preventDefault();
    hErr = '';
    if (!c) return;
    try {
      await api.logHelp({ personId: c.id, direction: hDir, onDate: hDate, what: hWhat, hours: num(hHours) });
      changed = true;
      announce(`Logged help ${hDir}: ${hWhat}.`);
      hWhat = '';
      hHours = null;
      await reload(c.id);
    } catch (x) {
      hErr = errorText(x);
    }
  }
  // ----- living with us
  const STAY_KINDS: [StayKind, string][] = [
    ['boarder', 'Boarder'], ['renter', 'Renter'], ['caregiver', 'Caregiver'], ['prolonged_visitor', 'Prolonged visitor'], ['family', 'Family (by blood or marriage)'], ['other', 'Other'],
  ];
  let sDate = $state(today());
  let sKind = $state<StayKind>('boarder');
  let sErr = $state('');
  async function takeIn(e: SubmitEvent) {
    e.preventDefault();
    sErr = '';
    if (!c) return;
    try {
      await api.takeIn({ personId: c.id, arrivedOn: sDate, memberKind: sKind });
      changed = true;
      announce(`${c.name} now lives with us. Edit them on the Household screen.`);
      onclose(true);
    } catch (x) {
      sErr = errorText(x);
    }
  }

  // ----- groups and who they know (the network)
  let groups = $state<ContactGroup[]>([]);
  let everyone = $state<{ id: string; name: string }[]>([]);
  async function loadNetwork() {
    const [g, cs] = await Promise.all([api.contactGroups(), api.contacts()]);
    groups = g;
    everyone = [...household.map((p) => ({ id: p.id, name: p.name })), ...cs.map((x) => ({ id: x.id, name: x.name }))].sort((a, b) => a.name.localeCompare(b.name));
  }
  loadNetwork().catch(() => {});
  let newGroup = $state('');
  let netErr = $state('');
  async function joinGroup(groupId: string) {
    if (!c || !groupId) return;
    netErr = '';
    try {
      await api.setGroupMember(groupId, c.id, true);
      changed = true;
      announce(`${c.name} added to ${groups.find((g) => g.id === groupId)?.name}.`);
      await reload(c.id);
    } catch (x) {
      netErr = errorText(x);
    }
  }
  async function addGroup(e: SubmitEvent) {
    e.preventDefault();
    if (!c) return;
    netErr = '';
    try {
      const gid = await api.saveContactGroup(null, newGroup);
      newGroup = '';
      await loadNetwork();
      await joinGroup(gid);
    } catch (x) {
      netErr = errorText(x);
    }
  }
  async function leaveGroup(groupId: string, name: string) {
    if (!c) return;
    await api.setGroupMember(groupId, c.id, false);
    changed = true;
    announce(`${c.name} taken out of ${name}.`);
    await reload(c.id);
  }
  async function setKnows(otherId: string, on: boolean) {
    if (!c || !otherId) return;
    netErr = '';
    try {
      await api.setKnows(c.id, otherId, on);
      changed = true;
      const other = everyone.find((x) => x.id === otherId)?.name;
      announce(on ? `${c.name} knows ${other}.` : `Link to ${other} removed.`);
      await reload(c.id);
    } catch (x) {
      netErr = errorText(x);
    }
  }

  async function removeHelp(hid: string) {
    if (!c) return;
    await api.deleteHelp(hid);
    changed = true;
    await reload(c.id);
  }
</script>

<section class="card" aria-labelledby="contact-h">
  <div class="head">
    <h2 id="contact-h">{c ? c.name : 'Add a person'}</h2>
    <button type="button" onclick={() => onclose(changed)}>Back to the list</button>
  </div>

  <form onsubmit={saveDetails} aria-labelledby="details-h">
    <h3 id="details-h">Details and offline contact</h3>
    <fieldset class="consent" aria-describedby="consent-what consent-hint">
      <legend>Consent</legend>
      <p id="consent-what" class="what">
        Ask them, in these words or your own: "May we keep your contact details, your skills and tools, when you could likely help us
        in an emergency, and the help we give one another, in our household's locked preparedness app? It is only for helping one another
        in hard times. It stays on our computer, and we won't share it with anyone outside our household without asking you first."
      </p>
      <label class="check"><input type="checkbox" bind:checked={form.consent} /> They agreed to this</label>
      <p id="consent-hint" class="hint">
        {#if form.consent}{c?.consentOn ? `Agreed on ${c.consentOn}.` : 'The date is recorded when you save.'} Keep only what they shared, and remove anything they ask you to.
        {:else}Not yet. Until they agree, keep no more than their name and how to reach them.{/if}
      </p>
    </fieldset>
    <div class="row">
      <div class="field"><label for="ct-name">Name</label><input id="ct-name" type="text" bind:value={form.name} autocomplete="off" /></div>
      <div class="field">
        <label for="ct-circle">Tier (closest first)</label>
        <select id="ct-circle" bind:value={form.circleId}>{#each options.circles as o (o.key)}<option value={o.key}>{o.label}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="ct-kind">A person or an organization</label>
        <select id="ct-kind" bind:value={form.contactKind}><option value="person">A person</option><option value="organization">An organization</option></select>
      </div>
      {#if form.contactKind === 'organization'}
        <div class="field">
          <label for="ct-org">Kind of organization</label>
          <select id="ct-org" value={form.orgKind ?? ''} onchange={(e) => (form.orgKind = e.currentTarget.value || null)} aria-describedby="ct-org-h">
            <option value="">Not set</option>
            {#each options.orgKinds as o (o.key)}<option value={o.key}>{o.label}</option>{/each}
          </select>
          <span class="hint" id="ct-org-h">Emergency services, government, utilities, medical and relief groups are your links to outside help.</span>
        </div>
      {:else}
        <div class="field">
          <label for="ct-sex">Sex (words relationships)</label>
          <select id="ct-sex" value={form.sex ?? ''} onchange={(e) => (form.sex = (e.currentTarget.value || null) as ContactInput['sex'])}>
            <option value="">Not set</option><option value="female">Female</option><option value="male">Male</option>
          </select>
        </div>
      {/if}
      <div class="field">
        <label for="ct-trust">Would they show up in a crisis?</label>
        <select id="ct-trust" value={form.trust ?? ''} onchange={(e) => (form.trust = (e.currentTarget.value || null) as Trust | null)} aria-describedby="ct-trust-h">
          <option value="">Not rated</option>
          {#each options.trust as t (t.key)}<option value={t.key}>{t.label}</option>{/each}
        </select>
        <span class="hint" id="ct-trust-h">Your honest judgment of the tie. The Network report shows it beside the help you have actually exchanged.</span>
        {#if ts?.stale}
          <p class="stale" role="status"><strong>Counts as unsure.</strong> {ts.note}</p>
          <button type="button" onclick={reconfirm}>Reconfirmed with them today</button>
        {:else if ts?.confirmedOn}
          <span class="hint">Last confirmed {ts.confirmedOn}{ts.lastHelp ? `; last help exchanged ${ts.lastHelp}` : ''}. A rating counts for a year after it is confirmed or tested.</span>
        {/if}
      </div>
      <div class="field"><label for="ct-trade">Trade or profession</label><input id="ct-trade" type="text" placeholder="Electrician, nurse, farmer…" value={form.trade ?? ''} oninput={(e) => (form.trade = e.currentTarget.value)} /></div>
    </div>
    <div class="row">
      <div class="field wide"><label for="ct-address">Address</label><input id="ct-address" type="text" value={form.address ?? ''} oninput={(e) => (form.address = e.currentTarget.value)} /></div>
      <div class="field"><label for="ct-phone">Phone</label><input id="ct-phone" type="tel" value={form.phone ?? ''} oninput={(e) => (form.phone = e.currentTarget.value)} /></div>
      <div class="field"><label for="ct-radio">Radio (call sign or channel)</label><input id="ct-radio" type="text" value={form.radio ?? ''} oninput={(e) => (form.radio = e.currentTarget.value)} /></div>
      <div class="field wide"><label for="ct-meet">Meeting point</label><input id="ct-meet" type="text" value={form.meetingPoint ?? ''} oninput={(e) => (form.meetingPoint = e.currentTarget.value)} /></div>
    </div>
    <div class="row">
      <div class="field"><label for="ct-miles">Distance (miles)</label><input id="ct-miles" type="number" min="0" step="0.1" value={form.distanceMiles ?? ''} oninput={(e) => (form.distanceMiles = num(e.currentTarget.value))} /></div>
      <div class="field">
        <label for="ct-walk">On foot (minutes)</label>
        <input id="ct-walk" type="number" min="0" value={form.walkMinutes ?? ''} oninput={(e) => (form.walkMinutes = num(e.currentTarget.value))} aria-describedby="ct-walk-est" />
        {#if c?.walkEstimate != null}<span id="ct-walk-est" class="hint">About {c.walkEstimate} min (estimate, 2.4 mph)</span>{/if}
      </div>
      <div class="field">
        <label for="ct-drive">By car (minutes)</label>
        <input id="ct-drive" type="number" min="0" value={form.driveMinutes ?? ''} oninput={(e) => (form.driveMinutes = num(e.currentTarget.value))} aria-describedby="ct-drive-est" />
        {#if c?.driveEstimate != null}<span id="ct-drive-est" class="hint">About {c.driveEstimate} min (estimate, 30 mph)</span>{/if}
      </div>
    </div>
    <div class="row">
      <div class="field wide"><label for="ct-need">What they may need from us</label><input id="ct-need" type="text" value={form.mayNeed ?? ''} oninput={(e) => (form.mayNeed = e.currentTarget.value)} /></div>
      <div class="field wide"><label for="ct-notes">Notes</label><input id="ct-notes" type="text" value={form.notes ?? ''} oninput={(e) => (form.notes = e.currentTarget.value)} /></div>
    </div>
    <div class="row">
      <button type="submit" class="primary">{c ? 'Save details' : 'Add person'}</button>
      {#if c}<button type="button" onclick={remove}>Remove {c.name} from the list</button>
        <button type="button" onclick={() => (death = { on: today(), note: '' })}>Record a death</button>{/if}
    </div>
    {#if c && death}
      <div class="row" role="group" aria-label={`Record the death of ${c.name}`}>
        <div class="field"><label for="ct-died">Date of death</label><input id="ct-died" type="date" bind:value={death.on} /></div>
        <div class="field"><label for="ct-dnote">Note (optional)</label><input id="ct-dnote" type="text" bind:value={death.note} /></div>
        <button type="button" class="primary" onclick={recordDeath}>Record the death</button>
        <button type="button" onclick={() => (death = null)}>Cancel</button>
        <p class="hint">They leave every list, plan and figure; the In Memory report keeps who they were and their ties. Entered by mistake? Remove it from the Household screen's In memory list.</p>
      </div>
    {/if}
    {#if err}<p class="error" role="alert">{err}</p>{/if}
  </form>

  {#if c}
    <section aria-labelledby="rel-h">
      <h3 id="rel-h">How we know them</h3>
      {#if c.relations.length === 0}<p class="hint">No relationship set yet.</p>{:else}
        <ul>
          {#each c.relations as r (r.memberId)}
            <li>{c.name} is <strong>{r.label.toLowerCase()}</strong> to {r.member}. <button type="button" onclick={() => clearRel(r.memberId)} aria-label={`Clear ${c.name}'s relationship to ${r.member}`}>Clear</button></li>
          {/each}
        </ul>
      {/if}
      <form onsubmit={setRel}>
        <div class="row">
          <div class="field">
            <label for="rel-role">{c.name} is</label>
            <select id="rel-role" bind:value={relRole}>
              <option value="">Choose…</option>
              <optgroup label="Family">{#each options.roles.filter((r) => r.family) as r (r.key)}<option value={r.key}>{r.label}</option>{/each}</optgroup>
              <optgroup label="Others">{#each options.roles.filter((r) => !r.family) as r (r.key)}<option value={r.key}>{r.label}</option>{/each}</optgroup>
            </select>
          </div>
          <div class="field">
            <label for="rel-member">to</label>
            <select id="rel-member" bind:value={relMember}>
              <option value="" disabled={roleIsFamily}>Everyone in the household</option>
              {#each household as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
            </select>
          </div>
          <button type="submit">Set relationship</button>
        </div>
        {#if roleIsFamily && !relMember}<p class="hint">A family relationship belongs to one person: choose who.</p>{/if}
        {#if relErr}<p class="error" role="alert">{relErr}</p>{/if}
      </form>
    </section>

    <section aria-labelledby="net-h">
      <h3 id="net-h">Groups and who they know</h3>
      <p class="hint">A group (a parish, a school, a co-op) counts as everyone in it knowing one another. Add single links for people who know each other outside any group. Together these show the clusters and the bridges between them.</p>
      {#if c.groups.length}
        <ul class="chips" aria-label={`${c.name}'s groups`}>
          {#each c.groups as g (g.id)}<li>{g.name} <button type="button" onclick={() => leaveGroup(g.id, g.name)} aria-label={`Take ${c!.name} out of ${g.name}`}>×</button></li>{/each}
        </ul>
      {:else}<p class="hint">In no group yet.</p>{/if}
      <div class="row">
        <div class="field">
          <label for="net-group">Add to a group</label>
          <select id="net-group" value="" onchange={(e) => { joinGroup(e.currentTarget.value); e.currentTarget.value = ''; }}>
            <option value="">Choose…</option>
            {#each groups.filter((g) => !c!.groups.some((x) => x.id === g.id)) as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
          </select>
        </div>
        <form onsubmit={addGroup} class="row">
          <div class="field"><label for="net-new">Or a new group</label><input id="net-new" type="text" bind:value={newGroup} placeholder="St. Mary's parish" /></div>
          <button type="submit" disabled={!newGroup.trim()}>Create and add</button>
        </form>
      </div>
      {#if c.knows.length}
        <ul class="chips" aria-label={`People ${c.name} knows`}>
          {#each c.knows as k (k.id)}<li>Knows {k.name} <button type="button" onclick={() => setKnows(k.id, false)} aria-label={`Remove the link between ${c!.name} and ${k.name}`}>×</button></li>{/each}
        </ul>
      {/if}
      <div class="field">
        <label for="net-knows">{c.name} also knows</label>
        <select id="net-knows" value="" onchange={(e) => { setKnows(e.currentTarget.value, true); e.currentTarget.value = ''; }}>
          <option value="">Choose someone…</option>
          {#each everyone.filter((x) => x.id !== c!.id && !c!.knows.some((k) => k.id === x.id)) as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
        </select>
      </div>
      <QuickPerson id="net-quick" label={`${c.name} knows someone not listed`} metThrough={c.id} onadded={async () => { changed = true; await reload(c!.id); }} />
      {#if netErr}<p class="error" role="alert">{netErr}</p>{/if}
    </section>

    <section aria-labelledby="csk-h">
      <h3 id="csk-h">Skills</h3>
      {#if c.skills.length === 0}<p class="hint">None recorded.</p>{:else}
        <ul>
          {#each c.skills as s (s.id)}
            <li>{s.skill}: {s.levelName} <button type="button" onclick={() => removeSkill(s.id)} aria-label={`Remove ${s.skill} for ${c.name}`}>Remove</button></li>
          {/each}
        </ul>
      {/if}
      <form onsubmit={addSkill}>
        <div class="row">
          <div class="field">
            <label for="csk-name">Skill</label>
            <input id="csk-name" type="text" list="csk-suggest" bind:value={skName} autocomplete="off" />
            <datalist id="csk-suggest">{#each suggestions as s (s.name)}<option value={s.name}></option>{/each}</datalist>
          </div>
          <div class="field">
            <label for="csk-level">Level</label>
            <select id="csk-level" bind:value={skLevel}>{#each LEVELS as l, i (l)}<option value={i + 1}>{l}</option>{/each}</select>
          </div>
          <button type="submit">Add skill</button>
        </div>
        {#if skErr}<p class="error" role="alert">{skErr}</p>{/if}
      </form>
    </section>

    <CareerWork personId={c.id} personName={c.name} onchanged={() => { changed = true; bringVer += 1; }} />
    {#key bringVer}<WhatTheyBring personId={c.id} personName={c.name} onchanged={async () => { changed = true; await reload(c!.id); }} />{/key}

    <section aria-labelledby="res-h">
      <h3 id="res-h">Tools and resources</h3>
      {#if c.resources.length === 0}<p class="hint">None recorded.</p>{:else}
        <ul>
          {#each c.resources as r (r.id)}
            <li>{r.name}{#if r.serves.length}<span class="hint"> · serves {r.serves.map(needLabel).join(', ').toLowerCase()}</span>{/if}
              <button type="button" onclick={() => removeResource(r.id)} aria-label={`Remove ${r.name}`}>Remove</button></li>
          {/each}
        </ul>
      {/if}
      <form onsubmit={addResource}>
        <div class="row">
          <div class="field"><label for="res-name">Tool or resource</label><input id="res-name" type="text" placeholder="Truck, generator, well, chainsaw…" bind:value={resName} /></div>
        </div>
        <fieldset>
          <legend>Needs it can help meet</legend>
          <div class="checks">
            {#each options.needs as n (n.key)}
              <label class="check"><input type="checkbox" value={n.key} bind:group={resServes} /> {n.label}</label>
            {/each}
          </div>
        </fieldset>
        <button type="submit">Add tool or resource</button>
        {#if resErr}<p class="error" role="alert">{resErr}</p>{/if}
      </form>
    </section>

    <section aria-labelledby="av-h">
      <h3 id="av-h">Availability by scenario</h3>
      <p class="hint">How likely {c.name} is to be free and reachable. The Hunker-Down Test counts only on “likely”. The default applies to any scenario left unrated.</p>
      <table class="data">
        <caption class="sr-only">{c.name}'s availability in each scenario</caption>
        <thead><tr><th scope="col">Scenario</th><th scope="col">Availability</th><th scope="col">Why</th></tr></thead>
        <tbody>
          {#each [{ id: 'default', name: 'Default (any scenario)', availabilityHint: '' }, ...options.scenarios] as s (s.id)}
            {@const r = ratingOf(s.id)}
            <tr>
              <th scope="row">{s.name}{#if s.availabilityHint}<span class="hint block">{s.availabilityHint}</span>{/if}</th>
              <td>
                <select aria-label={`${c.name}: ${s.name}`} value={r?.rating ?? ''} onchange={(e) => setAvail(s.id, e.currentTarget.value)}>
                  {#each RATINGS as [k, l] (k)}<option value={k}>{l}</option>{/each}
                </select>
              </td>
              <td>
                {#if r}
                  <input type="text" aria-label={`Why, for ${s.name}`} value={r.reason ?? ''} oninput={(e) => (reasons[s.id] = e.currentTarget.value)}
                    onchange={() => saveReason(s.id)} />
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>

    <section aria-labelledby="help-h">
      <h3 id="help-h">Help given and received</h3>
      {#if c.help.length === 0}<p class="hint">Nothing logged yet.</p>{:else}
        <ul>
          {#each c.help as h (h.id)}
            <li>{eventStamp(h.onDate, h.recordedAt)}: {h.direction === 'given' ? 'We gave' : 'We received'} {h.what}{#if h.hours != null}{` (${h.hours} h)`}{/if}
              <button type="button" onclick={() => removeHelp(h.id)} aria-label={`Remove ${h.what} on ${eventStamp(h.onDate, h.recordedAt)}`}>Remove</button></li>
          {/each}
        </ul>
      {/if}
      <form onsubmit={addHelp}>
        <div class="row">
          <div class="field">
            <label for="h-dir">Help</label>
            <select id="h-dir" bind:value={hDir}><option value="given">We gave</option><option value="received">We received</option></select>
          </div>
          <div class="field wide"><label for="h-what">What</label><input id="h-what" type="text" bind:value={hWhat} /></div>
          <div class="field"><label for="h-date">Date</label><input id="h-date" type="date" bind:value={hDate} /></div>
          <div class="field"><label for="h-hours">Hours (optional)</label><input id="h-hours" type="number" min="0" step="0.5" bind:value={hHours} /></div>
          <button type="submit">Log help</button>
        </div>
        {#if hErr}<p class="error" role="alert">{hErr}</p>{/if}
      </form>
    </section>

    <section aria-labelledby="stay-h">
      <h3 id="stay-h">Living with us</h3>
      <p class="hint">
        If they come to live under our roof, they move to the Household screen and count in our food, water and the Hunker-Down Test until they leave.
        Renters, boarders, caregivers and visitors stay in the Parish, town and civic tier; family is by blood or marriage, adoption included.
      </p>
      {#if c.stays.length}
        <ul>
          {#each c.stays as s (s.id)}
            <li>Lived with us as {s.kindLabel}: {s.arrivedOn ?? 'arrival not recorded'} to {s.departedOn ?? 'now'}</li>
          {/each}
        </ul>
      {/if}
      <form onsubmit={takeIn}>
        <div class="row">
          <div class="field">
            <label for="s-kind">Lives with us as</label>
            <select id="s-kind" bind:value={sKind}>{#each STAY_KINDS as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
          </div>
          <div class="field"><label for="s-date">Arrived on</label><input id="s-date" type="date" bind:value={sDate} /></div>
          <button type="submit">Take {c.name} in</button>
        </div>
        {#if sErr}<p class="error" role="alert">{sErr}</p>{/if}
      </form>
    </section>
  {/if}
</section>

<style>
  .chips {
    list-style: none;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .chips li {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.2rem 0.1rem 0.55rem;
    border: 1px solid var(--border);
    border-radius: 1rem;
    background: var(--surface-2);
  }
  .chips button {
    min-height: 1.6rem;
    min-width: 1.6rem;
    padding: 0;
    border: none;
    background: none;
    color: var(--text);
    font-size: 1.1rem;
    line-height: 1;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 1rem;
    flex-wrap: wrap;
  }
  h3 {
    margin: 1.2rem 0 0.4rem;
  }
  .row {
    align-items: flex-end;
  }
  .wide {
    flex: 2 1 14rem;
  }
  .what {
    margin: 0.2rem 0 0.4rem;
    max-width: 60rem;
  }
  .check {
    display: inline-flex;
    gap: 0.4rem;
    align-items: center;
    margin: 0.4rem 1rem 0.4rem 0;
  }
  .checks {
    display: flex;
    flex-wrap: wrap;
  }
  fieldset {
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    margin: 0.5rem 0;
  }
  .block {
    display: block;
    font-weight: normal;
  }
  ul {
    padding-left: 1.2rem;
  }
</style>
