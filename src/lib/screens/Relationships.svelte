<!--
  Relationships (Phase 5; spec: "Human Capital and Relationships"). The
  people who make the household resilient: search everyone by name, trade,
  skill, tool or need; see who is likely available in each scenario; and keep
  a record for each person outside the household (ContactView).
  Records stay in the encrypted database on this computer.
-->
<script lang="ts">
  import { api, errorText, type AvailabilityRow, type Contact, type PeopleOptions, type Person, type PersonMatch, type Rating } from '../api';
  import { announce } from '../stores/announce.svelte';
  import Cue from '../components/Cue.svelte';
  import ContactView from '../components/ContactView.svelte';
  import { tick } from 'svelte';
  import { go, pending } from '../stores/nav.svelte';

  let options = $state<PeopleOptions | null>(null);
  let contacts = $state<Contact[]>([]);
  let household = $state<Person[]>([]);
  let loadError = $state('');
  async function load() {
    try {
      [options, contacts, household] = await Promise.all([api.peopleOptions(), api.contacts(), api.household()]);
      // Arriving from the Social Map: open that person.
      if (pending.person && contacts.some((c) => c.id === pending.person)) {
        open = { id: pending.person };
        pending.person = null;
      }
      if (!scenario && options.scenarios.length) scenario = options.scenarios[0].id;
    } catch (e) {
      loadError = errorText(e);
    }
  }
  load();

  // ----- open one person (null id: a new person)
  let open = $state<{ id: string | null } | null>(null);
  async function close(changed: boolean) {
    open = null;
    if (changed) {
      await load();
      await runSearch();
      await loadAvailability();
    }
    await tick();
    document.getElementById('screen-title')?.focus();
  }

  // ----- search
  let query = $state('');
  let results = $state<PersonMatch[] | null>(null);
  async function runSearch(e?: SubmitEvent) {
    e?.preventDefault();
    if (!query.trim()) return void (results = null);
    results = await api.peopleSearch(query);
    announce(results.length ? `${results.length} found.` : 'No one found.');
  }

  // ----- availability by scenario
  let scenario = $state('');
  let rows = $state<AvailabilityRow[]>([]);
  async function loadAvailability() {
    if (scenario) rows = await api.availability(scenario);
  }
  $effect(() => {
    if (scenario) loadAvailability();
  });
  const counted = $derived(rows.filter((r) => r.counted));
  const hint = $derived(options?.scenarios.find((s) => s.id === scenario)?.availabilityHint ?? '');
  async function rate(r: AvailabilityRow, rating: string) {
    await api.setAvailability(r.personId, scenario, (rating || null) as Rating | null, null);
    announce(`${r.name}: ${rating || 'not rated'}.`);
    await loadAvailability();
  }
  const cue = (r: AvailabilityRow) => (r.rating === 'yes' || r.rating === 'likely' ? 'ok' : r.rating === 'unsure' ? 'low' : r.rating === 'no' ? 'out' : 'unmeasured') as 'ok' | 'low' | 'out' | 'unmeasured';

  const groups = $derived(
    (options?.circles ?? []).map((c) => ({ ...c, people: contacts.filter((p) => p.circleId === c.key) })).filter((g) => g.people.length),
  );
  const trades = $derived(contacts.filter((p) => p.trade));
  const travel = (p: Contact) => {
    const w = p.walkMinutes ?? p.walkEstimate;
    const d = p.driveMinutes ?? p.driveEstimate;
    const parts = [p.distanceMiles != null ? `${p.distanceMiles} mi` : '', w != null ? `${w} min on foot` : '', d != null ? `${d} min by car` : ''].filter(Boolean);
    return parts.join(' · ');
  };
</script>

<h1 id="screen-title" tabindex="-1">Relationships</h1>
<p><button type="button" class="linkish" onclick={() => go('socialmap')}>Open the Social Map</button></p>

{#if loadError}
  <p class="error" role="alert">{loadError}</p>
{:else if options && open}
  <ContactView id={open.id} {options} {household} onclose={close} />
{:else if options}
  <p class="hint">The people who make the household resilient, and who might help, or need help, in hard times. Everything here stays encrypted on this computer. Keep only what each person has chosen to share.</p>

  <section class="card" aria-labelledby="find-h">
    <h2 id="find-h">Find someone</h2>
    <form onsubmit={runSearch} class="row">
      <div class="field wide">
        <label for="people-q">Name, trade, skill, tool, or a need such as water or medicine</label>
        <input id="people-q" type="search" bind:value={query} autocomplete="off" />
      </div>
      <button type="submit" class="primary">Find</button>
    </form>
    {#if results}
      {#if results.length === 0}
        <p class="hint">No one found.</p>
      {:else}
        <ul class="results" aria-label="People found">
          {#each results as m (m.personId)}
            <li>
              {#if m.household}<strong>{m.name}</strong>{:else}<button type="button" class="link" onclick={() => (open = { id: m.personId })}>{m.name}</button>{/if}
              <span class="hint"> · {m.circle}</span> — {m.why.join('; ')}
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>

  <section class="card" aria-labelledby="people-h">
    <div class="head">
      <h2 id="people-h">People outside the household</h2>
      <button type="button" class="primary" onclick={() => (open = { id: null })}>Add a person</button>
    </div>
    {#if contacts.length === 0}
      <p class="hint">No one yet. Add family, friends, neighbors, parish and trades: anyone who might help at home in a time of trouble.</p>
    {/if}
    {#each groups as g (g.key)}
      <h3>{g.label}</h3>
      <ul class="people">
        {#each g.people as p (p.id)}
          <li>
            <button type="button" class="link" onclick={() => (open = { id: p.id })}>{p.name}</button>
            {#if p.trade}<span> · {p.trade}</span>{/if}
            {#if p.relations.length}<span class="hint"> · {[...new Set(p.relations.map((r) => r.label))].join(', ').toLowerCase()}</span>{/if}
            {#if travel(p)}<span class="hint"> · {travel(p)}</span>{/if}
            {#if p.skills.length}<span class="hint"> · skills: {p.skills.map((s) => s.skill).join(', ')}</span>{/if}
            {#if p.resources.length}<span class="hint"> · has: {p.resources.map((r) => r.name).join(', ')}</span>{/if}
          </li>
        {/each}
      </ul>
    {/each}
    {#if trades.length}
      <h3>Trades and professionals</h3>
      <ul class="people">
        {#each trades as p (p.id)}<li><button type="button" class="link" onclick={() => (open = { id: p.id })}>{p.name}</button> · {p.trade} <span class="hint">({p.circle})</span></li>{/each}
      </ul>
    {/if}
  </section>

  <section class="card" aria-labelledby="avail-h">
    <h2 id="avail-h">Who is available</h2>
    <div class="field">
      <label for="avail-scn">Scenario</label>
      <select id="avail-scn" bind:value={scenario}>{#each options.scenarios as s (s.id)}<option value={s.id}>{s.name}</option>{/each}</select>
    </div>
    {#if hint}<p class="hint">{hint}</p>{/if}
    <p role="status">The Hunker-Down Test counts on {counted.length} {counted.length === 1 ? 'person' : 'people'} in this scenario{counted.length ? `: ${counted.map((r) => r.name).join(', ')}` : ''}.</p>
    {#if rows.length}
      <div class="table-scroll"><table class="data">
        <caption class="sr-only">Availability of each person in the chosen scenario</caption>
        <thead><tr><th scope="col">Person</th><th scope="col">Tier</th><th scope="col">Would they show up?</th><th scope="col">Status</th></tr></thead>
        <tbody>
          {#each rows as r (r.personId)}
            <tr>
              <th scope="row">{r.name}</th>
              <td>{r.circle}</td>
              <td>
                <select aria-label={`${r.name}'s availability`} value={r.fromDefault || r.rating === 'not rated' ? '' : r.rating} onchange={(e) => rate(r, e.currentTarget.value)}>
                  <option value="">{r.fromDefault ? `Default (${r.rating})` : 'Not rated'}</option>
                  <option value="yes">Yes</option><option value="likely">Likely</option><option value="unsure">Unsure</option><option value="no">No</option>
                </select>
              </td>
              <td><Cue status={cue(r)} label={r.rating.toUpperCase()} />{#if r.reason}<span class="hint"> {r.reason}</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
  </section>
{/if}

<style>
  .row {
    align-items: flex-end;
  }
  .wide {
    flex: 2 1 18rem;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 1rem;
    flex-wrap: wrap;
  }
  h3 {
    margin: 1rem 0 0.3rem;
  }
  ul.people,
  ul.results {
    padding-left: 1.2rem;
  }
  ul.people li,
  ul.results li {
    margin: 0.3rem 0;
  }
  button.link {
    background: none;
    border: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
    font: inherit;
  }
</style>
