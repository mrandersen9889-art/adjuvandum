<!--
  Risk (author, 2026-12-07): the Assessment step of risk, and its Planning step. Every Hunker-Down
  scenario, its likelihood (rated by the household in FEMA's words) × its severity (worked out from
  a run today, in the case and length the household's tolerance chose), ranked biggest first. Each
  risk gets a response (NIST SP 800-39's five), an owner and a next step, which can become a goal.
  The tolerance itself is set on Household › How we weigh risk; the Risk report gathers it all.
-->
<script lang="ts">
  import WhereThisSits from '../components/WhereThisSits.svelte';
  import { api, errorText, today, type Likelihood, type Person, type RiskEntry, type RiskRegister, type RiskResponse } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let reg = $state<RiskRegister | null>(null);
  let people = $state<Person[]>([]);
  let err = $state('');
  let msg = $state('');

  async function load() {
    try {
      [reg, people] = await Promise.all([api.riskView(today()), api.household()]);
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  const LIKELY: { id: Likelihood; label: string }[] = [
    { id: 'highly_likely', label: 'Highly likely (every 1 to 10 years)' },
    { id: 'likely', label: 'Likely (every 10 to 50 years)' },
    { id: 'unlikely', label: 'Unlikely (over 50 years apart)' },
  ];
  const RESPONSES: { id: RiskResponse; label: string }[] = [
    { id: 'accept', label: 'Accept: live with it' },
    { id: 'avoid', label: 'Avoid: stop what brings it on' },
    { id: 'mitigate', label: 'Mitigate: make it less likely or less bad' },
    { id: 'share', label: 'Share: with others better able to bear part' },
    { id: 'transfer', label: 'Transfer: to another, such as an insurer' },
  ];

  async function save(e: RiskEntry, patch: Partial<RiskEntry>) {
    err = msg = '';
    const x = { ...e, ...patch };
    try {
      await api.riskSaveEntry({ scenario: x.scenario, likelihood: x.likelihood, response: x.response, ownerId: x.ownerId, nextStep: x.nextStep });
      await load();
      announce(`${x.name} saved.`);
    } catch (er) {
      err = errorText(er);
    }
  }
  async function goal(e: RiskEntry) {
    const step = e.nextStep ?? e.suggested;
    if (!step) return;
    err = msg = '';
    try {
      const due = new Date();
      due.setDate(due.getDate() + 90);
      await api.saveGoal(null, {
        title: `${e.name}: ${step}`,
        targetDate: today(due),
        resources: [],
        maslowTier: e.severity >= 4 ? 1 : 2,
        personIds: e.ownerId ? [e.ownerId] : [],
        notes: `From the Risk register (score ${e.score ?? 'not rated'}, ${e.band ?? 'unrated'}).`,
      });
      msg = `Goal created: ${e.name}: ${step}, due in 90 days.`;
      announce(msg);
    } catch (er) {
      err = errorText(er);
    }
  }
  const tolName = $derived(reg?.tolerance.tolerance ?? 'not chosen (planned as middle)');
</script>

<h1 id="screen-title" tabindex="-1">Risk</h1>
<WhereThisSits here="risk" />

{#if err}<p class="error" role="alert">{err}</p>{/if}
{#if msg}<p role="status">{msg}</p>{/if}

{#if reg}
  <section class="card" aria-labelledby="rk-tol-h">
    <h2 id="rk-tol-h">Measured against</h2>
    <p>
      Tolerance: <strong>{tolName}</strong>, which accepts risks up to <strong>{reg.accepts}</strong>. Severity comes from the
      Hunker-Down Test’s <strong>{reg.tolerance.case}</strong> case at the <strong>{reg.tolerance.length}</strong> length, run today.
    </p>
    <div class="row">
      <button type="button" onclick={() => go('household')}>Change it in Household › How we weigh risk</button>
      <button type="button" onclick={() => go('reports')}>The Risk report is in Reports</button>
    </div>
  </section>

  <section class="card" aria-labelledby="rk-reg-h">
    <h2 id="rk-reg-h">The register</h2>
    <p class="hint">Biggest first. Rate how likely each is where you live; the app works out how bad it would be from your supplies.</p>
    {#if reg.blocked}
      <p>{reg.blocked}</p>
    {:else}
      {#each reg.entries as e (e.scenario)}
        <article class="risk" class:over={e.withinTolerance === false} aria-labelledby={`rk-${e.scenario}`}>
          <h3 id={`rk-${e.scenario}`}>{e.name}</h3>
          <p>
            {#if e.first}{e.first} fails on day {e.day} of {e.lengthDays}{:else}Everything measured holds for {e.lengthDays} days{/if}:
            severity <strong>{e.severity}</strong> of 5.
            {#if e.score != null}Score <strong>{e.score}</strong>, <strong>{e.band}</strong>{e.withinTolerance ? ', within the tolerance' : ', above the tolerance'}.{/if}
          </p>
          {#if e.warning}<p class="warn" role="note">{e.warning}</p>{/if}
          <div class="grid">
            <label>
              How likely
              <select value={e.likelihood ?? ''} onchange={(ev) => save(e, { likelihood: ((ev.currentTarget as HTMLSelectElement).value || null) as Likelihood | null })}>
                <option value="">Not rated</option>
                {#each LIKELY as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
              </select>
            </label>
            <label>
              Response
              <select value={e.response ?? ''} onchange={(ev) => save(e, { response: ((ev.currentTarget as HTMLSelectElement).value || null) as RiskResponse | null })}>
                <option value="">Not chosen</option>
                {#each RESPONSES as r (r.id)}<option value={r.id}>{r.label}</option>{/each}
              </select>
            </label>
            <label>
              Owner
              <select value={e.ownerId ?? ''} onchange={(ev) => save(e, { ownerId: (ev.currentTarget as HTMLSelectElement).value || null })}>
                <option value="">No one yet</option>
                {#each people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
              </select>
            </label>
            <label class="wide">
              Next step
              <input value={e.nextStep ?? ''} placeholder={e.suggested ? `Suggested: ${e.suggested}` : ''} onchange={(ev) => save(e, { nextStep: (ev.currentTarget as HTMLInputElement).value || null })} />
            </label>
          </div>
          {#if e.nextStep || e.suggested}
            <button type="button" onclick={() => goal(e)} aria-label={`Make the next step for ${e.name} a goal`}>Make it a goal</button>
          {/if}
        </article>
      {/each}
    {/if}
  </section>

  <section class="card" aria-labelledby="rk-how-h">
    <h2 id="rk-how-h">How the scores are worked out</h2>
    <p>{reg.bandRule}</p>
    <p>{reg.severityRule}</p>
    <h3>Sources</h3>
    <ul>{#each reg.sources as s (s)}<li>{s}</li>{/each}</ul>
  </section>
{:else if !err}
  <p>Working out each scenario…</p>
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
  }
  .risk {
    border-top: 1px solid var(--border);
    padding: 0.6rem 0;
  }
  .risk.over h3::after {
    content: ' (above the tolerance)';
    font-size: 0.85em;
    font-weight: normal;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(14rem, 100%), 1fr));
    gap: 0.5rem 1rem;
    margin-bottom: 0.5rem;
  }
  .grid label {
    display: flex;
    flex-direction: column;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .warn {
    font-weight: 600;
  }
</style>
