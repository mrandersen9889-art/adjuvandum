<!--
  Household › How we weigh risk (author, 2026-12-07): the Parameters step of risk. The household's
  tolerance (cautious, middle or bold), which sets the line the Risk register accepts under and the
  Hunker-Down case and length it plans against; and each adult's risk-aversion check, ten choices
  between a safer and a riskier lottery (Holt and Laury 2002). src-tauri/src/risk.
-->
<script lang="ts">
  import { api, errorText, today, type RiskAttitude, type RiskChoice, type RiskTolerance, type ToleranceLevel } from '../api';
  import { announce } from '../stores/announce.svelte';
  import { go } from '../stores/nav.svelte';

  let tol = $state<RiskTolerance | null>(null);
  let choices = $state<RiskChoice[]>([]);
  let adults = $state<RiskAttitude[]>([]);
  let err = $state('');
  // The adult taking the check, and their ten answers ('' = not chosen yet).
  let taking = $state<RiskAttitude | null>(null);
  let answers = $state<string[]>([]);

  const LEVELS: { id: ToleranceLevel; label: string; says: string }[] = [
    { id: 'cautious', label: 'Cautious', says: 'accept only low risks; plan for the worst case at the longest length' },
    { id: 'middle', label: 'Middle', says: 'accept low and moderate risks; plan for the likely case at the likely length' },
    { id: 'bold', label: 'Bold', says: 'accept up to high risks; plan for the best case at the shortest length' },
  ];

  async function load() {
    try {
      const [v, [c, a]] = await Promise.all([api.riskView(today()), api.riskAttitudes(today())]);
      tol = v.tolerance;
      choices = c;
      adults = a;
    } catch (e) {
      err = errorText(e);
    }
  }
  load();

  async function save(t: RiskTolerance) {
    err = '';
    try {
      tol = await api.riskSaveTolerance(t);
      announce(`Risk tolerance saved: ${tol.tolerance}, ${tol.case} case, ${tol.length} length.`);
    } catch (e) {
      err = errorText(e);
    }
  }

  function start(a: RiskAttitude) {
    taking = a;
    answers = a.choices ? a.choices.split('') : Array(10).fill('');
  }
  async function finish() {
    if (!taking) return;
    if (answers.some((x) => !x)) {
      err = 'Choose A or B in each of the ten rows.';
      return;
    }
    err = '';
    try {
      await api.riskSaveAttitude(taking.personId, answers.join(''), today());
      announce(`Saved ${taking.name}'s choices.`);
      taking = null;
      await load();
    } catch (e) {
      err = errorText(e);
    }
  }
  async function clear(a: RiskAttitude) {
    await api.riskClearAttitude(a.personId);
    await load();
  }
  const leans = $derived(new Set(adults.map((a) => a.lean).filter(Boolean)));
</script>

<section class="card" aria-labelledby="weigh-h">
  <h2 id="weigh-h">How we weigh risk</h2>
  <p class="hint">
    The first step of managing risk: how much the household is willing to accept. The Risk screen then scores each
    scenario against it, and the Risk report gathers it all.
  </p>
  {#if err}<p class="error" role="alert">{err}</p>{/if}
  {#if tol}
    <fieldset>
      <legend>The household’s risk tolerance</legend>
      {#each LEVELS as l (l.id)}
        <label class="opt">
          <input type="radio" name="risk-tol" checked={tol.tolerance === l.id} onchange={() => save({ tolerance: l.id, case: tol!.case, length: tol!.length })} />
          <strong>{l.label}</strong>: {l.says}
        </label>
      {/each}
      {#if !tol.tolerance}<p class="hint">Not chosen yet: the Risk screen plans as Middle until you choose.</p>{/if}
    </fieldset>
    <div class="row">
      <label>
        Plan for the Hunker-Down Test’s
        <select value={tol.case} onchange={(e) => save({ ...tol!, tolerance: tol!.tolerance ?? 'middle', case: (e.currentTarget as HTMLSelectElement).value as RiskTolerance['case'] })}>
          <option value="worst">worst case</option>
          <option value="likely">likely case</option>
          <option value="best">best case</option>
        </select>
      </label>
      <label>
        at the
        <select value={tol.length} onchange={(e) => save({ ...tol!, tolerance: tol!.tolerance ?? 'middle', length: (e.currentTarget as HTMLSelectElement).value as RiskTolerance['length'] })}>
          <option value="long">long length</option>
          <option value="likely">likely length</option>
          <option value="short">short length</option>
        </select>
      </label>
      <button type="button" onclick={() => go('risk')}>Open the Risk register</button>
    </div>
    <p class="hint">Choosing a tolerance sets both; either can then be changed on its own. Source: NIST SP 800-39 (2011), p. 42: accepting a risk fits “when the identified risk is within the organizational risk tolerance.”</p>
  {/if}

  <h3>Each adult’s risk-aversion check</h3>
  <p class="hint">
    Ten choices between a safer lottery (A) and a riskier one (B), from Holt and Laury (2002). Each adult answers alone, then
    compare: four safe choices is risk neutral, fewer leans toward risk, more is risk averse. Nothing is paid; there are no right
    answers.
  </p>
  {#if adults.length === 0}
    <p class="hint">Add an adult (18 or over) to the household first.</p>
  {:else}
    <div class="table-scroll">
    <table>
      <caption class="sr-only">Each adult’s result</caption>
      <thead><tr><th scope="col">Adult</th><th scope="col">Safe choices</th><th scope="col">Reads as</th><th scope="col">Range of r</th><th scope="col"><span class="sr-only">Actions</span></th></tr></thead>
      <tbody>
        {#each adults as a (a.personId)}
          <tr>
            <th scope="row">{a.name}</th>
            <td>{a.safe ?? '—'}</td>
            <td>{a.lean ?? 'Not taken'}{a.consistent === false ? ' (switched back and forth: take it again)' : ''}</td>
            <td>{a.rRange ?? ''}</td>
            <td>
              <button type="button" onclick={() => start(a)}>{a.choices ? `Take it again (${a.name})` : `Take the check (${a.name})`}</button>
              {#if a.choices}<button type="button" onclick={() => clear(a)} aria-label={`Clear ${a.name}'s result`}>Clear</button>{/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    </div>
    {#if leans.size > 1}<p><strong>The adults weigh risk differently.</strong> Talk it through before choosing the household’s tolerance.</p>{/if}
  {/if}

  {#if taking}
    <form class="check" onsubmit={(e) => (e.preventDefault(), finish())} aria-label={`${taking.name}'s ten choices`}>
      <h4>{taking.name}: for each row, which would you rather have?</h4>
      <p class="hint">“3/10 of $20.00” means a 3-in-10 chance of $20.00. Most people choose A at the top and B at the bottom; where you switch is what counts.</p>
      {#each choices as c, i (c.n)}
        <fieldset class="pair">
          <legend>Choice {c.n}</legend>
          <label><input type="radio" name={`rc-${c.n}`} value="A" bind:group={answers[i]} /> A: {c.a}</label>
          <label><input type="radio" name={`rc-${c.n}`} value="B" bind:group={answers[i]} /> B: {c.b}</label>
        </fieldset>
      {/each}
      <div class="row">
        <button type="submit" class="primary">Save {taking.name}’s choices</button>
        <button type="button" onclick={() => (taking = null)}>Cancel</button>
      </div>
      <p class="hint">Choices and ranges: C. Bellemare and B. S. Shearer, CIRPÉE Working Paper 06-31 (2006), Tables 2 and 3, using Holt and Laury’s payoffs times ten.</p>
    </form>
  {/if}
</section>

<style>
  .opt {
    display: block;
    margin: 0.3rem 0;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    align-items: center;
    margin: 0.5rem 0;
  }
  .pair {
    display: flex;
    flex-wrap: wrap;
    gap: 1.5rem;
    margin: 0.3rem 0;
  }
  table {
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 0.25rem 0.6rem;
  }
</style>
