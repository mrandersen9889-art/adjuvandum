<!--
  Career and work (2026-11-23), on each household profile and each contact:
  past careers and current work as tags, searched from the O*NET database
  (61,000 titles, so "RN" or "lineman" finds its occupation) or typed in
  freely; the employer for current work, an organization from Relationships;
  the work status; and the person's own pick of up to three interest types,
  for children exploring or adults shifting (injury, age, a new calling).
  Without a pick, interests come from their careers.
-->
<script lang="ts">
  import { api, errorText, type Career, type CareerHit, type RoleBook } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let { personId, personName, onchanged }: { personId: string; personName: string; onchanged?: () => void } = $props();

  let book = $state<RoleBook | null>(null);
  let careers = $state<Career[]>([]);
  let orgs = $state<{ id: string; name: string }[]>([]);
  let status = $state('');
  let pick = $state<string[]>([]);
  let fromCareers = $state('');
  let err = $state('');
  async function load() {
    try {
      const [b, bring, contacts] = await Promise.all([api.roleBook(), api.whatTheyBring(personId), api.contacts()]);
      book = b;
      careers = bring.careers;
      status = bring.workStatus ?? '';
      pick = (bring.interestPick ?? '').split('').filter(Boolean);
      fromCareers = bring.interestsFrom === 'careers' ? bring.interests : '';
      orgs = contacts.filter((c) => c.contactKind === 'organization').map((c) => ({ id: c.id, name: c.name }));
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  // ----- add a career
  let kind = $state<'current' | 'past'>('current');
  let query = $state('');
  let hits = $state<CareerHit[]>([]);
  let chosen = $state<CareerHit | null>(null);
  let employer = $state('');
  let timer: ReturnType<typeof setTimeout> | undefined;
  function onquery() {
    chosen = null;
    clearTimeout(timer);
    const q = query;
    // A short pause after typing, so search runs once per word, not per key.
    timer = setTimeout(async () => {
      hits = q.trim().length >= 2 ? await api.careerSearch(q) : [];
    }, 250);
  }
  function choose(h: CareerHit) {
    chosen = h;
    query = h.title;
    hits = [];
    announce(`${h.title} chosen.`);
  }
  async function add(e: SubmitEvent) {
    e.preventDefault();
    err = '';
    const title = (chosen?.title ?? query).trim();
    if (!title) return void (err = 'Name the career or the work.');
    try {
      await api.saveCareer(null, { personId, kind, code: chosen?.code ?? null, title, employerId: kind === 'current' && employer ? employer : null });
      announce(`${title} added for ${personName}.`);
      query = '';
      chosen = null;
      employer = '';
      hits = [];
      await load();
      onchanged?.();
    } catch (x) {
      err = errorText(x);
    }
  }
  async function remove(c: Career) {
    await api.deleteCareer(c.id);
    announce(`${c.title} removed.`);
    await load();
    onchanged?.();
  }

  // ----- work status and interests
  function toggle(l: string) {
    pick = pick.includes(l) ? pick.filter((x) => x !== l) : pick.length < 3 ? [...pick, l] : pick;
  }
  async function saveWork() {
    err = '';
    try {
      await api.setWork(personId, status || null, pick.join('') || null);
      announce(`Work and interests saved for ${personName}.`);
      await load();
      onchanged?.();
    } catch (x) {
      err = errorText(x);
    }
  }
  const sid = $derived(`cw-${personId}`);
  const statusLabel = (k: string | null) => book?.workStatus.find(([x]) => x === k)?.[1] ?? '';
  /** "SIC" → "Social, Investigative, Conventional". */
  const words = (letters: string) => letters.split('').map((l) => book?.interests.find(([x]) => x === l)?.[1].split(':')[0] ?? l).join(', ');
</script>

<section class="cw" aria-label={`${personName}: career and work`}>
  <h3 id={`${sid}-h`}>Career and work</h3>
  {#if careers.length}
    <ul class="careers">
      {#each careers as c (c.id)}
        <li>
          <span class="tag">{c.title}</span>
          <span class="hint">{c.kind === 'past' ? 'past' : 'current'}{c.employer ? ` · at ${c.employer}` : ''}{c.interests ? ` · interests ${words(c.interests)}` : ''}{c.code ? '' : ' · in their own words'}</span>
          <button type="button" class="linkish" onclick={() => remove(c)} aria-label={`Remove ${c.title} for ${personName}`}>Remove</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="hint">No career or work recorded yet.</p>
  {/if}

  <form class="add" onsubmit={add}>
    <div class="field">
      <label for={`${sid}-kind`}>Kind</label>
      <select id={`${sid}-kind`} bind:value={kind}><option value="current">Current work</option><option value="past">Past career</option></select>
    </div>
    <div class="field grow">
      <label for={`${sid}-q`}>Career or job title</label>
      <input id={`${sid}-q`} type="text" bind:value={query} oninput={onquery} autocomplete="off" aria-describedby={`${sid}-qh`} />
      <span id={`${sid}-qh`} class="hint">Searched from the U.S. Department of Labor's O*NET list; or keep your own words.</span>
      {#if hits.length}
        <ul class="hits" aria-label="Matching careers">
          {#each hits as h (h.code)}
            <li><button type="button" class="linkish" onclick={() => choose(h)}>{h.title}{h.matched ? ` (as "${h.matched}")` : ''}</button></li>
          {/each}
        </ul>
      {/if}
    </div>
    {#if kind === 'current'}
      <div class="field">
        <label for={`${sid}-emp`}>Employer (an organization)</label>
        <select id={`${sid}-emp`} bind:value={employer}>
          <option value="">None or not listed</option>
          {#each orgs as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
        </select>
        {#if !orgs.length}
          <span class="hint">No organizations yet. In <button type="button" class="linkish" onclick={() => go('relationships')}>Relationships</button>, add a contact and choose "An organization".</span>
        {/if}
      </div>
    {/if}
    <button type="submit">{chosen ? 'Add' : query.trim() ? 'Add in my own words' : 'Add'}</button>
  </form>

  <fieldset class="work">
    <legend>Interests and work status</legend>
    <p class="hint">
      Interests (the six O*NET types): choose up to three, or leave them to come from careers{fromCareers ? ` (now ${words(fromCareers)})` : ''}. They change which roles are suggested. Children may explore; adults may shift with injury, age or a new calling.
    </p>
    <div class="interests">
      {#each book?.interests ?? [] as [l, text] (l)}
        <label class="check"><input type="checkbox" checked={pick.includes(l)} disabled={!pick.includes(l) && pick.length >= 3} onchange={() => toggle(l)} /> {text}</label>
      {/each}
    </div>
    <div class="field">
      <label for={`${sid}-st`}>Work status</label>
      <select id={`${sid}-st`} bind:value={status}>
        <option value="">Not set</option>
        {#each book?.workStatus ?? [] as [k, v] (k)}<option value={k}>{v}</option>{/each}
      </select>
    </div>
    <button type="button" onclick={saveWork}>Save interests and work status</button>
    {#if status}<span class="hint">{statusLabel(status)}</span>{/if}
  </fieldset>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
</section>

<style>
  .careers {
    list-style: none;
    padding: 0;
    margin: 0.3rem 0;
  }
  .careers li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: baseline;
    margin: 0.2rem 0;
  }
  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 0.8rem;
    align-items: end;
  }
  .grow {
    flex: 1 1 16rem;
    position: relative;
  }
  .hits {
    list-style: none;
    padding: 0.3rem 0.5rem;
    margin: 0.2rem 0 0;
    border: 1px solid var(--divider);
    border-radius: 0.3rem;
    max-height: 14rem;
    overflow-y: auto;
    background: var(--surface);
  }
  .work {
    margin-top: 0.6rem;
  }
  .interests {
    display: grid;
    gap: 0.2rem;
    margin: 0.3rem 0 0.5rem;
  }
  .check {
    display: flex;
    gap: 0.4rem;
    align-items: baseline;
  }
</style>
