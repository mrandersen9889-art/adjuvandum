<!--
  Skills (spec: "Skill levels per person", "Certifications tracked with
  expiration reminders"). Each person's skills at four levels; a skill that
  serves a need (water, heat, food...) and is held at Practiced or better
  becomes a pathway for that need. Certifications warn 60 days before expiry.
-->
<script lang="ts">
  import { api, errorText, today, type Certification, type CertInput, type NeedKey, type Person, type PersonSkill, type SkillSuggestion } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { openPractice, pending } from '../stores/nav.svelte';
  import Cue from '../components/Cue.svelte';
  import SkillLibrary from '../components/SkillLibrary.svelte';
  import SkillNote from '../components/SkillNote.svelte';

  const LEVELS = ['Novice', 'Practiced', 'Proficient', 'Can teach'];
  const NEEDS: [NeedKey | '', string][] = [['', 'None'], ['water', 'Water'], ['heat', 'Heat'], ['light', 'Light'], ['food', 'Food'], ['medicine', 'Medicine'], ['communication', 'Communication']];
  const CERTS: [string, string][] = [
    ['first_aid', 'First aid'], ['cpr', 'CPR'], ['stop_the_bleed', 'Stop the Bleed'], ['ham', 'Ham radio license'], ['gmrs', 'GMRS license'],
    ['firearm_safety', 'Firearm safety'], ['hunter_education', 'Hunter education'], ['concealed_carry', 'Concealed carry'], ['trade', 'Trade certificate'], ['other', 'Other'],
  ];

  let people = $state<Person[]>([]);
  let skills = $state<PersonSkill[]>([]);
  let suggestions = $state<SkillSuggestion[]>([]);
  let certs = $state<Certification[]>([]);
  let loadError = $state('');
  async function load() {
    try {
      [people, skills, suggestions, certs] = await Promise.all([api.household(), api.personSkills(), api.skillSuggestions(), api.certifications()]);
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  const bySkill = $derived.by(() => {
    const m = new Map<string, PersonSkill[]>();
    for (const s of skills) m.set(s.skill, [...(m.get(s.skill) ?? []), s]);
    return [...m.entries()];
  });

  // Audit L2 (2026-12-11): a skill nobody holds, or holds only at Novice, points to practice and to a goal.
  const best = (skill: string) => Math.max(0, ...skills.filter((s) => s.skill.toLowerCase() === skill.trim().toLowerCase()).map((s) => s.level));
  const weak = (skill: string) => !!skill.trim() && best(skill) <= 1;
  let goalMsg = $state('');
  async function makeGoal(skill: string) {
    goalMsg = '';
    const name = skill.trim();
    const due = new Date();
    due.setDate(due.getDate() + 90);
    try {
      await api.saveGoal(null, { title: `Learn ${name} to Practiced`, targetDate: today(due), resources: [], maslowTier: 2, personIds: [], notes: 'From Skills: nobody in the household holds it above Novice yet.' });
      goalMsg = `Goal made: Learn ${name} to Practiced, within 90 days. It is on Goals.`;
      announce(goalMsg);
    } catch (e) {
      sErr = errorText(e);
    }
  }

  // ----- add or change a skill
  let sPerson = $state('');
  let sName = $state('');
  let sLevel = $state(2);
  let sNeed = $state<NeedKey | ''>('');
  let sErr = $state('');
  // Arriving from a profile's Skills link (audit P2): that person is chosen, ready to add a skill.
  $effect(() => {
    const want = pending.skillsPerson;
    if (want === null) return;
    pending.skillsPerson = null;
    sPerson = want;
    queueMicrotask(() => {
      document.getElementById('addskill-h')?.scrollIntoView({ block: 'start' });
      document.getElementById('sk-name')?.focus();
    });
  });
  // Picking a suggestion fills in the need it serves.
  $effect(() => {
    const hit = suggestions.find((x) => x.name.toLowerCase() === sName.trim().toLowerCase());
    if (hit) sNeed = hit.need ?? '';
  });
  async function addSkill(e: SubmitEvent) {
    e.preventDefault();
    sErr = '';
    if (!sPerson) return void (sErr = 'Choose a person.');
    try {
      await api.savePersonSkill({ personId: sPerson, skill: sName, level: sLevel, need: sNeed || null });
      announce(`${people.find((p) => p.id === sPerson)?.name}: ${sName}, ${LEVELS[sLevel - 1]}.`);
      sName = '';
      await load();
    } catch (err) {
      sErr = errorText(err);
    }
  }
  async function setLevel(s: PersonSkill, level: number) {
    await api.savePersonSkill({ personId: s.personId, skill: s.skill, level, lastPracticed: s.lastPracticed, notes: s.notes });
    announce(`${s.person}: ${s.skill}, ${LEVELS[level - 1]}.`);
    await load();
  }
  async function removeSkill(s: PersonSkill) {
    await api.deletePersonSkill(s.id);
    announce(`Removed ${s.skill} for ${s.person}.`);
    await load();
  }

  // ----- certifications
  let cert = $state<CertInput>({ personId: '', kind: 'first_aid', name: null, issuedOn: null, expiresOn: null });
  let cErr = $state('');
  async function addCert(e: SubmitEvent) {
    e.preventDefault();
    cErr = '';
    if (!cert.personId) return void (cErr = 'Choose a person.');
    try {
      await api.saveCertification(null, $state.snapshot(cert));
      announce('Certification saved.');
      cert = { personId: cert.personId, kind: 'first_aid', name: null, issuedOn: null, expiresOn: null };
      await load();
    } catch (err) {
      cErr = errorText(err);
    }
  }
  async function removeCert(c: Certification) {
    await api.deleteCertification(c.id);
    announce(`Removed ${c.name} for ${c.person}.`);
    await load();
  }
  const certCue = (s: Certification['state']) => (s === 'expired' ? 'out' : s === 'expiring' ? 'low' : 'ok') as 'out' | 'low' | 'ok';
  const CERT_WORD = { current: 'CURRENT', expiring: 'RENEW SOON', expired: 'EXPIRED', no_expiry: 'NO EXPIRY' };
  const unset = $derived(skills.filter((s) => s.level === 0));
</script>

<h1 id="screen-title" tabindex="-1">Skills</h1>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if people.length === 0}
  <p class="hint">Add household members first (Household), then record their skills here.</p>
{:else}
  <section class="card" aria-labelledby="skills-h">
    <h2 id="skills-h">Skills by person</h2>
    <p class="hint">Levels: Novice, Practiced, Proficient, Can teach. A skill that serves a need counts as a pathway from Practiced up.</p>
    {#if unset.length}
      <p role="status"><strong>{unset.length} skill{unset.length === 1 ? '' : 's'} still need{unset.length === 1 ? 's' : ''} a level:</strong> {unset.map((s) => `${s.person}, ${s.skill}`).join('; ')}.</p>
    {/if}
    {#if bySkill.length === 0}<p class="hint">No skills recorded yet.</p>{/if}
    {#each bySkill as [name, holders] (name)}
      <!-- Each skill folds to one line: who holds it and how well (author, 2026-12-15: fold long screens). One still needing a level starts open. -->
      <details class="skill" open={holders.some((s) => s.level === 0)}>
      <summary><h3>{name}{#if holders[0].need}<span class="hint"> · a pathway for {holders[0].need}</span>{/if}</h3> <span class="hint">{holders.map((s) => `${s.person}: ${s.level ? LEVELS[s.level - 1] : 'level not set'}`).join(', ')}</span></summary>
      <SkillNote {name} below />
      {#if weak(name)}
        <p class="hint">Nobody holds it above Novice yet: <button type="button" class="linkish" onclick={() => openPractice(name)} aria-label={`Practice ${name} in the Library`}>Practice it in the Library ›</button> · <button type="button" class="linkish" onclick={() => makeGoal(name)} aria-label={`Make learning ${name} a goal`}>Make it a goal</button></p>
      {/if}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Who has {name}, and at what level</caption>
        <thead><tr><th scope="col">Person</th><th scope="col">Level</th><th scope="col"><span class="sr-only">Remove</span></th></tr></thead>
        <tbody>
          {#each holders as s (s.id)}
            <tr>
              <th scope="row">{s.person}</th>
              <td>
                <select aria-label={`${s.person}'s level in ${s.skill}`} value={s.level} onchange={(e) => setLevel(s, Number(e.currentTarget.value))}>
                  {#if s.level === 0}<option value={0} disabled>Level not set: choose</option>{/if}
                  {#each LEVELS as l, i (l)}<option value={i + 1}>{l}</option>{/each}
                </select>
                {#if s.level === 0}<span class="cue warn">Needs a level</span>{/if}
              </td>
              <td><button type="button" onclick={() => removeSkill(s)} aria-label={`Remove ${s.skill} for ${s.person}`}>Remove</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
      </details>
    {/each}
  </section>

  <form class="card" onsubmit={addSkill} aria-labelledby="addskill-h">
    <h2 id="addskill-h">Add a skill</h2>
    <div class="row">
      <div class="field">
        <label for="sk-person">Person</label>
        <select id="sk-person" bind:value={sPerson}><option value="">Choose…</option>{#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="sk-name">Skill</label>
        <input id="sk-name" type="text" list="sk-suggest" bind:value={sName} autocomplete="off" />
        <datalist id="sk-suggest">{#each suggestions as s (s.name)}<option value={s.name}></option>{/each}</datalist>
      </div>
      <div class="field">
        <label for="sk-level">Level</label>
        <select id="sk-level" bind:value={sLevel}>{#each LEVELS as l, i (l)}<option value={i + 1}>{l}</option>{/each}</select>
      </div>
      <div class="field">
        <label for="sk-need">Pathway for</label>
        <select id="sk-need" bind:value={sNeed}>{#each NEEDS as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
      </div>
      <button type="submit" class="primary">Save skill</button>
    </div>
    {#if weak(sName)}
      <p class="hint">Nobody in the household holds {sName.trim()} above Novice yet: <button type="button" class="linkish" onclick={() => openPractice(sName)}>Practice it in the Library ›</button> · <button type="button" class="linkish" onclick={() => makeGoal(sName)}>Make it a goal</button></p>
    {/if}
    {#if goalMsg}<p class="success" role="status">{goalMsg}</p>{/if}
    {#if sErr}<p class="error" role="alert">{sErr}</p>{/if}
  </form>

  <section class="card" aria-labelledby="certs-h">
    <h2 id="certs-h">Certifications</h2>
    {#if certs.length === 0}
      <p class="hint">None recorded.</p>
    {:else}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Certifications and when they expire</caption>
        <thead><tr><th scope="col">Certification</th><th scope="col">Person</th><th scope="col">Expires</th><th scope="col">Status</th><th scope="col"><span class="sr-only">Remove</span></th></tr></thead>
        <tbody>
          {#each certs as c (c.id)}
            <tr>
              <th scope="row">{c.name}</th>
              <td>{c.person}</td>
              <td>{c.expiresOn ?? '—'}</td>
              <td><Cue status={c.state === 'no_expiry' ? 'ok' : certCue(c.state)} label={CERT_WORD[c.state]} />{#if c.state === 'expiring'}<span class="hint"> {c.daysLeft} days</span>{/if}</td>
              <td><button type="button" onclick={() => removeCert(c)} aria-label={`Remove ${c.name} for ${c.person}`}>Remove</button></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
    <form onsubmit={addCert} aria-labelledby="addcert-h">
      <h3 id="addcert-h">Add a certification</h3>
      <div class="row">
        <div class="field">
          <label for="ct-person">Person</label>
          <select id="ct-person" bind:value={cert.personId}><option value="">Choose…</option>{#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
        </div>
        <div class="field">
          <label for="ct-kind">Type</label>
          <select id="ct-kind" bind:value={cert.kind}>{#each CERTS as [k, v] (k)}<option value={k}>{v}</option>{/each}</select>
        </div>
        <div class="field"><label for="ct-name">Name (optional)</label><input id="ct-name" type="text" value={cert.name ?? ''} oninput={(e) => (cert.name = e.currentTarget.value || null)} /></div>
        <div class="field"><label for="ct-issued">Issued</label><input id="ct-issued" type="date" value={cert.issuedOn ?? ''} oninput={(e) => (cert.issuedOn = e.currentTarget.value || null)} /></div>
        <div class="field"><label for="ct-exp">Expires</label><input id="ct-exp" type="date" value={cert.expiresOn ?? ''} oninput={(e) => (cert.expiresOn = e.currentTarget.value || null)} /></div>
        <button type="submit" class="primary">Save certification</button>
      </div>
      {#if cErr}<p class="error" role="alert">{cErr}</p>{/if}
    </form>
  </section>
{/if}

<SkillLibrary />

<style>
  h3 {
    margin: 1rem 0 0.3rem;
  }
  /* The skill name sits on its fold line, beside who holds it. */
  .skill summary h3 {
    display: inline;
    margin: 0;
  }
  .skill summary {
    margin-top: 0.6rem;
    font-weight: 400;
  }
  .row {
    align-items: flex-end;
  }
</style>
